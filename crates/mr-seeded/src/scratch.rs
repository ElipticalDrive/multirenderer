//! Where the tests of every crate write their scratch files: no two runs write to one place.
use std::{
    ffi::OsStr,
    fs::{self, File, TryLockError},
    ops::Deref,
    path::{Path, PathBuf},
};

/// A directory, empty when given, that this call alone has until it is dropped, and is taken away
/// with all it holds then, also as its test fails. Or a path in it ([`Scratch::file`]), which it
/// then stands for.
///
/// The directories of one name are numbered, and a call takes the first no other call holds, in
/// this process or another, by a lock on a file beside it. So the paths of one run are the next
/// one's, as what caches a build by its source's path needs, and there are no more directories of
/// a name than calls ever held at once: what a killed run leaves (its locks end with it) is
/// emptied by the next to take its number, and by `cargo clean`.
pub struct Scratch {
    dir: PathBuf,
    path: PathBuf,
    _held: File,
    /// Left as it is when taken and when dropped ([`Scratch::kept`]).
    kept: bool,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let mut held = Scratch::taken(name);
        if held.dir.exists() {
            fs::remove_dir_all(&held.dir).unwrap();
        }
        fs::create_dir(&held.dir).unwrap();
        held.kept = false;
        held
    }

    /// As [`Scratch::new`], but what the last call of its number left in it stands, and stays: for
    /// a copy of sources a build keeps its work by, which one call at a time may change.
    pub fn kept(name: &str) -> Scratch {
        let held = Scratch::taken(name);
        fs::create_dir_all(&held.dir).unwrap();
        held
    }

    /// The first directory of `name` no call holds, held; not touched.
    fn taken(name: &str) -> Scratch {
        let all = Path::new(env!("MR_SCRATCH")).join("scratch").join(name);
        fs::create_dir_all(&all).unwrap();
        let mut n = 0;
        let held = loop {
            let lock = all.join(format!("{n}.lock"));
            let file = File::options().create(true).truncate(false).write(true).open(lock).unwrap();
            match file.try_lock() {
                Ok(()) => break file,
                Err(TryLockError::WouldBlock) => n += 1,
                Err(TryLockError::Error(e)) => panic!("{}: {e}", all.display()),
            }
        };
        let dir = all.join(n.to_string());
        Scratch { path: dir.clone(), dir, _held: held, kept: true }
    }

    /// Standing for the path `name` in the directory, at which nothing is yet.
    pub fn file(mut self, name: &str) -> Scratch {
        self.path = self.dir.join(name);
        self
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<OsStr> for Scratch {
    fn as_ref(&self) -> &OsStr {
        self.path.as_os_str()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Where a file cannot be removed (Windows, of a pipeline still running), the next to
        // take the directory removes it.
        if !self.kept {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// The directory `name` every run shares: only for files named by what they hold, each written
/// beside and moved into place, so that none is ever seen half written or changed.
pub fn shared_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("MR_SCRATCH")).join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_is_its_calls_alone_and_gone_with_it() {
        // A name of this process's own: what is asked of its numbers no other run changes.
        let name = format!("scratch-{}", std::process::id());
        let (first, second) = (Scratch::new(&name), Scratch::new(&name));
        assert!(first.is_dir() && second.is_dir() && *first != *second);
        fs::write(first.join("left"), "").unwrap();
        let was = first.to_path_buf();
        // As a killed run leaves it: its lock gone with it, its files not.
        let Scratch { _held, .. } = &first;
        _held.unlock().unwrap();
        let next = Scratch::new(&name);
        assert!(*next == *was && fs::read_dir(&next).unwrap().next().is_none());
        drop(next);
        assert!(!was.exists());
        let failed = std::panic::catch_unwind(|| {
            let held = Scratch::new(&name).file("written");
            fs::write(&held, "").unwrap();
            panic!("planted: {}", held.display());
        });
        let said = *failed.unwrap_err().downcast::<String>().unwrap();
        assert!(said.ends_with("written") && !Path::new(said.strip_prefix("planted: ").unwrap()).exists(), "{said}");
        drop((first, second));
        let kept = Scratch::kept(&name);
        fs::write(kept.join("stays"), "").unwrap();
        drop(kept);
        assert!(Scratch::kept(&name).join("stays").exists());
        fs::remove_dir_all(Path::new(env!("MR_SCRATCH")).join("scratch").join(name)).unwrap();
    }
}
