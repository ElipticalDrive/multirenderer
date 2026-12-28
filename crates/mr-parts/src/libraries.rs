//! The shared libraries this process runs, each with the identity of the file it was loaded from,
//! and the compiler they were built with: what is needed to build code against them and load it.
//! What differs per system stands here alone (`system`); a library's file name is
//! [`std::env::consts`]'s on every one.
use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::path::{Path, PathBuf};

/// The compiler this library was built with, by its path in its sysroot: what is built against it
/// must be built by the same. Asked of it at the build, not found by where std was loaded from,
/// which may be a copy beside the pipeline.
pub fn rustc() -> &'static Path {
    Path::new(include_str!(concat!(env!("OUT_DIR"), "/rustc.txt")))
}

/// Why the pipeline `tool` of the Rust toolchain was not run, `e` being what starting it said: in
/// one line, that the toolchain is not there and what installs it, where there is no such pipeline.
pub fn unstarted(tool: &Path, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => {
            let tool = tool.display();
            format!("the Rust toolchain is not found: `{tool}` is missing; `install.py` installs it")
        }
        _ => format!("running {}: {e}", tool.display()),
    }
}

/// A library this process runs: where it was loaded from, and which file that was.
#[derive(Debug)]
pub struct Running {
    pub path: PathBuf,
    id: system::Id,
}

impl Running {
    /// The file at `path`, as one loaded.
    #[cfg(test)]
    pub fn of(path: &Path) -> Self {
        Running { path: path.into(), id: system::id(path).unwrap() }
    }

    /// Whether the file at its path is still the one loaded. A build is linked against the
    /// file there, so one built against a library replaced on disk (rebuilt while the process
    /// runs) would not fit the one loaded. Windows lets nothing write, remove or rename over a
    /// file while it is loaded, so there a rebuild fails instead and this holds; but it lets the
    /// file be renamed and another take its name, which is told here as on any system.
    pub fn unchanged(&self) -> Result<(), String> {
        match system::id(&self.path).map_err(|e| format!("{}: {e}", self.path.display()))? == self.id {
            true => Ok(()),
            false => Err(format!(
                "{} was replaced on disk since this process loaded it: a build linked against it \
                 would not fit (start the process anew to build)",
                self.path.display()
            )),
        }
    }
}

/// The library `name` (without what the system puts before and after it) this process runs; an
/// error where it runs none or several of that name.
pub fn running(name: &str) -> Result<Running, String> {
    let file = format!("{DLL_PREFIX}{name}{DLL_SUFFIX}");
    let mut found = system::all().map_err(|e| format!("the libraries this process runs are not told: {e}"))?;
    found.retain(|l| l.path.file_name().is_some_and(|f| f == file.as_str()));
    match found.len() {
        1 => Ok(found.remove(0)),
        _ => Err(format!("cannot tell which `{file}` this process runs (found {found:?})")),
    }
}

/// The files the shared library at `path` is made of, that itself first: what is linked against it
/// needs them all beside each other.
pub fn made_of(path: &Path) -> Vec<PathBuf> {
    std::iter::once(path.to_path_buf()).chain(system::import(path).filter(|p| p.is_file())).collect()
}

/// The libraries are the files mapped into the process (`/proc/self/maps`; a system without it
/// tells none), a file its inode.
#[cfg(not(windows))]
mod system {
    use super::{Running, Path, PathBuf};

    pub type Id = u64;

    pub fn all() -> std::io::Result<Vec<Running>> {
        let maps = std::fs::read_to_string("/proc/self/maps")?;
        let mut out: Vec<Running> = vec![];
        for line in maps.lines() {
            let mut words = line.split_whitespace();
            let (Some(Ok(id)), Some(path)) = (words.nth(4).map(str::parse), words.next()) else { continue };
            // A library is mapped in several pieces, one after the other.
            if out.last().is_none_or(|l| l.path != Path::new(path) || l.id != id) {
                out.push(Running { path: PathBuf::from(path), id });
            }
        }
        Ok(out)
    }

    /// A library is linked against as it is.
    pub fn import(_: &Path) -> Option<PathBuf> {
        None
    }

