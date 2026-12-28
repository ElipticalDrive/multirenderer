//! A box: a compiled pipeline as a file any program loads and runs, and all the two know of each
//! other. A box exports one symbol ([`SYMBOL`]), a table of five functions ([`Interface`]); all
//! else is values ([`Value`]) at numbered ports, which its listing names ([`Port`]). What a
//! program needs to load one and call it is [`Loaded`] and [`Running`]; the inside of a box is
//! made elsewhere and is no matter of this crate, which depends on no part of it.
//!
//! What this interface does not have yet, and where it will stand:
//! - The findings of a running pipeline, and the words of why it refused a value or failed, will be
//!   an output of every box named `said`; until then [`Interface::open`] alone gives words, and any
//!   other refusal is told by its answer ([`Refused`]).
//! - A box going on from another's state will be given that one as `from`; any but none is refused.
//! - Of the functions a host gives a box ([`Host`]) there is the one that lends a file to read; one
//!   to write, a device and news of a port will stand beside it.
//!
//! **Threads**: any thread may call. The calls of one box wait for each other, so a value put while
//! another thread takes one enters after that run.
use std::{ffi::c_void, mem::MaybeUninit, slice};

mod listing;
mod load;
pub use listing::{Knob, Port, Side, listed, listing};
pub use load::{Loaded, Refused, Running};

/// What a host and a box compare before anything else: made of this file's text, so that no two
/// forms of the interface share one.
pub const KEY: u64 = digest(include_str!("lib.rs").as_bytes(), START);

/// The symbol a box exports: its [`Interface`].
pub const SYMBOL: &str = "mr_box";

const START: u64 = 0xcbf2_9ce4_8422_2325;

