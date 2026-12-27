//! Named pipes of a test's own, by which it holds a file being read or written: opening a pipe
//! waits until its other end is opened, so what reads or writes the file stands until the test
//! comes with the other end. An end left alone does not stand for ever: its test fails, said what
//! it waited for.
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::FileTypeExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

/// How long the ends of a pipe may take to meet, from when it is made: what the code under test
/// does until then is seconds of work on a loaded machine.
const ALONE: Duration = Duration::from_secs(120);

/// A named pipe at `path`. Its ends not met in time, it is taken away, whoever stands in opening it
/// goes on (reading nothing, or writing to nobody), and its test fails ([`Pipe::read`], or as the
/// pipe is dropped).
pub struct Pipe {
    path: PathBuf,
    ends: Arc<(Mutex<Ends>, Condvar)>,
}

#[derive(Default)]
struct Ends {
    /// Who the test's end waits for, once the test came with it.
    waits: Option<&'static str>,
    met: bool,
    /// What was waited for in vain.
    alone: Option<String>,
    dropped: bool,
}

impl Ends {
    fn in_vain(&self, path: &Path) -> String {
        let waited = self.waits.unwrap_or("the test to come with its end");
        format!("the pipe {}: waited in vain for {waited}", path.display())
    }
}

impl Pipe {
    /// A pipe `name` in the test's own directory in this process ([`super::own_dir`]): the same
    /// test run beside it by another process has another.
    pub fn new(name: &str) -> Pipe {
        Pipe::at(super::own_dir().join(name))
    }

    /// A pipe at `path`, a place of this run's own.
    pub fn at(path: PathBuf) -> Pipe {
        Pipe::watched(Pipe::made(path), ALONE)
    }

    /// A pipe in place of the file `path`, in one step and with its time: what watches the file by
    /// its time does not see it change.
    pub fn over(path: &Path) -> Pipe {
        let beside = path.with_extension("held");
        Pipe::made(beside.clone());
        assert!(Command::new("touch").arg("-r").args([path, &beside]).status().unwrap().success());
        fs::rename(&beside, path).unwrap();
        Pipe::watched(path.into(), ALONE)
    }

    /// A named pipe made at `path`, which nobody watches yet.
    pub fn made(path: PathBuf) -> PathBuf {
        // Left by an earlier process of this one's number.
        let _ = fs::remove_file(&path);
        assert!(Command::new("mkfifo").arg(&path).status().unwrap().success());
        path
    }

    /// The pipe standing at `path`, its ends to meet within `most`.
    pub fn watched(path: PathBuf, most: Duration) -> Pipe {
        let pipe = Pipe { path, ends: Arc::default() };
        let (path, ends) = (pipe.path.clone(), pipe.ends.clone());
        std::thread::spawn(move || {
            let over = |e: &mut Ends| !e.met && !e.dropped;
            let (mut e, _) = ends.1.wait_timeout_while(ends.0.lock().unwrap(), most, over).unwrap();
            if over(&mut e) {
                let why = format!("{} for {most:?}", e.in_vain(&path));
                eprintln!("{why}");
                e.alone = Some(why);
                let_go(&path);
            }
        });
        pipe
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What is written to it, whole.
    pub fn read(&self) -> Vec<u8> {
        self.ends.0.lock().unwrap().waits = Some("a writer");
        let file = fs::File::open(&self.path);
        met(&self.ends);
        if let Some(why) = self.alone() {
            panic!("{why}");
        }
        let mut read = vec![];
        file.unwrap().read_to_end(&mut read).unwrap();
        read
    }

    /// Writes `text` to it at every read (a program's file is read again as its host is built),
    /// from a thread of its own, until it is dropped: each time a while after the last, its reader
    /// having read it to its end (written again at once, the pipe still open, a reader would read
    /// it twice).
    pub fn serve(&self, text: impl AsRef<[u8]>) {
        let (path, ends, text) = (self.path.clone(), self.ends.clone(), text.as_ref().to_vec());
        ends.0.lock().unwrap().waits = Some("a reader");
        std::thread::spawn(move || {
            while let Ok(mut file) = fs::OpenOptions::new().write(true).open(&path) {
                if !met(&ends) {
                    return;
                }
                // A reader that leaves before the end fails that write alone.
                let _ = file.write_all(&text);
                drop(file);
                std::thread::sleep(Duration::from_millis(200));
            }
        });
    }

    fn alone(&self) -> Option<String> {
        self.ends.0.lock().unwrap().alone.clone()
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let mut e = self.ends.0.lock().unwrap();
        e.dropped = true;
        self.ends.1.notify_all();
        let why = e.alone.clone().or_else(|| (e.waits.is_some() && !e.met).then(|| e.in_vain(&self.path)));
        drop(e);
        let_go(&self.path);
        if let Some(why) = why.filter(|_| !std::thread::panicking()) {
            panic!("{why}");
        }
    }
}

/// An end was opened by the other's coming; false where that was only [`let_go`].
fn met(ends: &(Mutex<Ends>, Condvar)) -> bool {
    let mut e = ends.0.lock().unwrap();
    let real = e.alone.is_none() && !e.dropped;
    e.met |= real;
    ends.1.notify_all();
    real
}

/// Takes the pipe at `path` away and lets go of whoever stands in opening it: opened both ways,
/// which waits for nobody, it is the other end of each.
fn let_go(path: &Path) {
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_fifo()) {
        let both = fs::OpenOptions::new().read(true).write(true).open(path);
        let _ = fs::remove_file(path);
        drop(both);
    }
}
