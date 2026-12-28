//! Cases picked by hand, fed to a check one a run by a generator: values that exercise what a
//! random draw seldom meets, each with the reason it is there in a few words. An edge type's
//! list holds what the type's contract needs, and feeds every node reading the type; what
//! one node needs beyond it, it states itself ([`OwnCases`]), fed in its own check alone.
//!
//! Which case a run gives follows from the generator's seed, the run and the list
//! ([`which`]), never from how much a check runs; a case appended to a list changes nothing
//! but the places that come to give it. A list no longer than the places of a check
//! ([`places`]) is met whole; a longer one is refused ([`misfit`]).
use crate::scoring::{Sampling, covers, mode_sets, regions, staying};
use crate::{Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Knobs, Library, Meaning, Out, Port, Read, Write};

/// Cases in the order given, each with why it is there.
pub type Cases<V> = Vec<(&'static str, V)>;

/// The places there are: what the seeds and runs of a check give one after another.
pub fn places() -> usize {
    let s = Sampling::default();
    s.seeds.len() * s.runs
}

/// The place in a list of `n` cases (one at least) of the one that run `run` (0 the first)
/// of a generator of seed `seed` gives: seed 1 starts at the first, each seed after where the
/// runs of a check of the one before it end. A place past the list gives what the place less
/// its highest power of two gives, so that a list one case longer gives the new case or what it
/// gave before.
pub fn which(seed: u32, run: u32, n: usize) -> usize {
    assert!(n > 0, "no case to give");
    let mut place = u64::from(seed.wrapping_sub(1)) * Sampling::RUNS as u64 + u64::from(run);
    while place >= n as u64 {
        place -= 1 << place.ilog2();
    }
    place as usize
}

/// Why a list of cases stated for the reasons `whys` is refused, if it is: it is empty, a case
/// says no reason or another's, or there are more than a check meets ([`places`]).
pub fn misfit<'a>(whys: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let whys: Vec<&str> = whys.into_iter().collect();
    if whys.is_empty() {
        return Some("no case is in the list".into());
    }
    if let Some((i, why)) = whys.iter().enumerate().find(|(i, w)| w.is_empty() || whys[..*i].contains(w)) {
        return Some(if why.is_empty() { format!("case {} says no reason", i + 1) } else { format!("two cases say one reason: {why}") });
    }
    let missed = whys.get(places()..).filter(|m| !m.is_empty())?;
    Some(format!("{} cases, of which a check meets {}, never: {}; an edge type's list keeps what the type's contract needs, and a case one node needs is stated on that node (`Cases::own`)", whys.len(), places(), missed.join("; ")))
}

/// The knob `seed` of a generator of picked cases, which states its default.
pub fn seed(default: f64) -> KnobDecl {
    KnobDecl { name: "seed", default: Some(default), doc: "where in the list of cases it starts", step: 1.0, ..Default::default() }
}

struct NodeInstance<V> {
    cases: Cases<V>,
    seed: u32,
    run: u32,
}

impl<V: Clone + Send + Sync + 'static> DynInstance for NodeInstance<V> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (_, value) = &self.cases[which(self.seed, self.run, self.cases.len())];
        io.put::<V>(0, value.clone());
        self.run += 1;
    }
}

/// The one function of a generator of picked cases, called once a run, writing its output as
/// `how` says; the generator adds the API its values are made in.
pub fn give(how: Out) -> FnDecl {
    FnDecl { reads: vec![Read::State], writes: vec![Write::State, Write::Output { port: 0, how }], ..FnDecl::new("give", Domain::Once) }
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
        ..Node::new(crate::instance_maker(move |k: &Knobs| Box::new(NodeInstance { cases: cases(k), seed: k.get("seed") as u32, run: 0 })))
    }
}

/// Cases a node states of its own for one of its inputs ([`crate::Cases::own`]): fed in its
/// check alone, in a run of its own after those of the input's type, the other inputs fed as in
/// the first run. Another node's check is not touched by them.
#[derive(Clone)]
pub struct OwnCases {
    /// The input they are for, by name.
    pub input: &'static str,
    /// Why each is there, in their order.
    pub whys: Vec<&'static str>,
    /// What gives them, a generator reading nothing: by its knob `seed`, run after run, the
    /// case [`which`] says. Its node type is that of the input's type's generators, given it as
    /// the check adds it.
    pub giver: Node,
}

impl std::fmt::Debug for OwnCases {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "own cases of `{}`: {}", self.input, self.whys.join("; "))
    }
}

