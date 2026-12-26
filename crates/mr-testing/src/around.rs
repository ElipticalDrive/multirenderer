//! A node around another, for a component with something planted in its calls: made to fail, to
//! give wrong values, watched, timed.
use mr_core::{DynNode, GridSize, Io, Library, Splitting};
use mr_parts::planted::changing::{self, KEPT, TAKE};

/// [`around`].
struct Around<F> {
    inner: Box<dyn DynNode>,
    call: F,
}

// A method the trait gives a default is forwarded too: left out, the node inside would lose it
// in silence.
#[deny(clippy::missing_trait_methods)]
impl<F: FnMut(&mut dyn DynNode, usize, &mut Io) + Send + 'static> DynNode for Around<F> {
    fn call(&mut self, function: usize, io: &mut Io) {
        (self.call)(&mut *self.inner, function, io);
    }
    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        self.inner.extents()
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
}

/// A node whose calls are `call`, given the node `inner`, the function called and what the call
/// sees; everything else asked of it is asked of `inner`.
pub fn around(inner: Box<dyn DynNode>, call: impl FnMut(&mut dyn DynNode, usize, &mut Io) + Send + 'static) -> Box<dyn DynNode> {
    Box::new(Around { inner, call })
}

/// The node `inner` with calls dropped: `drop` says before each whether it is, given the function
/// and what the call sees.
pub fn dropping(inner: Box<dyn DynNode>, mut drop: impl FnMut(usize, &Io) -> bool + Send + 'static) -> Box<dyn DynNode> {
    around(inner, move |inner, f, io| {
        if !drop(f, io) {
            inner.call(f, io);
        }
    })
}

/// The planted library ([`changing::library`]), [`KEPT`] missing the frames' readings `drops`
/// says, given the check's seed (a knob `seed`, which every check sets) and how many calls taking
/// them came before.
pub fn losing(drops: fn(u32, usize) -> bool) -> Library {
    let mut lib = changing::library();
    let mut c = lib.component(KEPT).expect("listed");
    if !c.knobs.iter().any(|k| k.name == "seed") {
        c.knobs.push(mr_core::KnobDecl { name: "seed", default: Some(0.0), doc: "the check's seed", ..Default::default() });
    }
    let new = c.new.clone();
    c.new = mr_core::node_maker(move |k| {
        let (seed, mut calls) = (k.get("seed") as u32, 0);
        dropping(new(k), move |f, _| {
            calls += (f == TAKE) as usize;
            f == TAKE && drops(seed, calls - 1)
        })
    });
    crate::remade(&mut lib, KEPT, mr_core::component_maker(move || c.clone()));
    lib
}