/// `bytes` taken into the digest `into` (FNV-1a).
const fn digest(bytes: &[u8], mut into: u64) -> u64 {
    let mut i = 0;
    while i < bytes.len() {
        into = (into ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    into
}

/// The number of the type named `ty` whose values hold `parts`: a value and its port have the same.
pub fn type_number(ty: &str, parts: &[impl AsRef<str>]) -> u64 {
    parts.iter().fold(digest(ty.as_bytes(), START), |d, p| digest(p.as_ref().as_bytes(), digest(&[0], d)))
}

/// The answers of [`Interface::put`] and [`Interface::take`]: done.
pub const DONE: u32 = 0;
/// Nothing new at the port, and none asked to be made.
pub const NOTHING: u32 = 1;
/// The box has no such port on that side.
pub const NO_PORT: u32 = 2;
/// The value is of another type than the port, or in a form it does not take.
pub const WRONG_TYPE: u32 = 3;
/// The value is of the port's type, and the port refuses it.
pub const WRONG_VALUE: u32 = 4;
/// The box has failed, by this call or before it: it answers so until it is closed.
pub const FAILED: u32 = 5;

/// The form of a value in the memory of the process: its bytes ([`Value::bytes`]), of a port those
/// of its type's stored form, of a knob those of one `f64`.
pub const HOST: u32 = 0;
/// The form of a value where it lives on a device: what its API's back end holds it by
/// ([`Value::handle`]), for code built with the library the box was built with.
pub const DEVICE: u32 = 1;

/// A value handed over: whoever is given it has it until it is dropped, which tells whoever made it,
/// once. Until then what it holds does not change.
#[repr(C)]
pub struct Value {
    form: u32,
    /// The width and height of the grid it was written over, 0 where there is none.
    extent: [u32; 2],
    /// What it is of ([`type_number`]).
    of: u64,
    at: *const c_void,
    /// How many bytes it fills, wherever they are.
    len: usize,
    /// The run of the box that made it: values of one number are of one run.
    number: u64,
    owner: *mut c_void,
    release: extern "C" fn(*mut c_void),
}

// SAFETY: a value's owner may be sent and shared ([`Value::owning`]), and nothing else is reached.
unsafe impl Send for Value {}
// SAFETY: as above; a value is only read.
unsafe impl Sync for Value {}

extern "C" fn dropped<T>(owner: *mut c_void) {
    // SAFETY: made of a box of a `T` by `Value::owning`, and handed back once, by `Value::drop`.
    drop(unsafe { Box::from_raw(owner.cast::<T>()) });
}

impl Value {
    /// A value of type `of`, held by `owner` as long as anyone has it: `at` says where in it.
    fn owning<T: Send + Sync + 'static>(owner: T, of: u64, form: u32, at: impl FnOnce(&T) -> (*const c_void, usize)) -> Value {
        let owner = Box::new(owner);
        let (at, len) = at(&owner);
        Value { form, extent: [0; 2], of, at, len, number: 0, owner: Box::into_raw(owner).cast(), release: dropped::<T> }
    }

    /// The words `words` holds, a value of type `of` in its stored form.
    pub fn words(words: impl AsRef<[u32]> + Send + Sync + 'static, of: u64) -> Value {
        Value::owning(words, of, HOST, |w| (w.as_ref().as_ptr().cast(), size_of_val(w.as_ref())))
    }

    /// The number `value`, of a knob.
    pub fn number(value: f64) -> Value {
        Value::owning(value, type_number(Port::NUMBER, &[""; 0]), HOST, |v| ((v as *const f64).cast(), size_of::<f64>()))
    }

    /// The text `text`, of no port.
    pub fn text(text: String) -> Value {
        Value::owning(text, 0, HOST, |t| (t.as_ptr().cast(), t.len()))
    }

    /// `len` bytes of type `of` on a device, held there by `handle`.
    pub fn on_device<T: Send + Sync + 'static>(handle: T, of: u64, len: usize) -> Value {
        Value::owning(handle, of, DEVICE, |h| ((h as *const T).cast(), len))
    }

    /// It, made by run `number` over a grid of `extent`.
    pub fn made(self, number: u64, extent: [u32; 2]) -> Value {
        let mut made = self;
        (made.number, made.extent) = (number, extent);
        made
    }

    pub fn form(&self) -> u32 {
        self.form
    }

    pub fn of(&self) -> u64 {
        self.of
    }

    pub fn run(&self) -> u64 {
        self.number
    }

    pub fn extent(&self) -> [u32; 2] {
        self.extent
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Its bytes; `None` where they are not in this process's memory.
    pub fn bytes(&self) -> Option<&[u8]> {
        // SAFETY: a value of this form points at `len` bytes its owner holds, unchanged while it does.
        (self.form == HOST).then(|| unsafe { slice::from_raw_parts(self.at.cast(), self.len) })
    }

    /// Its words; `None` where its bytes are no whole words of this process's memory.
    pub fn as_words(&self) -> Option<&[u32]> {
        // SAFETY: any bits are a word.
        let (before, words, after) = unsafe { self.bytes()?.align_to::<u32>() };
        (before.is_empty() && after.is_empty()).then_some(words)
    }

    /// Its text; what is no UTF-8 in it replaced.
    pub fn as_text(&self) -> String {
        String::from_utf8_lossy(self.bytes().unwrap_or_default()).into_owned()
    }

    /// Where its handle is ([`DEVICE`]); `None` where it is in this process's memory.
    pub fn handle(&self) -> Option<*const c_void> {
        (self.form == DEVICE).then_some(self.at)
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        (self.release)(self.owner);
    }
}

/// Text lent for one call, in UTF-8.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    at: *const u8,
    len: usize,
}

impl Text {
    pub fn of(text: &str) -> Text {
        Text { at: text.as_ptr(), len: text.len() }
    }

    /// The text it lends.
    ///
    /// # Safety
    /// What it was made of still stands ([`Text::of`]).
    pub unsafe fn read(&self) -> Result<String, String> {
        // SAFETY: as the caller says.
        let bytes = unsafe { slice::from_raw_parts(self.at, self.len) };
        String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())
    }
}

/// A file lent to a box: whoever is given it has it until it is dropped, which tells the host, once.
#[repr(C)]
pub struct File {
    owner: *mut c_void,
    size: u64,
    read: unsafe extern "C" fn(owner: *const c_void, at: u64, into: *mut u8, len: usize) -> bool,
    release: extern "C" fn(*mut c_void),
}

// SAFETY: a file's owner may be sent and shared ([`File::owning`]), and nothing else is reached.
unsafe impl Send for File {}
// SAFETY: as above; its owner is only read.
unsafe impl Sync for File {}

/// What a host reads a file it lends by, wherever it has it.
pub trait Bytes: Send + Sync {
    /// How many bytes it has.
    fn size(&self) -> u64;
    /// Fills `into` with those from the byte `at` on; whether it did.
    fn read(&self, at: u64, into: &mut [u8]) -> bool;
}

unsafe extern "C" fn read<T: Bytes>(owner: *const c_void, at: u64, into: *mut u8, len: usize) -> bool {
    // SAFETY: made of a box of a `T` by `File::owning`, and `into` has room for `len` bytes, set.
    let (owner, into) = unsafe { (&*owner.cast::<T>(), slice::from_raw_parts_mut(into, len)) };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| owner.read(at, into))).unwrap_or(false)
}