impl OwnCases {
    /// The stored values `cases` for input `input`, given on `output` (a port of the input's
    /// type, saying which of its parts they hold and which regions they lie in) by `function`
    /// ([`give`], with the native API they are made in).
    pub fn of<V: Clone + Send + Sync + 'static>(input: &'static str, output: Port, function: FnDecl, cases: Cases<V>) -> OwnCases {
        let whys = cases.iter().map(|(why, _)| *why).collect();
        OwnCases { input, whys, giver: node(output, function, 1.0, vec![], move |_| cases.clone()) }
    }

    /// The name of their generator in the check of node `node`.
    pub(crate) fn name(&self, node: &str) -> &'static str {
        crate::wire::kept(&format!("{node}'s own cases of `{}`", self.input))
    }

    /// Their generator as the check of a node of `lib` reading `input` adds it: of the node
    /// type of the first generator the input's type lists that gives what is read.
    fn generator(&self, lib: &Library, input: &Port) -> Option<Node> {
        let made = lib.made();
        let parts = input.generators.iter().filter_map(|g| made.part(g)).filter(|p| p.meaning == Some(Meaning::Generator));
        parts.into_iter().find_map(|p| {
            let gives = p.node.outputs.iter().find(|o| o.typed() == input.typed() && covers(o, input))?;
            let mut giver = self.giver.clone();
            giver.is = p.node.is;
            giver.meta = p.node.meta;
            giver.outputs[0].name = gives.name;
            Some(giver)
        })
    }

    /// Why they may not stand on node `c` of `lib`, if so.
    fn refused(&self, lib: &Library, c: &Node) -> Option<String> {
        let Some(i) = c.inputs.iter().position(|p| p.name == self.input) else {
            return Some("it has no such input".into());
        };
        let input = &c.inputs[i];
        if let Some((_, now)) = crate::scoring::before(lib, c).iter().find(|(then, _)| *then == i) {
            return Some(format!("its node type states it to be the value of `{0}` of the run before, by which it is fed: state them for `{0}`", c.inputs[*now].name));
        }
        if c.cases.own.iter().filter(|o| o.input == self.input).count() > 1 {
            return Some("stated twice".into());
        }
        if let Some(why) = misfit(self.whys.iter().copied()) {
            return Some(why);
        }
        let [output] = &self.giver.outputs[..] else {
            return Some("their generator does not give one output".into());
        };
        if !self.giver.inputs.is_empty() {
            return Some("their generator reads an input: they are values of their own".into());
        }
        if output.typed() != input.typed() || !covers(output, input) {
            return Some(format!("their generator does not give what the input reads of its type `{}`", input.category_name()));
        }
        if let Some(g) = crate::scoring::same_data(lib, c).iter().find(|g| g.contains(&i)) {
            let named: Vec<String> = g.iter().map(|&i| format!("`{}`", c.inputs[i].name)).collect();
            return Some(format!("its inputs {} are stated to be of the same data: a value of one alone would not agree", named.join(", ")));
        }
        let mut within = mode_sets(c).into_iter().flat_map(|modes| regions(c, &modes, i));
        within.find(|r| staying(output, &[*r]).is_none()).map(|r| format!("the input accepts values inside {} alone, where their generator's output does not state it stays", r.name))
    }
}

/// Why the cases node `name` (`c`) states of its own are refused, if they are.
pub(crate) fn own_misfit(lib: &Library, name: &str, c: &Node) -> Option<String> {
    c.cases.own.iter().find_map(|o| o.refused(lib, c).map(|why| format!("node `{name}` states cases of its own for `{}`: {why}", o.input)))
}

/// `lib` with the generators of the cases node `name` (`c`) states of its own, for its
/// check alone; none where it states none.
pub(crate) fn with_own(lib: &Library, name: &str, c: &Node) -> Option<Library> {
    if c.cases.own.is_empty() {
        return None;
    }
    let mut own = lib.clone();
    for o in &c.cases.own {
        let input = c.inputs.iter().find(|p| p.name == o.input);
        if let Some(giver) = input.and_then(|i| o.generator(lib, i)) {
            own.nodes_mut().push((o.name(name), crate::node_maker(move || giver.clone())));
        }
    }
    Some(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A case appended changes the places that come to give it, and no other.
    #[test]
    fn a_case_appended_changes_the_places_giving_it_alone() {
        for n in 1..=places() {
            for (seed, run) in (1..=40).chain([0x1_0002, u32::MAX, 0]).flat_map(|s| (0..40).map(move |f| (s, f))) {
                let (was, now) = (which(seed, run, n), which(seed, run, n + 1));
                assert!(was < n && (now == n || now == was), "{n} cases, seed {seed}, run {run}: {was}, then {now}");
            }
        }
    }

    /// Every list up to the places there are is met whole, in its order.
    #[test]
    fn the_seeds_follow_one_another_through_the_list() {
        let s = Sampling::default();
        for n in 1..=places() {
            let met: Vec<usize> = s.seeds.iter().flat_map(|&seed| (0..s.runs as u32).map(move |f| which(seed, f, n))).collect();
            assert!(met[..n].iter().copied().eq(0..n), "{n} cases: {met:?}");
        }
        assert_eq!([0, 1, 2, 3].map(|f| which(3, f, 10)), [8, 9, 2, 3]);
        assert_eq!([0, 1, 2, 3].map(|f| which(3, f, 7)), [0, 1, 2, 3]);
        assert_eq!([0, 1, 2, 3].map(|f| which(2, f, 7)), [4, 5, 6, 3]);
    }

    #[test]
    fn a_list_a_check_does_not_meet_whole_is_refused() {
        let whys: Vec<String> = (0..=places()).map(|k| format!("reason {k}")).collect();
        let of = |n: usize| misfit(whys[..n].iter().map(String::as_str));
        assert_eq!(of(places()), None);
        let why = of(places() + 1).expect("one too many");
        assert!(why.contains(&format!("never: reason {}", places())) && why.contains("stated on that node"), "{why}");
        assert!(of(0).is_some());
        assert!(misfit(["a", "b", "a"]).is_some_and(|w| w.contains("one reason: a")));
        assert!(misfit(["a", ""]).is_some_and(|w| w.contains("no reason")));
    }
}
