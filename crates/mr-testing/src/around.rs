//! A node instance around another ([`around`]), for a node with something planted in its calls: made to
//! fail, to give wrong values, watched, timed. Of the core alone, so the library's own unit tests are
//! built with it too.
use mr_core::{DynInstance, GridSize, Io, Knobs, Splitting};

/// [`around`].
struct Around<F> {
    inner: Box<dyn DynInstance>,
    call: F,
}

// A method the trait gives a default is forwarded too: left out, the node inside would lose it
// in silence.
#[deny(clippy::missing_trait_methods)]
impl<F: FnMut(&mut dyn DynInstance, usize, &mut Io) + Send + 'static> DynInstance for Around<F> {
    fn call(&mut self, function: usize, io: &mut Io) {
        (self.call)(&mut *self.inner, function, io);
    }
    fn coded(&mut self) -> &mut dyn std::any::Any {
        self.inner.coded()
    }
    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        self.inner.extents()
    }
    fn number(&self) -> Option<(u64, u64)> {
        self.inner.number()
    }
    fn read_over(&self, input: usize) -> Option<GridSize> {
        self.inner.read_over(input)
    }
    fn hands_on(&self) -> bool {
        self.inner.hands_on()
    }
    fn joins(&self) -> Option<&Splitting> {
        self.inner.joins()
    }
    fn splits(&self) -> Option<&Splitting> {
        self.inner.splits()
    }
    fn set_knobs(&mut self, knobs: &Knobs) {
        self.inner.set_knobs(knobs);
    }
    fn goes_on_untold(&mut self) {
        self.inner.goes_on_untold();
    }
    fn words_version(&self) -> u64 {
        self.inner.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.inner.words()
    }
    fn words_since(&self, since: u64) -> Vec<Option<Vec<u32>>> {
        self.inner.words_since(since)
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        self.inner.grow(read)
    }
    fn grow_reads(&self) -> Vec<usize> {
        self.inner.grow_reads()
    }
    fn refusal_reads(&self) -> Vec<usize> {
        self.inner.refusal_reads()
    }
    fn refused(&self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<String> {
        self.inner.refused(read)
    }
    fn takes_words(&self) -> bool {
        self.inner.takes_words()
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.inner.take_words(words);
    }
    fn begin_anew(&mut self) -> Result<(), String> {
        self.inner.begin_anew()
    }
}

/// A node whose calls are `call`, given the node instance `inner`, the function called and what the
/// call sees; everything else asked of it is asked of `inner`.
pub fn around(inner: Box<dyn DynInstance>, call: impl FnMut(&mut dyn DynInstance, usize, &mut Io) + Send + 'static) -> Box<dyn DynInstance> {
    Box::new(Around { inner, call })
}
