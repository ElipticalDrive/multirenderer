//! Whether the edges of a type are synchronous or asynchronous, as the type states it ([`Modes`]).

/// The modes of an edge type: its default, and whether it supports the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Whether an edge of it that says nothing is asynchronous.
    pub asynchronous: bool,
    /// Whether an edge of it may say the other mode.
    pub other: bool,
}

impl Modes {
    /// Synchronous, and nothing else: what is small, or read with others of one view.
    pub const SYNCHRONOUS: Modes = Modes { asynchronous: false, other: false };
    /// Asynchronous, and nothing else: a world.
    pub const ASYNCHRONOUS: Modes = Modes { asynchronous: true, other: false };

    /// It, supporting the other mode too where a pipeline says so.
    pub const fn or_other(self) -> Modes {
        Modes { other: true, ..self }
    }

    /// Whether an edge of the type may be asynchronous (`asynchronous`) or synchronous.
    pub fn takes(self, asynchronous: bool) -> bool {
        self.other || self.asynchronous == asynchronous
    }

    /// It, as said of a type.
    pub fn said(self) -> &'static str {
        match (self.asynchronous, self.other) {
            (false, false) => "synchronous only",
            (true, false) => "asynchronous only",
            (false, true) => "synchronous unless an edge says otherwise",
            (true, true) => "asynchronous unless an edge says otherwise",
        }
    }
}
