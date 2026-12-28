//! Memory of a device that any process of the machine opens ([`Shared`]).
use std::{
    any::Any,
    io,
    sync::{Arc, Weak},
};

use crate::{Buf, wire::{In, Out, Wire}};

/// An output in memory of its device that any process of the machine opens
/// ([`crate::Backend::open_shared`] of the API `api`, on the same device). While any clone of it is
/// held, or what was opened from it, the memory keeps this value: what the pipeline gives next is
/// in other memory.
#[derive(Clone)]
pub struct Shared {
    /// The API, by name, whose back end gave it.
    pub api: String,
    /// What names the memory to that API's back ends; only they read it.
    pub token: String,
    /// The memory's number among those its process gave: the same memory, given again with
    /// another value, has the same.
    pub id: u64,
    /// How many words the value fills.
    pub words: usize,
    /// Held as long as the memory is to stay as it is: where it was made, its buffer; across a
    /// connection, what tells whether anything here still holds it.
    pub(crate) held: Buf,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shared {{ api: {:?}, token: {:?}, id: {}, words: {} }}", self.api, self.token, self.id, self.words)
    }
}

/// The same memory, as much of it.
impl PartialEq for Shared {
    fn eq(&self, o: &Shared) -> bool {
        (&self.api, &self.token, self.id, self.words) == (&o.api, &o.token, o.id, o.words)
    }
}

impl Eq for Shared {}

impl Shared {
    /// What tells whether anything still holds it.
    pub(crate) fn holders(&self) -> Weak<dyn Any + Send + Sync> {
        Arc::downgrade(&self.held)
    }
}

impl Wire for Shared {
    fn put(&self, m: Out) -> Out {
        m.str(&self.api).str(&self.token).u64(self.id).u64(self.words as u64)
    }

    fn take(m: &mut In) -> io::Result<Shared> {
        Ok(Shared { api: m.str()?, token: m.str()?, id: m.u64()?, words: m.u64()? as usize, held: Arc::new(()) })
    }
}
