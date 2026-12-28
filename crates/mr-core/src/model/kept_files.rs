//! Files kept on disk to be used again, as an API is handed what keeps its builds ([`Cache`],
//! [`Files`]): what is kept, and how, stands in [`crate::on_disk`].
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

/// Whether something keeps files on disk, to load them again. An API that does keeps its builds
/// under the user's size limit ([`BUILDS_LIMIT`]), one for all APIs' builds together: adding a
/// build, it removes the least recently used of all ([`trim_kept`] of [`crate::Plan::caches`]).
/// The data node instances keep is one more, under a limit of its own ([`crate::on_disk::DATA`]).
#[derive(Clone, Copy, Debug)]
pub enum Cache {
    /// It keeps none of its own; why (its driver caches compiled code, or it builds nothing).
    None(&'static str),
    /// It keeps files on disk.
    Kept {
        /// What it keeps now.
        list: fn() -> Result<Kept, String>,
        /// Removes the file of this key ([`KeptFile::key`]) and nothing else. Refused,
        /// with the reason, if it keeps no such file, if this process has loaded it, or
        /// if it cannot be removed.
        remove: fn(key: &str) -> Result<(), String>,
        /// Removes everything it keeps; returns what was removed.
        clear: fn() -> Result<Kept, String>,
    },
}

/// What an API keeps on disk of its builds, or the system of node instances' data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The directory holding the files.
    pub at: PathBuf,
    /// The files, each once.
    pub files: Vec<KeptFile>,
}

impl Kept {
    /// The size of all its files.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|b| b.bytes).sum()
    }
}

/// One build, or one node instance's data, kept on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFile {
    /// What names it among those kept with it.
    pub key: String,
    /// What it is a build of, or who made it, for the user.
    pub of: String,
    /// The size on disk, in bytes.
    pub bytes: u64,
    /// When it was last asked for.
    pub used: SystemTime,
}

/// Removes the least recently used of the files `caches` keep, over all of them together,
/// until the rest take at most `limit` bytes. One that is refused to be removed stays, as do
/// those of a cache that cannot be listed (not counted).
pub fn trim_kept(caches: &[Cache], limit: u64) {
    let mut all = vec![];
    for cache in caches {
        if let Cache::Kept { list, remove, .. } = *cache
            && let Ok(kept) = list()
        {
            all.extend(kept.files.into_iter().map(|f| (remove, f)));
        }
    }
    trim(all, limit);
}

/// Removes the least recently used of the files `all`, each by the function beside it, until the
/// rest take at most `limit` bytes.
pub(crate) fn trim<R: Fn(&str) -> Result<(), String>>(mut all: Vec<(R, KeptFile)>, limit: u64) {
    let mut total: u64 = all.iter().map(|(_, f)| f.bytes).sum();
    all.sort_by_key(|(_, f)| f.used);
    for (remove, file) in all {
        if total <= limit {
            break;
        }
        if remove(&file.key).is_ok() {
            total -= file.bytes;
        }
    }
}

/// What became of one file the user asked to remove: the key as asked, its size, and why it
/// was refused, if it was.
pub type Removal = (String, u64, Result<(), String>);

/// Removes the kept files `keys` name, each `NAME/KEY` (a cache of `caches` by its name,
/// [`KeptFile::key`]), and nothing else. If any names nothing kept, all such are said and nothing
/// is removed; one refused is reported with the reason, the others removed.
pub fn remove_kept(caches: &[(&str, Cache)], keys: &[&str]) -> Result<Vec<Removal>, String> {
    let mut found = vec![];
    for (name, cache) in caches {
        if let Cache::Kept { list, remove, .. } = cache
            && keys.iter().any(|k| k.split_once('/').is_some_and(|(a, _)| a == *name))
        {
            let kept = list().map_err(|e| format!("{name}: {e}"))?;
            found.extend(kept.files.into_iter().map(|f| (format!("{name}/{}", f.key), f.bytes, remove, f.key)));
        }
    }
    let unknown: Vec<&str> = keys.iter().copied().filter(|k| found.iter().all(|f| f.0 != *k)).collect();
    if !unknown.is_empty() {
        return Err(format!("nothing is kept under the key {}: nothing removed", unknown.join(", ")));
    }
    let mut done: Vec<Removal> = vec![];
    for &key in keys {
        if done.iter().any(|d| d.0 == key) {
            continue;
        }
        let (_, bytes, remove, own) = found.iter().find(|f| f.0 == key).expect("every key was found");
        done.push((key.to_string(), *bytes, remove(own)));
    }
    Ok(done)
}

/// The environment variable by which the user sets the size limit of the builds kept on disk.
pub const BUILDS_LIMIT: &str = "MR_BUILDS_LIMIT";

/// The environment variable by which the user sets the size limit of the data kept on disk.
pub const DATA_LIMIT: &str = "MR_DATA_LIMIT";

