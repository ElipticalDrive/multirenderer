//! That those reading a node begin over. A node that keeps something from call to call and gives
//! changes is called for them once more than its own pace says; it reads so of a parameter of the
//! function giving them (`anew: &Anew`, read from its signature: [`crate::Signature::anew`]).

use crate::{Port, Value};

/// Whether a call is made for readers that begin over, holding nothing any more, as
/// [`crate::asking::Request::anew`] says it to a source outside the pipeline.
///
/// In such a call the function gives all it gave until now, joined, as its last call ended, and
/// nothing new: the changes it reads are empty, those that wait are the next call's. The call is
/// none it asked for ([`crate::Timer`]): what it asked for stands. What it gives reaches those that
/// begin over alone. It is never the node instance's first call.
#[derive(Clone, Copy, Debug, Default)]
pub struct Anew(pub(crate) bool);

impl Anew {
    /// Whether this call is made for readers that begin over.
    pub fn is(&self) -> bool {
        self.0
    }
}

/// What a node has given on one output of changes, joined as the output's type joins them: what a
/// call made for readers that begin over gives again ([`Anew`]).
#[derive(Clone, Debug)]
pub struct GivenSoFar {
    port: Port,
    words: Vec<u32>,
}

impl GivenSoFar {
    /// Nothing given yet on `port`, or on the member it stands as ([`Port::standing`]), holding
    /// the parts its values hold.
    pub fn new(port: Port) -> GivenSoFar {
        GivenSoFar { port: port.standing().unwrap_or(port), words: vec![] }
    }

    /// `value`, given now, kept beside what was given before.
    pub fn keep<V: Clone + Send + Sync + 'static>(&mut self, value: V) -> V {
        let (Some(join), Some(stored)) = (self.port.changes, self.port.stored) else {
            panic!("`{}` carries no changes", self.port.name)
        };
        let words = (stored.upload)(&(Box::new(value.clone()) as Value));
        let mut joined = vec![];
        join(&[&self.words, &words], &mut joined);
        self.words = joined;
        value
    }

    /// All that was given, as one value.
    pub fn all<V: 'static>(&self) -> V {
        let stored = self.port.stored.expect("a type of changes states its stored form");
        let value = (stored.download)(&self.words, None, stored.held);
        *value.downcast().expect("a value of the output's type")
    }
}
