//! What a host does with a box: its file loaded ([`Loaded`]), and it open ([`Running`]).
use std::{ffi::OsStr, fmt, mem::MaybeUninit, ptr};

use crate::{DONE, FAILED, Host, Interface, KEY, Lends, NO_PORT, NOTHING, Open, Port, SYMBOL, Side, Text, Value, WRONG_TYPE, WRONG_VALUE, listed};

/// A box's file loaded: it stays so until the process ends, as threads and values of it may.
#[derive(Clone)]
pub struct Loaded {
    interface: &'static Interface,
    /// Its ports, by number.
    pub ports: Vec<Port>,
}

/// The library at `path`, what it needs looked for beside it too.
fn library(path: &OsStr) -> Result<libloading::Library, libloading::Error> {
    #[cfg(windows)]
    {
        use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library};
        // SAFETY: as for any other system, below.
        unsafe { Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH).map(Into::into) }
    }
    #[cfg(not(windows))]
    // SAFETY: whoever loads a box trusts it, as any code it runs.
    unsafe {
        libloading::Library::new(path)
    }
}

impl Loaded {
    /// The box in the file `path`; refused where it is none, is of another form of the interface
    /// ([`KEY`]), or its pipeline is not made.
    pub fn of(path: impl AsRef<OsStr>) -> Result<Loaded, String> {
        let path = path.as_ref();
        let said = |why: String| format!("{}: {why}", path.display());
        let library = Box::leak(Box::new(library(path).map_err(|e| said(e.to_string()))?));
        // SAFETY: the symbol is an `Interface` where its key says so, and a key is all that is read
        // of it before.
        let at = unsafe { library.get::<*const Interface>(SYMBOL.as_bytes()) };
        let at = *at.map_err(|e| said(format!("no box: {e}")))?;
        // SAFETY: as above.
        let key = unsafe { at.cast::<u64>().read_unaligned() };
        if key != KEY {
            return Err(said(format!("a box of the interface {key:016x}, not of {KEY:016x}")));
        }
        // SAFETY: its key is this interface's, and its library is never unloaded.
        Loaded::by(unsafe { &*at }).map_err(said)
    }

    /// The box `interface` is of.
    pub fn by(interface: &'static Interface) -> Result<Loaded, String> {
        let ports = listed(&(interface.listing)().as_text())?;
        Ok(Loaded { interface, ports })
    }

    /// The number of its port `name` on `side`.
    pub fn port(&self, side: Side, name: &str) -> Option<u32> {
        self.ports.iter().position(|p| p.side == side && p.name == name).map(|k| k as u32)
    }

    /// It open, given `given` ([`Interface::open`]) and lent no file, or why it does not open.
    pub fn open(&self, given: &str) -> Result<Running, String> {
        self.open_lending(given, Box::new(|_| None))
    }

    /// It open, given `given` and the files `lends` gives by their names ([`Host`]), or why it does
    /// not open.
    pub fn open_lending(&self, given: &str, lends: Box<Lends>) -> Result<Running, String> {
        let lends = Box::new(lends);
        // SAFETY: what is lent goes with the box running, after it is closed.
        let host = unsafe { Host::lending(&lends) };
        let mut why = MaybeUninit::uninit();
        // SAFETY: the text stands until the call returns, and `why` has room for a value.
        let open = unsafe { (self.interface.open)(host, Text::of(given), ptr::null_mut(), why.as_mut_ptr()) };
        if open.is_null() {
            // SAFETY: written where nothing opened.
            return Err(unsafe { why.assume_init() }.as_text());
        }
        Ok(Running { interface: self.interface, open, _lends: Some(lends) })
    }
}

/// Why a box gives or takes no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NoPort,
    WrongType,
    WrongValue,
    Failed,
}

impl Refused {
    /// What `answer` says: done, or not as nothing is new, or refused.
    fn of(answer: u32) -> Result<bool, Refused> {
        match answer {
            DONE => Ok(true),
            NOTHING => Ok(false),
            NO_PORT => Err(Refused::NoPort),
            WRONG_TYPE => Err(Refused::WrongType),
            WRONG_VALUE => Err(Refused::WrongValue),
            FAILED => Err(Refused::Failed),
            other => unreachable!("{other} is no answer of this interface"),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Refused::NoPort => "the box has no such port on that side",
            Refused::WrongType => "the value is of another type than the port, or in a form it does not take",
            Refused::WrongValue => "the port refuses the value",
            Refused::Failed => "the box has failed",
        })
    }
}

/// An open box, closed when dropped.
pub struct Running {
    interface: &'static Interface,
    open: *mut Open,
    /// What it was lent files by, let go of once it is closed.
    _lends: Option<Box<Box<Lends>>>,
}

// SAFETY: any thread may call a box.
unsafe impl Send for Running {}
// SAFETY: as above, several at once too.
unsafe impl Sync for Running {}

impl Running {
    /// The box `open`, which `interface` opened.
    ///
    /// # Safety
    /// It is open, and nobody else closes it.
    pub unsafe fn of(interface: &'static Interface, open: *mut Open) -> Running {
        Running { interface, open, _lends: None }
    }

    /// What stands open, and by which interface.
    pub fn inside(&self) -> (&'static Interface, *mut Open) {
        (self.interface, self.open)
    }

    /// [`Interface::put`].
    pub fn put(&self, port: u32, value: Value) -> Result<(), Refused> {
        // SAFETY: open until it is dropped.
        Refused::of(unsafe { (self.interface.put)(self.open, port, value) }).map(|_| ())
    }

    /// [`Interface::take`]; `None`: nothing new.
    pub fn take(&self, port: u32, form: u32, wait: bool) -> Result<Option<Value>, Refused> {
        let mut into = MaybeUninit::uninit();
        // SAFETY: open until it is dropped, and `into` has room for a value.
        let done = Refused::of(unsafe { (self.interface.take)(self.open, port, form, wait, into.as_mut_ptr()) })?;
        // SAFETY: written where it is done.
        Ok(done.then(|| unsafe { into.assume_init() }))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // SAFETY: open, and closed here alone.
        unsafe { (self.interface.close)(self.open) }
    }
}