impl File {
    /// The file `owner` reads.
    pub fn owning<T: Bytes + 'static>(owner: T) -> File {
        let size = owner.size();
        File { owner: Box::into_raw(Box::new(owner)).cast(), size, read: read::<T>, release: dropped::<T> }
    }
}

impl Bytes for File {
    fn size(&self) -> u64 {
        self.size
    }
    fn read(&self, at: u64, into: &mut [u8]) -> bool {
        // SAFETY: its owner stands until it is dropped, and `into` is as long as is said.
        unsafe { (self.read)(self.owner, at, into.as_mut_ptr(), into.len()) }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        (self.release)(self.owner);
    }
}

/// What a host gives a box as it opens: what the box may ask of it until it is closed, from any
/// thread.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Host {
    ctx: *const c_void,
    /// Lends the file `name` (`INSTANCE.FILE`) into `into`, written only where it says it does:
    /// where it has none of that name, a node instance reading it is refused.
    file: unsafe extern "C" fn(ctx: *const c_void, name: Text, into: *mut File) -> bool,
}

// SAFETY: what `ctx` leads to is shared ([`Lends`]), and nothing else is reached.
unsafe impl Send for Host {}
// SAFETY: as above.
unsafe impl Sync for Host {}

/// What gives a host's files by their names.
pub type Lends = dyn Fn(&str) -> Option<File> + Send + Sync;

unsafe extern "C" fn lend(ctx: *const c_void, name: Text, into: *mut File) -> bool {
    // SAFETY: made of such a function by `Host::lending`, which stands as long as the box is open;
    // the name stands during the call.
    let (lends, name) = unsafe { (&*ctx.cast::<Box<Lends>>(), name.read()) };
    let file = name.ok().and_then(|name| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lends(&name))).ok()?);
    // SAFETY: the box has room there for a file.
    file.map(|file| unsafe { into.write(file) }).is_some()
}

impl Host {
    /// The host whose files `lends` gives.
    ///
    /// # Safety
    /// `lends` stays where it is until every box given this is closed.
    // The box it lies in has the plain address the host keeps; what it holds, a trait's, has none.
    #[allow(clippy::borrowed_box)]
    pub unsafe fn lending(lends: &Box<Lends>) -> Host {
        Host { ctx: (lends as *const Box<Lends>).cast(), file: lend }
    }

    /// Its file `name`, if it has one.
    ///
    /// # Safety
    /// The box it was given to is open, or opening.
    pub unsafe fn file(&self, name: &str) -> Option<File> {
        let mut into = MaybeUninit::uninit();
        // SAFETY: the name stands during the call, `into` has room, and it is written where so said.
        unsafe { (self.file)(self.ctx, Text::of(name), into.as_mut_ptr()).then(|| into.assume_init()) }
    }
}

/// What stands behind the pointer to an open box: known to the box alone.
#[repr(C)]
pub struct Open {
    _inside: [u8; 0],
}

/// What a box exports. No crash inside leaves these functions.
#[repr(C)]
pub struct Interface {
    /// [`KEY`], read before anything else of it.
    pub key: u64,
    /// What the box says of itself, nothing of it opened: its ports ([`listing()`]), as text.
    pub listing: extern "C" fn() -> Value,
    /// Opens it: `host` what it may ask of whoever runs it, `given` the run's own configuration, a
    /// line `NAME=VALUE` each; `from` none (null).
    /// Null where it does not open: then, and only then, `why` is written.
    pub open: unsafe extern "C" fn(host: Host, given: Text, from: *mut Open, why: *mut Value) -> *mut Open,
    /// Gives input `port` the value `value`, which the box drops, taken or refused.
    pub put: unsafe extern "C" fn(open: *mut Open, port: u32, value: Value) -> u32,
    /// Takes output `port`'s next value into `into`, written only where the answer is [`DONE`]:
    /// what the last run made and nobody took, else, with `wait`, what a run made now on this
    /// thread gives; without, [`NOTHING`]. `form` is the form wanted, from the next run on: a
    /// value may come as [`HOST`] all the same, as its own form says. An output no one ever took
    /// is not read back from its device.
    pub take: unsafe extern "C" fn(open: *mut Open, port: u32, form: u32, wait: bool, into: *mut Value) -> u32,
    /// Ends it. The values taken from it stay as long as they are held.
    pub close: unsafe extern "C" fn(open: *mut Open),
}
