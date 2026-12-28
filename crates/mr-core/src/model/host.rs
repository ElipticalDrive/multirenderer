//! What the program running a pipeline lends the nodes of it: files to read, each by a name. A node
//! states the files it reads ([`FileDecl`]) and is handed each open ([`Knobs::file`]); it opens no
//! path. Whoever compiles a pipeline says what it lends with the library ([`Library::lend`]): a file
//! is asked for as `INSTANCE.FILE`, once a node instance, and one it does not have refuses the node
//! instance by that name before anything runs.
#[cfg(doc)]
use super::{Knobs, Library};
use std::{
    fmt,
    io::{Read, Seek, SeekFrom},
    sync::{Arc, Mutex},
};

/// A file a node reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileDecl {
    /// Its name within its node.
    pub name: &'static str,
    /// What it holds.
    pub doc: &'static str,
}

/// Bytes a host lends, wherever it has them.
pub trait Bytes: Send + Sync {
    /// How many there are.
    fn size(&self) -> u64;
    /// Fills `into` with those from the byte `at` on.
    fn read(&self, at: u64, into: &mut [u8]) -> Result<(), String>;
}

impl Bytes for Vec<u8> {
    fn size(&self) -> u64 {
        self.len() as u64
    }
    fn read(&self, at: u64, into: &mut [u8]) -> Result<(), String> {
        let from = usize::try_from(at).ok().and_then(|at| self.get(at..)?.get(..into.len()));
        into.copy_from_slice(from.ok_or("it ends before")?);
        Ok(())
    }
}

/// A file on disk a host opened.
struct OnDisk(Mutex<std::fs::File>, u64);

impl Bytes for OnDisk {
    fn size(&self) -> u64 {
        self.1
    }
    fn read(&self, at: u64, into: &mut [u8]) -> Result<(), String> {
        let mut file = self.0.lock().unwrap_or_else(|e| e.into_inner());
        file.seek(SeekFrom::Start(at)).and_then(|_| file.read_exact(into)).map_err(|e| e.to_string())
    }
}

/// A file as the node asking for it has it.
#[derive(Clone)]
pub struct File {
    name: String,
    /// None: nobody lent it. A node instance without it is refused before it runs.
    of: Option<Arc<dyn Bytes>>,
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "File({})", self.name)
    }
}

impl File {
    /// The file `name`, which nobody lent.
    pub(crate) fn none(name: &str) -> File {
        File { name: name.into(), of: None }
    }

    /// All it holds, or why it cannot be read, naming it.
    pub fn all(&self) -> Result<Vec<u8>, String> {
        let said = |why: String| format!("file `{}`: {why}", self.name);
        let of = self.of.as_ref().ok_or_else(|| said("nobody lent it".into()))?;
        let size = usize::try_from(of.size()).map_err(|e| said(e.to_string()))?;
        let mut all = vec![0; size];
        of.read(0, &mut all).map_err(said)?;
        Ok(all)
    }
}

/// What gives the bytes of a file by its name, none where there is no such file.
type Lends = Arc<dyn Fn(&str) -> Option<Arc<dyn Bytes>> + Send + Sync>;

/// What a host lends; by default nothing.
#[derive(Clone, Default)]
pub struct Host {
    file: Option<Lends>,
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Host({})", if self.file.is_some() { "files" } else { "nothing" })
    }
}

impl Host {
    /// One lending the files `file` gives by their names.
    pub fn new(file: impl Fn(&str) -> Option<Arc<dyn Bytes>> + Send + Sync + 'static) -> Host {
        Host { file: Some(Arc::new(file)) }
    }

    /// One lending the files on disk of `files` (name, path), each opened now; refused where one does
    /// not open, naming both.
    pub fn of_paths(files: &[(String, std::path::PathBuf)]) -> Result<Host, String> {
        let open = |(name, path): &(String, std::path::PathBuf)| {
            let said = |e: std::io::Error| format!("file `{name}`: {}: {e}", path.display());
            let file = std::fs::File::open(path).map_err(said)?;
            let size = file.metadata().map_err(said)?.len();
            Ok((name.clone(), Arc::new(OnDisk(Mutex::new(file), size)) as Arc<dyn Bytes>))
        };
        let files = files.iter().map(open).collect::<Result<Vec<_>, String>>()?;
        Ok(Host::new(move |name| files.iter().find(|f| f.0 == name).map(|f| f.1.clone())))
    }

    /// The files `stated` by the node of node instance `instance`; those it does not have, by the
    /// names they were asked for by, open nothing.
    pub(crate) fn lent(&self, instance: &str, stated: &[FileDecl]) -> Vec<(&'static str, File)> {
        let file = |f: &FileDecl| {
            let name = format!("{instance}.{}", f.name);
            let of = self.file.as_ref().and_then(|file| file(&name));
            (f.name, File { name, of })
        };
        stated.iter().map(file).collect()
    }

    /// Why a node instance given `files` is refused: the first nobody lent.
    pub(crate) fn lacking(files: &[(&'static str, File)]) -> Option<String> {
        let (_, file) = files.iter().find(|f| f.1.of.is_none())?;
        Some(format!("it reads the file `{}`, and whoever runs the pipeline gives no such file", file.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is read whole by its name, one there is not is named, and so is one that ends early.
    #[test]
    fn a_file_is_lent_by_its_name() {
        struct Short;
        impl Bytes for Short {
            fn size(&self) -> u64 {
                3
            }
            fn read(&self, at: u64, into: &mut [u8]) -> Result<(), String> {
                vec![1, 2].read(at, into)
            }
        }
        let host = Host::new(|name| match name {
            "n.a" => Some(Arc::new(vec![1u8, 2, 3])),
            "n.b" => Some(Arc::new(Short)),
            _ => None,
        });
        let stated = ["a", "b", "c"].map(|name| FileDecl { name, doc: "" });
        let files = host.lent("n", &stated);
        assert_eq!(files[0].1.all(), Ok(vec![1, 2, 3]));
        assert_eq!(files[1].1.all(), Err("file `n.b`: it ends before".into()));
        assert!(Host::lacking(&files).is_some_and(|why| why.contains("`n.c`")), "{files:?}");
        assert_eq!(Host::lacking(&files[..2]), None);
        assert!(Host::lacking(&Host::default().lent("n", &stated[..1])).is_some());
    }
}
