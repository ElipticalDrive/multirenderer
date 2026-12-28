//! What is kept on disk to be used again: the builds APIs make and the data node instances make.
//!
//! Both are files under a key, a build's or a label ([`Files`]): listed, marked as used, removed
//! one by one, cleared, and written beside their place and renamed into it, so that no process
//! sees a half. Each has a size limit of its own the user sets ([`kept_limit`]), the least
//! recently used going first, and one is cleared without the other.
//!
//! Builds are an API's, which says where they lie and what keys them ([`Cache`]). Data is the
//! system's ([`Data`]): what a node instance made, under a label, the digest of all it was made
//! from and by. It lies in the user's cache directory ([`data_dir`]). A file's header says the
//! label, the node that made it, the extent and the length, and a digest of all that and the data,
//! checked on reading. A label not found is only nothing kept. A damaged file is a failure naming
//! the file and its maker: nothing is made anew silently in its place, and clearing the data mends
//! it. What cannot be written is a warning, never the failure of a pipeline. It is written in the
//! background ([`write_later`]), one file at a time; a process about to end waits for it ([`written`]).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::SystemTime;

pub use crate::model::kept_files::{BUILDS_LIMIT, Cache, DATA_LIMIT, Files, Kept, KeptFile, Removal, beside, kept_limit, of_file, place, remove_kept, touch, trim_kept};
use crate::model::kept_files::{PART, trim, within};

/// The environment variable naming the directory data is kept under, in place of the user's cache
/// directory.
pub const DATA_DIR: &str = "MR_DATA_DIR";

/// The directory data is kept under, as the environment `var` says: the one [`DATA_DIR`] names,
/// else `multirenderer` in the user's cache directory by the platform's convention. `None`: no
/// such directory is known.
pub fn data_dir(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let dir = |v: &str| var(v).filter(|d| !d.is_empty()).map(PathBuf::from);
    if let Some(d) = dir(DATA_DIR) {
        return Some(d);
    }
    let cache = if cfg!(windows) {
        dir("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        dir("HOME").map(|h| h.join("Library/Caches"))
    } else {
        // One that is not absolute is to be ignored, by the convention.
        let stated = dir("XDG_CACHE_HOME").filter(|d| d.is_absolute());
        stated.or_else(|| Some(dir("HOME")?.join(".cache")))
    };
    Some(cache?.join("multirenderer"))
}

/// What a node instance made, as kept on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    /// The node that made it.
    pub maker: String,
    /// Its extent, a number per dimension.
    pub extent: Vec<u32>,
    /// Its stored form.
    pub bytes: Vec<u8>,
}

/// The data node instances keep on disk, a file per label, under a size limit.
pub struct Data {
    files: Files,
    limit: u64,
}

/// The user's data ([`Data::of_user`]) as what is listed, removed and cleared.
pub const DATA: Cache = Cache::Kept {
    list: || Ok(Data::of_user()?.list()),
    remove: |label| Data::of_user()?.remove(label),
    clear: || Data::of_user()?.clear(),
};

/// The first word of a file's first line, its form's; the digest follows.
const FORM: &str = "mr-data-1";

/// The most bytes a file's header is looked for in when only its maker is asked.
const HEADER: u64 = 4096;

impl Data {
    /// The data kept under the directory `dir`, in a directory there of its own, taking at most
    /// `limit` bytes.
    pub fn at(dir: &Path, limit: u64) -> Data {
        let files = Files { at: dir.join("mr-data"), prefix: "", ending: "data", of: described };
        Data { files, limit }
    }

    /// The user's: in the directory and under the limit the environment says.
    pub fn of_user() -> Result<Data, String> {
        let dir = data_dir(|v| std::env::var_os(v));
        let dir = dir.ok_or(format!("no cache directory of the user is known ({DATA_DIR} names one)"))?;
        Ok(Data::at(&dir, kept_limit(DATA_LIMIT)?))
    }

    /// What is kept.
    pub fn list(&self) -> Kept {
        self.files.list()
    }

    /// Removes what is kept under `label`.
    pub fn remove(&self, label: &str) -> Result<(), String> {
        self.files.remove(label, |_| false)
    }

    /// Removes all data; returns what was removed.
    pub fn clear(&self) -> Result<Kept, String> {
        self.files.clear()
    }

    /// The file of `label`: a digest in hexadecimal digits, so a label is a file's name on every
    /// system.
    fn file(&self, label: &str) -> Result<PathBuf, String> {
        let digit = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        match !label.is_empty() && label.bytes().all(digit) {
            true => Ok(self.files.at.join(self.files.name(label))),
            false => Err(format!("`{label}` is no label: not a digest in hexadecimal digits")),
        }
    }

