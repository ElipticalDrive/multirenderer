//! That those reading a node begin over. A node that keeps something from call to call and gives
//! changes is called for them once more than its own pace says; it reads so of a parameter of the
//! function giving them (`anew: &Anew`, read from its signature: [`crate::Signature::anew`]).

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