    /// The file at `path` now.
    pub fn id(path: &Path) -> std::io::Result<Id> {
        std::fs::metadata(path).map(|m| std::os::unix::fs::MetadataExt::ino(&m))
    }
}

/// The libraries are the process's modules, a file its volume and its index there. A module's path
/// is the one it was loaded by, also once its file was renamed; which file it is, the system tells
/// by the memory it is mapped to.
#[cfg(windows)]
mod system {
    use super::{Running, Path, PathBuf};
    use std::ffi::OsString;
    use std::io::{Error, Result};
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows_sys::Win32::System::ProcessStatus::{K32EnumProcessModules, K32GetMappedFileNameW};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    pub type Id = (u32, u32, u32);

    pub fn all() -> Result<Vec<Running>> {
        let mut modules: Vec<HMODULE> = vec![std::ptr::null_mut(); 256];
        loop {
            let (room, mut needed) = (size_of_val(&modules[..]) as u32, 0);
            // SAFETY: room for `room` bytes of handles.
            if unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), room, &mut needed) } == 0 {
                return Err(Error::last_os_error());
            }
            modules.resize(needed as usize / size_of::<HMODULE>(), std::ptr::null_mut());
            if needed <= room {
                break;
            }
        }
        let mut out = vec![];
        for module in modules {
            // SAFETY: both write at most the length given; a module's handle is the address it is
            // mapped at.
            let path = text(|to, len| unsafe { GetModuleFileNameW(module, to, len) });
            let mapped = text(|to, len| unsafe { K32GetMappedFileNameW(GetCurrentProcess(), module, to, len) });
            // One unloaded meanwhile has no name, one whose file is not to be opened no identity:
            // neither is a library that code is built against.
            let (Ok(path), Ok(mapped)) = (path, mapped) else { continue };
            // The name is the system's own (`\Device\...`), which a path reaches so.
            let mut file = OsString::from(r"\\?\GLOBALROOT");
            file.push(mapped);
            if let Ok(id) = id(Path::new(&file)) {
                out.push(Running { path: PathBuf::from(path), id });
            }
        }
        Ok(out)
    }

    /// The text `write` writes to the place given it, of the length given it, returning how much.
    fn text(write: impl Fn(*mut u16, u32) -> u32) -> Result<OsString> {
        // The longest path the system knows.
        let mut to = vec![0u16; 1 << 15];
        match write(to.as_mut_ptr(), to.len() as u32) as usize {
            0 => Err(Error::last_os_error()),
            n => Ok(OsString::from_wide(&to[..n])),
        }
    }

    /// The import library of the one at `path`, which the linker reads in its place: named by it, as
    /// the toolchain's linker names it.
    pub fn import(path: &Path) -> Option<PathBuf> {
        let name = path.file_name()?.to_str()?;
        Some(path.with_file_name(if cfg!(target_env = "msvc") { format!("{name}.lib") } else { format!("lib{name}.a") }))
    }

    /// The file at `path` now.
    pub fn id(path: &Path) -> Result<Id> {
        let file = std::fs::File::open(path)?;
        let mut told = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: a file open here, and a place for what is told of it.
        match unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut told) } {
            0 => Err(Error::last_os_error()),
            _ => Ok((told.dwVolumeSerialNumber, told.nFileIndexHigh, told.nFileIndexLow)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The core this process runs is found by its name, its file unchanged; the compiler is there.
    #[test]
    fn the_core_is_found_loaded_and_its_compiler_is_there() {
        let core = running("mr_core").unwrap();
        core.unchanged().unwrap();
        assert!(running("mr_cor").is_err() && rustc().is_file(), "{}", rustc().display());
    }

    /// A file renamed away and another put in its place is another file, though of the same bytes.
    #[test]
    fn a_file_put_in_anothers_place_is_told() {
        let dir = mr_seeded::Scratch::new("libraries");
        let (path, aside) = (dir.join("one"), dir.join("aside"));
        std::fs::write(&path, b"same").unwrap();
        let of = Running::of(&path);
        of.unchanged().unwrap();
        std::fs::rename(&path, &aside).unwrap();
        std::fs::write(&path, b"same").unwrap();
        let said = of.unchanged();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(said.is_err_and(|e| e.contains("replaced on disk")));
    }
}
