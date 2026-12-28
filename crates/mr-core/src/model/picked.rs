//! Cases picked by hand, given one a run by a node: values that exercise what a random draw seldom
//! meets, each with the reason it is there in a few words.
//!
//! Which case a run gives follows from the node's seed, the run and the list ([`which`]), never from
//! how long it runs; a case appended to a list changes nothing but the places that come to give it.
//! A list has [`PLACES`]: one no longer is given whole by the first seeds, [`RUNS`] runs of each.
use crate::{GivenSoFar, Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Knobs, Out, Port, Read, Write};

/// Cases in the order given, each with why it is there.
pub type Cases<V> = Vec<(&'static str, V)>;

/// The runs of one seed before the place where the next seed begins.
pub const RUNS: usize = 4;

/// The places of a list: the runs of the first three seeds, one after another.
pub const PLACES: usize = 3 * RUNS;

/// The place in a list of `n` cases (one at least) of the one that run `run` (0 the first)
/// of a generator of seed `seed` gives: seed 1 starts at the first, each seed after where the
/// [`RUNS`] of the one before it end. A place past the list gives what the place less
/// its highest power of two gives, so that a list one case longer gives the new case or what it
/// gave before.
pub fn which(seed: u32, run: u32, n: usize) -> usize {
    assert!(n > 0, "no case to give");
    let mut place = u64::from(seed.wrapping_sub(1)) * RUNS as u64 + u64::from(run);
    while place >= n as u64 {
        place -= 1 << place.ilog2();
    }
    place as usize
}

/// The knob `seed` of a generator of picked cases, which states its default.
pub fn seed(default: f64) -> KnobDecl {
    KnobDecl { name: "seed", default: Some(default), doc: "where in the list of cases it starts", step: 1.0, ..Default::default() }
}

struct NodeInstance<V> {
    cases: Cases<V>,
    seed: u32,
    run: u32,
    /// What it gave, where its output is one of changes.
    given: Option<GivenSoFar>,
}

impl<V: Clone + Send + Sync + 'static> DynInstance for NodeInstance<V> {
    fn call(&mut self, _: usize, io: &mut Io) {
        if io.anew().is() {
            let given = self.given.as_ref().expect("told after a first call, of an output of changes");
            return io.put::<V>(0, given.all());
        }
        let (_, value) = &self.cases[which(self.seed, self.run, self.cases.len())];
        let mut value = value.clone();
        let port = &io.ports[1][0];
        if port.standing().map_or(port.changes, |m| m.changes).is_some() {
            value = self.given.get_or_insert_with(|| GivenSoFar::new(port.clone())).keep(value);
        }
        io.put::<V>(0, value);
        self.run += 1;
    }
}

/// The one function of a generator of picked cases, called once a run, writing its output as
/// `how` says; the generator adds the API its values are made in.
pub fn give(how: Out) -> FnDecl {
    FnDecl { reads: vec![Read::State], writes: vec![Write::State, Write::Output { port: 0, how }], anew: true, ..FnDecl::new("give", Domain::Once) }
}

/// The generator of the cases `cases` gives of its knobs (`seed`, its default `at`, then
/// `knobs`), one a run, written to `output` by `function` ([`give`]).
pub fn node<V: Clone + Send + Sync + 'static>(
    output: Port,
    function: FnDecl,
    at: f64,
    knobs: Vec<KnobDecl>,
    cases: impl Fn(&Knobs) -> Cases<V> + Send + Sync + 'static,
) -> Node {
    Node {
        outputs: vec![output],
        knobs: std::iter::once(seed(at)).chain(knobs).collect(),
        functions: vec![function],
        ..Node::new(crate::instance_maker(move |k: &Knobs| Box::new(NodeInstance { cases: cases(k), seed: k.get("seed") as u32, run: 0, given: None })))
    }
}