    /// What is kept under `label`, marked as used now; `None`: nothing is. A file that is damaged
    /// or cannot be read is a failure, naming it.
    pub fn read(&self, label: &str) -> Result<Option<Value>, String> {
        let path = self.file(label)?;
        let mut bytes = vec![];
        match opened(&path).and_then(|mut f| f.read_to_end(&mut bytes)) {
            Ok(_) => {}
            Err(e) if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&e.kind()) => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let maker = maker_in(&bytes).map_or("a node its header no longer names".into(), |m| format!("`{m}`"));
        let value = whole(bytes, label).map_err(|why| {
            format!("{}, data kept by {maker}, is damaged: {why}; clearing the data kept on disk mends it", path.display())
        })?;
        touch(&path);
        Ok(Some(value))
    }

    /// The labels beginning with `beginning` something is kept under, each with the node that
    /// made it, in the order of the labels.
    pub fn under(&self, beginning: &str) -> Vec<(String, String)> {
        let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(beginning));
        let ours = within(&self.files.at).into_iter().filter(|p| named(p) && p.extension().is_some_and(|x| x == self.files.ending));
        let mut all: Vec<_> = ours.filter_map(|p| Some((self.files.key(&p), maker_of(&p)?))).collect();
        all.sort();
        all
    }

    /// Keeps under `label` what the node `maker` made, of `extent` with the stored form
    /// `bytes`, in the place of what was there, and removes the least recently used data over the
    /// limit. An error is a warning to be said, never the failure of a pipeline: what was made is
    /// good and only not kept.
    pub fn write(&self, label: &str, maker: &str, extent: &[u32], bytes: &[u8]) -> Result<(), String> {
        self.put(label, maker, extent, bytes)
            .map_err(|e| format!("warning: what `{maker}` made is not kept on disk: {e}"))?;
        let remove = |label: &str| self.remove(label);
        trim(self.list().files.into_iter().map(|f| (&remove, f)).collect(), self.limit);
        Ok(())
    }

    fn put(&self, label: &str, maker: &str, extent: &[u32], bytes: &[u8]) -> Result<(), String> {
        let path = self.file(label)?;
        if maker.contains('\n') {
            return Err("its maker's name is of several lines".into());
        }
        let sides: String = extent.iter().map(|n| format!(" {n}")).collect();
        let said = format!("maker {maker}\nlabel {label}\nextent{sides}\nbytes {}\n\n", bytes.len());
        let head = format!("{FORM} {:016x}\n{said}", digest(&[said.as_bytes(), bytes]));
        let size = (head.len() + bytes.len()) as u64;
        if size > self.limit {
            return Err(format!("its {size} bytes are more than all data may take, {} ({DATA_LIMIT})", self.limit));
        }
        let dir = &self.files.at;
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        remove_left(dir);
        let (part, mut file) = locked_beside(&path)?;
        let done = (|| {
            file.write_all(head.as_bytes())?;
            file.write_all(bytes)?;
            file.set_modified(SystemTime::now())?;
            // On the disk before it takes its place: a machine going down leaves no half there.
            file.sync_all()
        })();
        let done = done.map_err(|e: std::io::Error| format!("{}: {e}", part.display()));
        // Locked until it is in its place: let go before, another would remove it as left.
        let placed = done.and_then(|()| place(&part, &path)).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        });
        drop(file);
        placed
    }
}

/// What a node instance made, to be written as the user's data ([`write_later`]).
pub(crate) struct Later {
    /// The label it is kept under, and the node that made it.
    pub(crate) file: String,
    pub(crate) maker: String,
    pub(crate) extent: Vec<u32>,
    pub(crate) words: Arc<[u32]>,
    /// The labels of what it takes the place of: removed once it is written.
    pub(crate) instead: Vec<String>,
}

/// Which node instance of which pipeline made a value.
type By = (u64, String);

/// What waits to be written, the oldest first, and whether a thread is writing.
#[derive(Default)]
struct Waiting {
    values: Vec<(By, Later)>,
    writing: bool,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { values: vec![], writing: false });
/// Told when nothing waits and nothing is written any more.
static WRITTEN: Condvar = Condvar::new();

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// `later`, made by `by`, is written in the background, after what waits: one value at a time, one
/// that still waits replaced by a newer of the same node instance. What cannot be written is a
/// warning.
pub(crate) fn write_later(by: By, mut later: Later) {
    let mut all = waiting();
    if let Some((_, before)) = all.values.iter_mut().find(|v| v.0 == by) {
        later.instead.append(&mut before.instead);
        *before = later;
    } else {
        all.values.push((by, later));
    }
    if all.writing {
        return;
    }
    let started = std::thread::Builder::new().name("keeping data".into()).spawn(write_all);
    match started {
        Ok(_) => all.writing = true,
        Err(e) => {
            all.values.clear();
            eprintln!("warning: what node instances made is not kept on disk: no thread to write it: {e}");
        }
    }
}