/// The size limit, in bytes, of what `setting` ([`BUILDS_LIMIT`], all APIs' together, or
/// [`DATA_LIMIT`]) is the limit of: what the user set in that environment variable (a number of
/// bytes, or of `kB`, `MB` or `GB`), by default 4 GB.
pub fn kept_limit(setting: &str) -> Result<u64, String> {
    let Some(set) = std::env::var_os(setting) else {
        return Ok(4_000_000_000);
    };
    let text = set.to_string_lossy();
    let (number, unit) = [("kB", 1_000), ("MB", 1_000_000), ("GB", 1_000_000_000)]
        .iter()
        .find_map(|&(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))
        .unwrap_or((&text, 1));
    number
        .trim()
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .ok_or(format!("{setting} is `{text}`: not a number of bytes, kB, MB or GB"))
}

/// Files kept under a directory, or in directories of it, each named by its key.
pub struct Files {
    /// The directory, which holds nothing else.
    pub at: PathBuf,
    /// The start of a file's name; its key follows.
    pub prefix: &'static str,
    /// The ending of a finished file's name.
    pub ending: &'static str,
    /// What the file at a path is of, for the listing.
    pub of: fn(&Path) -> String,
}

impl Files {
    /// The name of the file of `key`.
    pub fn name(&self, key: &str) -> String {
        format!("{}{key}.{}", self.prefix, self.ending)
    }

    /// The key by which the file at `path` is listed and removed.
    pub(crate) fn key(&self, path: &Path) -> String {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        stem.strip_prefix(self.prefix).unwrap_or(&stem).to_string()
    }

    /// The finished files, each with its size and when it was last asked for.
    fn finished(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        within(&self.at)
            .into_iter()
            .flat_map(|d| if d.is_dir() { within(&d) } else { vec![d] })
            .filter(|p| p.extension().is_some_and(|x| x == self.ending))
            .filter_map(|p| {
                let m = fs::metadata(&p).ok()?;
                Some((p, m.len(), m.modified().ok()?))
            })
            .collect()
    }

    /// What is kept.
    pub fn list(&self) -> Kept {
        let file = |(path, bytes, used): (PathBuf, u64, SystemTime)| KeptFile {
            key: self.key(&path),
            of: (self.of)(&path),
            bytes,
            used,
        };
        Kept { at: self.at.clone(), files: self.finished().into_iter().map(file).collect() }
    }

    /// Removes the file of `key` (of several, the least recently used), unless this process has
    /// it `loaded`.
    pub fn remove(&self, key: &str, loaded: impl Fn(&Path) -> bool) -> Result<(), String> {
        let (path, ..) = self
            .finished()
            .into_iter()
            .filter(|f| self.key(&f.0) == key)
            .min_by_key(|f| f.2)
            .ok_or(format!("nothing of key {key} is kept in {}", self.at.display()))?;
        if loaded(&path) {
            return Err(format!("{} stays: this process has loaded it", path.display()));
        }
        fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let _ = fs::remove_file(of_file(&path));
        Ok(())
    }

    /// Removes the directory with all it holds; returns what was kept. A file being made in it at
    /// the same time cannot take its place, which its maker says. Where the system keeps a file a
    /// process has loaded, that one stays, and every other goes: a failure saying so.
    pub fn clear(&self) -> Result<Kept, String> {
        let kept = self.list();
        match fs::remove_dir_all(&self.at) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                for file in &kept.files {
                    let _ = self.remove(&file.key, |_| false);
                }
                let left = self.finished().len();
                Err(format!("{}: {e} ({left} of {} files stay)", self.at.display(), kept.files.len()))
            }
            _ => Ok(kept),
        }
    }
}

/// What lies in the directory `dir`; nothing where it cannot be read.
pub(crate) fn within(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

/// The file beside the kept one at `path` that may say what it is of.
pub fn of_file(path: &Path) -> PathBuf {
    path.with_extension("of")
}

/// Marks the kept file at `path` as used now (its modification time, which orders removal). One
/// that cannot be marked keeps its place.
pub fn touch(path: &Path) {
    let _ = File::options().append(true).open(path).and_then(|f| f.set_modified(SystemTime::now()));
}

/// The ending of a file being written beside its place.
pub(crate) const PART: &str = "part";

/// A name beside `path` for what is to take its place when finished ([`place`]): of this process
/// and this call alone, so what is made at once is never mixed. It is so before its first dot: a
/// compiler told to write there names its files on the way by that much of it.
pub fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}-{}-{n}.{PART}", std::process::id()))
}

/// Puts the finished file `made` in its place, `path`: whole, or not at all.
pub fn place(made: &Path, path: &Path) -> Result<(), String> {
    fs::rename(made, path).map_err(|e| format!("{}: {e}", path.display()))
}