/// Writes what waits until nothing does.
fn write_all() {
    /// Whatever ends the writing, nothing waits for it.
    struct Over;
    impl Drop for Over {
        fn drop(&mut self) {
            waiting().writing = false;
            WRITTEN.notify_all();
        }
    }
    let mut over = None;
    loop {
        let mut all = waiting();
        if all.values.is_empty() {
            // Within the lock: what comes after starts another thread.
            all.writing = false;
            std::mem::forget(over.take());
            WRITTEN.notify_all();
            return;
        }
        over.get_or_insert(Over);
        let (_, Later { file, maker, extent, words, instead }) = all.values.remove(0);
        drop(all);
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let wrote = Data::of_user().map_err(|e| format!("warning: what `{maker}` made is not kept on disk: {e}")).and_then(|data| {
            data.write(&file, &maker, &extent, &bytes)?;
            instead.iter().filter(|i| **i != file).for_each(|i| _ = data.remove(i));
            Ok(())
        });
        if let Err(why) = wrote {
            eprintln!("{why}");
        }
    }
}

/// Waits until all that was given to be kept on disk is written.
pub fn written() {
    let mut all = waiting();
    while all.writing {
        all = WRITTEN.wait(all).unwrap_or_else(|e| e.into_inner());
    }
}

/// A new file beside `path`, locked, by which others know that it is being written.
fn locked_beside(path: &Path) -> Result<(PathBuf, File), String> {
    loop {
        let part = beside(path);
        let said = |e: std::io::Error| format!("{}: {e}", part.display());
        let file = match File::options().write(true).create_new(true).open(&part) {
            // Left by a process of the same number.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            made => made.map_err(said)?,
        };
        file.lock().map_err(|e| {
            let _ = fs::remove_file(&part);
            said(e)
        })?;
        // Another may have locked it first, as one left, and removed it; once locked here with
        // its name still there, none can.
        if part.exists() {
            return Ok((part, file));
        }
    }
}

/// The kept file at `path`, to be read: once its writer, who holds it locked until it is in its
/// place, has let go of it (on Windows a lock keeps readers out).
fn opened(path: &Path) -> std::io::Result<File> {
    let file = File::open(path)?;
    file.lock_shared()?;
    Ok(file)
}

/// Removes from `dir` the files whose writers ended before finishing them: those no one holds
/// locked.
fn remove_left(dir: &Path) {
    for path in within(dir).into_iter().filter(|p| p.extension().is_some_and(|x| x == PART)) {
        if let Ok(file) = File::options().write(true).open(&path)
            && file.try_lock().is_ok()
        {
            let _ = fs::remove_file(&path);
        }
    }
}

/// A digest of `parts` one after the other, each taken eight bytes at a time, its last filled up
/// with zeros: a step per eight bytes that undoes neither what came before nor the bytes, so two
/// texts differing in one place never have the same.
fn digest(parts: &[&[u8]]) -> u64 {
    let step = |h: u64, w: &[u8]| {
        let mut eight = [0; 8];
        eight[..w.len()].copy_from_slice(w);
        (h ^ u64::from_le_bytes(eight)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    };
    parts.iter().flat_map(|p| p.chunks(8)).fold(0xcbf2_9ce4_8422_2325, step)
}

/// The maker the header of the file `bytes` names, if that much of it is there.
fn maker_in(bytes: &[u8]) -> Option<String> {
    let mut lines = bytes.split_inclusive(|&b| b == b'\n').skip(1);
    let line = std::str::from_utf8(lines.next()?).ok()?;
    Some(line.strip_prefix("maker ")?.strip_suffix('\n')?.to_string())
}

/// The maker the header of the file at `path` names, if it can be read there.
fn maker_of(path: &Path) -> Option<String> {
    let mut head = vec![];
    opened(path).and_then(|f| f.take(HEADER).read_to_end(&mut head)).ok()?;
    maker_in(&head)
}

/// What the listing says the data at `path` is of.
fn described(path: &Path) -> String {
    maker_of(path).map_or("not recorded".into(), |m| format!("made by `{m}`"))
}

/// The value the file `bytes` of `label` holds, or what is wrong with the file.
fn whole(mut bytes: Vec<u8>, label: &str) -> Result<Value, String> {
    let first = bytes.iter().position(|&b| b == b'\n').ok_or("its first line is cut short")? + 1;
    let end = bytes.windows(2).position(|w| w == b"\n\n").ok_or("its header is cut short")? + 2;
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).map_err(|_| "its header is no text");
    let (stated, said) = (text(&bytes[..first])?, text(bytes.get(first..end).unwrap_or_default())?);
    let line = |name: &str| said.lines().find_map(|l| l.strip_prefix(name)).ok_or(format!("its header has no {name}"));
    let length = line("bytes")?.trim().parse::<usize>().map_err(|_| "its header states no length")?;
    if bytes.len() - end != length {
        return Err(format!("it holds {} bytes of data and states {length}", bytes.len() - end));
    }
    let payload = bytes.split_off(end);
    if stated != format!("{FORM} {:016x}\n", digest(&[said.as_bytes(), &payload])) {
        return Err("what it holds is not what its digest was made of".into());
    }
    let own = line("label ")?;
    if own != label {
        return Err(format!("it is of the label {own}"));
    }
    let extent = line("extent")?.split_whitespace().map(|n| n.parse().map_err(|_| "its extent is no numbers"));
    Ok(Value { maker: line("maker ")?.to_string(), extent: extent.collect::<Result<_, _>>()?, bytes: payload })
}
