//! Pipelines sampled from a library, for testing that every valid pipeline runs: nodes wired
//! by the types of their ports alone, nothing known of any part beyond what it declares. From a
//! seed the same pipeline comes every time.
//!
//! A pipeline grows from one node with a stored output, upstream and downstream in turns:
//! each input a node instance needs (an optional one sometimes, one of each group of alternatives)
//! is bound to an output of its type, an existing node instance's or a new node instance's, and a
//! new node instance with an input taking an existing node instance's output is added reading it,
//! until a size is reached (inputs left then are bound to existing node instances, or to new ones
//! up to twice the size where needed, or stay unbound). Each node instance is placed in the default
//! unit or at an API its code offers on a device that API reaches here ([`crate::scoring`]'s
//! placements), with a mode of each knob declaring modes; a new node instance feeding an input that
//! accepts only a region is mostly set to stay inside it where it states how. An edge closing a
//! cycle is mostly marked `late`, one not closing one sometimes `late`, or `async` where its input
//! takes that; an input carrying emitted items and stating what it starts as is sometimes bound by
//! an `iterated` edge closing a cycle through its node instance within the run, what bound it given
//! to the input it starts as (an iterated edge closing none is refused as a type mismatch). A
//! generator with nothing to read, giving a stored value, is an input node instead, fed values of its
//! kind by the caller ([`Feeds`]); one giving a value no input node carries and no other node gives (a
//! node holding a number others ask) is a node instance as any other; any other is not drawn. The
//! pipeline shows some of its stored outputs, unread ones first.
//!
//! Wired so, hardly two nodes run over one grid (each has an input node of its own stating it) or
//! at one place, so hardly an edge is one the fusion rule fuses. The pipeline of an even seed is
//! therefore *joined*: its nodes mostly share input nodes and the place of the node they are
//! wired to, its edges are seldom late, and a node reading a value at its own index is mostly
//! chosen where one can be, and wired to a writer over a grid. The pipeline of an odd seed is not.
//!
//! Of the nodes that could be taken, the one whose name hashes highest with a number drawn
//! for the choice is, and what else is drawn is drawn whatever there is to take: a node
//! more in the library changes the pipelines it is drawn into and no other ([`draws`]). An input
//! node is one of them, however many generators its type lists.

use std::any::TypeId;

use crate::asking::Modes;
use crate::{
    Access, Node, Domain, Failure, InputElement, InputValue, Library, Meaning, Mode, Need, Out, CompiledPipeline, Read, UnitSpec, Write,
    scoring::{Place, nodes, edge, instance, placements, regions, staying},
    pipeline::{EdgeSpec, End, BuiltPipeline, INPUT_PORT, InputSpec, Timing},
};

/// At most this many nodes per pipeline unless [`sample_of`] is given another number.
pub const INSTANCES: usize = 6;

/// A small deterministic generator (splitmix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n` (0 when `n` is 0).
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
    /// True once in `n`.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        (!of.is_empty()).then(|| &of[self.below(of.len())])
    }
    /// The one of `of` whose name and number, as `named` gives them, hash highest with a number
    /// drawn (one is, whatever `of` holds): one more in `of` is taken itself or changes nothing.
    fn choose<'a, T: Copy>(&mut self, of: &[T], named: impl Fn(T) -> (&'a str, usize)) -> Option<T> {
        let key = self.next();
        let hash = |t: &T| {
            let (name, n) = named(*t);
            let h = name.bytes().fold(key, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
            Rng(h.wrapping_add(n as u64)).next()
        };
        of.iter().copied().max_by_key(hash)
    }
}

/// A node instance being sampled: its node (index into the parts), the modes it is made with and
/// where it is placed (unit and API; none: the default unit).
struct Made {
    part: usize,
    modes: Vec<(&'static str, Mode)>,
    place: Option<(Option<String>, &'static str)>,
}

/// An input to bind (node, input) and the output (node, port) it must be bound to, if any.
type Pending = (usize, usize, Option<(usize, usize)>);

/// Whether output `port` of `c` carries emitted work that ends when fed back ([`Port::work`](field@crate::Port::work)):
/// the only output an iterated edge is bound from. Items merely emitted (a filter whose output
/// type equals its input's) are wired between a writer and a reader, never fed back.
fn work(c: &Node, port: usize) -> bool {
    c.outputs[port].work
}

/// Whether `c` has code for an API that compiles code together.
fn together(lib: &Library, c: &Node) -> bool {
    lib.apis().iter().any(|(name, a)| a.facts.fuses && c.code.iter().any(|(api, _)| api == name))
}

/// Whether a function of `c` over a grid, with code for an API that compiles code together,
/// reads input `input` at its own index.
fn at_own(lib: &Library, c: &Node, input: usize) -> bool {
    let read = Read::Input { input, how: Access::AtOwn };
    together(lib, c) && c.functions.iter().any(|f| matches!(f.domain, Domain::Grid(_)) && f.reads.contains(&read))
}

/// Whether a function of `c` over a grid, with code for an API that compiles code together,
/// writes output `port`, one value per index.
fn over_grid(lib: &Library, c: &Node, port: usize) -> bool {
    let write = Write::Output { port, how: Out::One };
    together(lib, c) && c.functions.iter().any(|f| matches!(f.domain, Domain::Grid(_)) && f.writes.contains(&write))
}

/// Whether node instance `from` leads to node instance `to` through the pipeline's edges (or is
/// it).
fn leads(g: &BuiltPipeline, from: &str, to: &str) -> bool {
    reaches(g, from, to, |_| true)
}

/// Whether node instance `from` leads to node instance `to` within one run: through plain edges
/// only, not late, asynchronous or iterated ones.
fn leads_in_run(g: &BuiltPipeline, from: &str, to: &str) -> bool {
    reaches(g, from, to, |e| e.timing.in_run())
}

fn reaches(g: &BuiltPipeline, from: &str, to: &str, take: impl Fn(&EdgeSpec) -> bool) -> bool {
    let mut seen = vec![from.to_string()];
    let mut next = vec![from.to_string()];
    while let Some(n) = next.pop() {
        if n == to {
            return true;
        }
        for e in g.edges.iter().filter(|e| e.from.instance == n && take(e)) {
            if !seen.contains(&e.to.instance) {
                seen.push(e.to.instance.clone());
                next.push(e.to.instance.clone());
            }
        }
    }
    false
}

/// An edge from input node `input` to `port` of `instance`: timed as `modes` lets it ([`timed`]).
fn from_input(rng: &mut Rng, input: &str, instance: &str, port: &str, modes: Modes, late: usize) -> EdgeSpec {
    EdgeSpec { timing: timed(rng, modes, late), ..edge((input, INPUT_PORT), (instance, port)) }
}

/// The timing of an edge of a type of the modes `modes`: sometimes asynchronous where it takes
/// that, else late once in `late` where it takes that.
fn timed(rng: &mut Rng, modes: Modes, late: usize) -> Timing {
    if modes.takes(true) && rng.one_in(3) {
        Timing::asynchronous()
    } else if rng.one_in(late) && modes.takes(false) {
        Timing::Late
    } else {
        Timing::default()
    }
}

/// Whether a value of `port`'s type is carried into a pipeline by an input node: one of a stored
/// type, or of a type of members (each member held fed as an input of its own).
fn carried(port: &crate::Port) -> bool {
    port.stored.is_some() || port.has_members()
}

/// The pipeline of `seed` over the nodes of `lib`, of at most [`INSTANCES`] node instances.
pub fn sample(lib: &Library, seed: u64) -> BuiltPipeline {
    sample_of(lib, seed, INSTANCES)
}

/// The pipeline of `seed` over the nodes of `lib`, of at most `instances` node instances (at least
/// 2).
///
/// A pipeline some edge of which carries parts to a reader that its provider's port does not state
/// it gives (the part rule refuses it as unfit) is drawn again, from the seed and the number of
/// the attempt, up to [`REDRAWS`] times: the pipeline stays a function of the seed alone.
pub fn sample_of(lib: &Library, seed: u64, instances: usize) -> BuiltPipeline {
    let mut g = BuiltPipeline::default();
    for drawn in draws(lib, seed, instances) {
        g = drawn;
        if !parts_not_given(&g, lib) {
            break;
        }
    }
    g
}

/// The attempts at the pipeline of `seed`, in order, of which [`sample_of`] is the first not
/// refused: each the same over a library with a node more unless it holds that node.
pub fn draws(lib: &Library, seed: u64, instances: usize) -> impl Iterator<Item = BuiltPipeline> + '_ {
    (0..=REDRAWS).map(move |attempt| draw(lib, seed, instances, attempt, None))
}

/// The pipeline of `seed` grown from node `name` of `lib`, its first node instance, whatever else
/// the library holds: as [`sample`] draws one otherwise, one giving no stored output drawn again
/// too. `None` where no node instance is drawn of it (it is no node, or a generator) or every
/// attempt was refused.
pub fn sample_from(lib: &Library, name: &str, seed: u64) -> Option<BuiltPipeline> {
    let made = lib.made();
    let first = made.parts.iter().position(|p| p.name == name && p.meaning != Some(Meaning::Generator))?;
    (0..=REDRAWS).map(|attempt| draw(lib, seed, INSTANCES, attempt, Some(first))).find(|g| !g.outputs.is_empty() && !parts_not_given(g, lib))
}

/// How many times a pipeline refused for parts not given is drawn again.
const REDRAWS: u64 = 32;

/// Whether the part rule refuses `g` for a provider that does not give the parts its readers
/// read or carry (the refusal is the rule's own, stated on the ports).
fn parts_not_given(g: &BuiltPipeline, lib: &Library) -> bool {
    let Err(errors) = crate::members::as_compiled(g, lib) else { return false };
    errors.iter().any(|e| e.why == crate::Why::PartsNotGiven)
}

/// One attempt at the pipeline of `seed`, grown from the node of index `from` where given.
fn draw(lib: &Library, seed: u64, instances: usize, attempt: u64, from: Option<usize>) -> BuiltPipeline {
    let instances = instances.max(2);
    // Each list with two members, the second bound as an input nobody needs is.
    let parts: Vec<(&'static str, Node)> = nodes(lib).into_iter().map(|(n, c)| (n, crate::lists::fed(&c).into_owned())).collect();
    let meanings: Vec<Option<Meaning>> = lib.made().parts.iter().map(|p| p.meaning).collect();
    let generator = |p: usize| meanings[p] == Some(Meaning::Generator);
    // What an input node standing for a generator that `input` lists carries, if one can
    // (module doc).
    let fed = |input: &crate::Port| {
        let listed = input.generators.iter().filter_map(|g| parts.iter().position(|(n, _)| n == g));
        let free = listed.filter(|&p| generator(p) && parts[p].1.inputs.is_empty());
        free.flat_map(|p| &parts[p].1.outputs).find(|o| o.ty == input.ty && carried(o))
    };
    // The nodes giving type `ty`: a generator only where none else does and no input node can
    // (module doc).
    let giving = |ty: TypeId| -> Vec<usize> {
        let all: Vec<usize> = (0..parts.len()).filter(|&p| parts[p].1.outputs.iter().any(|o| o.ty == ty)).collect();
        let alone = all.iter().all(|&p| generator(p) && !parts[p].1.outputs.iter().any(|o| o.ty == ty && carried(o)));
        all.into_iter().filter(|&p| !generator(p) || alone && parts[p].1.inputs.is_empty()).collect()
    };
    let name = |p: usize| parts[p].0;
    let mut rng = Rng(seed ^ attempt.wrapping_mul(0xd1b5_4a32_d192_ed03));
    // Module doc.
    let joined = seed.is_multiple_of(2);
    // One in how many edges that could be in this run is late.
    let late = if joined { 32 } else { 8 };
    let size = 2 + rng.below(instances - 1);
    let mut g = BuiltPipeline::default();
    let mut made: Vec<Made> = vec![];
    // Inputs to bind, in the order met: (node, input, the output it must be bound to if any).
    let mut pending: Vec<Pending> = vec![];
    // The type each input node carries, in their order.
    let mut input_types: Vec<TypeId> = vec![];

    // A node instance of node `part`; in a joined pipeline mostly placed as node instance `beside`.
    let place_instance = |g: &mut BuiltPipeline, made: &mut Vec<Made>, pending: &mut Vec<Pending>, rng: &mut Rng, part: usize, beside: Option<usize>| -> usize {
        let (name, c) = &parts[part];
        let k = made.len();
        let id = format!("n{k}");
        let modes: Vec<(&'static str, Mode)> = c.knobs.iter().filter(|d| !crate::strategy::is_of(c, d.name)).filter_map(|d| rng.pick(d.modes).map(|m| (d.name, *m))).collect();
        let places = placements(lib, c);
        let at = rng.below(places.len() + 1).checked_sub(1).map(|i| &places[i]);
        let same = |p: &&Place, like: &(Option<String>, &'static str)| (p.unit.as_ref().map(|(k, _)| k), p.api) == (like.0.as_ref(), like.1);
        let at = match beside.map(|b| &made[b].place) {
            Some(like) if joined && !rng.one_in(8) => match like {
                Some(like) => places.iter().find(|p| same(p, like)).or(at),
                None => None,
            },
            _ => at,
        };
        if let Some((k, d)) = at.and_then(|p| p.unit.as_ref())
            && !g.topology.units.iter().any(|u| u.name == *k)
        {
            g.topology.units.push(UnitSpec::on(k, &[d]));
        }
        let unit = at.and_then(|p| p.unit.as_ref().map(|(k, _)| k.as_str()));
        let mut n = instance(&id, name, c, unit, at.map(|p| p.api), rng.below(1 << 16) as u32);
        n.knobs.extend(modes.iter().map(|(k, m)| (k.to_string(), m.value)));
        g.instances.push(n);
        // The inputs it gets: every needed one, an optional one sometimes, one of each group.
        let mut chosen: Vec<(&str, usize)> = vec![];
        for input in &c.inputs {
            if let Need::OneOf(group) = input.need
                && !chosen.iter().any(|(g, _)| *g == group)
            {
                let of: Vec<usize> = c.inputs.iter().enumerate().filter(|(_, p)| p.need == input.need && !p.list).map(|(j, _)| j).collect();
                chosen.push((group, of[rng.below(of.len())]));
            }
        }
        for (i, input) in c.inputs.iter().enumerate().filter(|(_, p)| !p.list) {
            let bind = match input.need {
                // The system's to give.
                _ if input.kept_as.is_some() || input.reads_own.is_some() => false,
                _ if crate::lists::member(input.name).is_some_and(|m| m.1 > 0) => rng.one_in(2),
                Need::Always => true,
                Need::Optional => rng.one_in(2),
                // The group's chosen one, another of it sometimes.
                Need::OneOf(group) => chosen.contains(&(group, i)) || rng.one_in(4),
            };
            if bind {
                pending.push((k, i, None));
            }
        }
        made.push(Made { part, modes, place: at.map(|p| (p.unit.as_ref().map(|(k, _)| k.clone()), p.api)) });
        k
    };

    // The first node: the one given, else one with a stored output.
    let starts: Vec<usize> = (0..parts.len()).filter(|&p| !generator(p) && parts[p].1.outputs.iter().any(|o| o.stored_form().is_some())).collect();
    let reading: Vec<usize> = starts.iter().copied().filter(|&p| (0..parts[p].1.inputs.len()).any(|i| at_own(lib, &parts[p].1, i))).collect();
    let starts = if joined && !rng.one_in(4) && !reading.is_empty() { reading } else { starts };
    let Some(first) = from.or_else(|| rng.choose(&starts, |p| (name(p), 0))) else { return g };
    place_instance(&mut g, &mut made, &mut pending, &mut rng, first, None);

    // Grown upstream (inputs bound) and downstream (a node reading an output added) in turns.
    for _ in 0..4 * instances {
        while !pending.is_empty() {
            let (k, i, given) = pending.remove(0);
            let (ty, modes) = {
                let input = &parts[made[k].part].1.inputs[i];
                (input.ty, input.modes.unwrap_or(Modes::SYNCHRONOUS))
            };
            let existing: Vec<(usize, usize)> = made
                .iter()
                .enumerate()
                .flat_map(|(n, m)| parts[m.part].1.outputs.iter().enumerate().filter(|(_, o)| o.ty == ty).map(move |(o, _)| (n, o)))
                .collect();
            // A new node instance's node, or none: an input node.
            let fed = fed(&parts[made[k].part].1.inputs[i]);
            let new: Vec<Option<usize>> = giving(ty).into_iter().map(Some).chain(fed.map(|_| None)).collect();
            let grid = |p: usize| parts[p].1.outputs.iter().enumerate().any(|(o, out)| out.ty == ty && over_grid(lib, &parts[p].1, o));
            let grids: Vec<Option<usize>> = new.iter().copied().filter(|p| p.is_some_and(grid)).collect();
            let new = if joined && at_own(lib, &parts[made[k].part].1, i) && !rng.one_in(4) && !grids.is_empty() { grids } else { new };
            // A needed input gets a new node past the size, up to twice it.
            let needed = parts[made[k].part].1.inputs[i].need == Need::Always;
            let room = made.len() < size || (needed && existing.is_empty() && made.len() < 2 * size);
            let inside = regions(&parts[made[k].part].1, &made[k].modes, i);
            // In a joined pipeline mostly an input node of the type there is already; in any, that
            // of a type of which a pipeline has one.
            if given.is_none()
                && let Some(n) = input_types.iter().position(|t| *t == ty)
                && (parts[made[k].part].1.inputs[i].one_input || joined && inside.is_empty() && !rng.one_in(8))
            {
                g.edges.push(from_input(&mut rng, &g.inputs[n].name, &format!("n{k}"), parts[made[k].part].1.inputs[i].name, modes, late));
                continue;
            }
            let from = if let Some(from) = given {
                from
            } else if !existing.is_empty() && (rng.one_in(3) || new.is_empty() || !room) {
                *rng.pick(&existing).unwrap()
            } else if room && !new.is_empty() {
                // An input node the caller feeds such values ([`Feeds`]).
                let Some(part) = rng.choose(&new, |p| (p.map_or("", name), 0)).unwrap() else {
                    let out = fed.unwrap();
                    let name = format!("i{}", g.inputs.len());
                    g.inputs.push(InputSpec { name: name.clone(), ty: out.category_name(), fields: vec![], knobs: vec![], places: Default::default() });
                    input_types.push(ty);
                    g.edges.push(from_input(&mut rng, &name, &format!("n{k}"), parts[made[k].part].1.inputs[i].name, modes, late));
                    continue;
                };
                let c = &parts[part].1;
                let o = c.outputs.iter().position(|o| o.ty == ty).unwrap();
                let n = place_instance(&mut g, &mut made, &mut pending, &mut rng, part, Some(k));
                // Mostly stay inside the regions the input accepts, where the provider says how.
                if !inside.is_empty()
                    && !rng.one_in(4)
                    && let Some(stay) = staying(&c.outputs[o], &inside)
                {
                    g.instances[n].knobs.extend(stay);
                }
                (n, o)
            } else {
                continue;
            };
            let (src, dst) = (format!("n{}", from.0), format!("n{k}"));
            let mut e = edge((&src, parts[made[from.0].part].1.outputs[from.1].name), (&dst, parts[made[k].part].1.inputs[i].name));
            if leads(&g, &dst, &src) {
                // A cycle: mostly broken by a late edge, or one of a type that is asynchronous only.
                if !rng.one_in(8) {
                    e.timing = if modes.takes(false) { Timing::Late } else { Timing::asynchronous() };
                }
            } else {
                e.timing = timed(&mut rng, modes, late);
            }
            g.edges.push(e);
        }
        // Grown from a given node, on until something stored can be shown.
        let shown = from.is_none() || made.iter().any(|m| parts[m.part].1.outputs.iter().any(|o| o.stored_form().is_some()));
        if made.len() >= if shown { size } else { 2 * instances } || (shown && rng.one_in(4)) {
            break;
        }
        // Downstream: a new node with an input taking an existing output, bound to it.
        let outs: Vec<(usize, usize)> = made.iter().enumerate().flat_map(|(n, m)| (0..parts[m.part].1.outputs.len()).map(move |o| (n, o))).collect();
        let &(n, o) = rng.pick(&outs).unwrap();
        let ty = parts[made[n].part].1.outputs[o].ty;
        let readers: Vec<(usize, usize)> = (0..parts.len()).filter(|&p| !generator(p)).flat_map(|p| parts[p].1.inputs.iter().enumerate().filter(|(_, i)| i.ty == ty && !i.list).map(move |(i, _)| (p, i))).collect();
        let own: Vec<(usize, usize)> = readers.iter().copied().filter(|&(p, i)| at_own(lib, &parts[p].1, i)).collect();
        let readers = if joined && over_grid(lib, &parts[made[n].part].1, o) && !rng.one_in(4) && !own.is_empty() { own } else { readers };
        let Some((part, i)) = rng.choose(&readers, |(p, i)| (name(p), i)) else { continue };
        let k = place_instance(&mut g, &mut made, &mut pending, &mut rng, part, Some(n));
        pending.retain(|&(m, j, _)| (m, j) != (k, i));
        pending.insert(0, (k, i, Some((n, o))));
    }

    // Inputs stating what they start as, sometimes bound by an iterated edge closing a cycle, what
    // bound them given to the input they start as, if nothing is.
    for k in 0..made.len() {
        let c = &parts[made[k].part].1;
        for (input, start) in c.inputs.iter().filter_map(|i| Some((i, i.starts_as?))) {
            let dst = format!("n{k}");
            let at = |port: &str| g.edges.iter().position(|e| e.to.instance == dst && e.to.port == port);
            let (bound, begun) = (at(input.name), at(start));
            if !bound.is_some_and(|e| g.edges[e].timing.in_run()) || !rng.one_in(2) {
                continue;
            }
            let back: Vec<(usize, usize)> = made
                .iter()
                .enumerate()
                .flat_map(|(n, m)| parts[m.part].1.outputs.iter().enumerate().filter(|(_, o)| o.ty == input.ty).map(move |(o, _)| (n, o)))
                .filter(|&(n, o)| work(&parts[made[n].part].1, o) && leads_in_run(&g, &dst, &format!("n{n}")))
                .collect();
            if let Some(&(n, o)) = rng.pick(&back) {
                let mut e = edge((&format!("n{n}"), parts[made[n].part].1.outputs[o].name), (&dst, input.name));
                e.timing = Timing::Iterated;
                match (bound, begun) {
                    (Some(b), None) => g.edges[b].to.port = start.into(),
                    (Some(b), Some(_)) => _ = g.edges.remove(b),
                    (None, _) => {}
                }
                g.edges.push(e);
            }
        }
    }

    // Outputs: some stored outputs, those nothing reads first.
    let mut stored: Vec<(bool, End)> = vec![];
    for (k, m) in made.iter().enumerate() {
        for o in parts[m.part].1.outputs.iter().filter(|o| o.stored_form().is_some()) {
            let end = End { instance: format!("n{k}"), port: o.name.into() };
            let read = g.edges.iter().any(|e| e.from == end);
            stored.push((read, end));
        }
    }
    stored.sort_by_key(|(read, _)| *read);
    let unread = stored.iter().filter(|(read, _)| !read).count().max(1);
    let count = (1 + rng.below(2)).min(stored.len());
    let mut taken: Vec<End> = vec![];
    while taken.len() < count {
        let pool = if taken.len() < unread { &stored[..unread.min(stored.len())] } else { &stored[..] };
        let (_, end) = rng.pick(pool).unwrap();
        if !taken.contains(end) {
            taken.push(end.clone());
        } else if pool.iter().all(|(_, e)| taken.contains(e)) {
            break;
        }
    }
    for end in taken {
        g.outputs.push((format!("{}_{}", end.instance, end.port), end));
    }
    g
}

/// Sizes (width, height) for a pipeline sampled from `seed` to run at, `steps` of them one after
/// the other, each side at most `most`: per step one of each of `inputs` inputs stating a size,
/// mostly the same (the run's), sometimes one of its own. A step's is any other, the one
/// before turned (as many elements in another shape), the one before with one side changed, or
/// a side of none to two.
pub fn sizes(seed: u64, steps: usize, inputs: usize, most: u32) -> Vec<Vec<[u32; 2]>> {
    // Numbers of its own: the pipeline of the seed takes none of them.
    let mut rng = Rng(!seed);
    let side = |rng: &mut Rng| 1 + rng.below(most as usize) as u32;
    let mut size = [side(&mut rng), side(&mut rng)];
    (0..steps)
        .map(|step| {
            size = match rng.below(8) {
                0 if step > 0 => [size[1], size[0]],
                1 if step > 0 => [size[0], side(&mut rng)],
                2 => {
                    let mut few = [side(&mut rng), rng.below(3) as u32];
                    few.rotate_left(rng.below(2));
                    few
                }
                _ => [side(&mut rng), side(&mut rng)],
            };
            (0..inputs).map(|_| if rng.one_in(4) { [side(&mut rng), side(&mut rng)] } else { size }).collect()
        })
        .collect()
}

/// Values for the input nodes of a pipeline, run by run, as the generators of the library make
/// them: each input fed by the first generator its type lists
/// ([`Port::generators`](field@crate::Port::generators)) giving it with nothing to read, seeded,
/// run as a pipeline of its own whose value holds exactly the parts the input holds
/// ([`CompiledPipeline::input_element`]).
pub struct Feeds {
    runs: Vec<(String, InputElement, CompiledPipeline)>,
}

impl Feeds {
    /// For the input nodes of `compiled`, of the parts of `lib`, the generators' knob `seed` set
    /// from `seed`.
    pub fn new(lib: &Library, compiled: &CompiledPipeline, seed: u64) -> Result<Feeds, String> {
        let made = lib.made();
        let mut runs = vec![];
        for (input, ty) in compiled.inputs() {
            let element = compiled.input_element(&input)?.clone();
            let port = crate::input::stored_type(lib, &ty)?;
            // A generator giving one member of a type of members gives that member's type.
            let gives = |c: &Node| c.outputs.iter().find(|o| o.typed() == port.ty).cloned();
            let free = port.generators.iter().filter_map(|g| made.part(g)).filter(|p| p.meaning == Some(Meaning::Generator) && p.node.inputs.is_empty());
            let (part, out) = free.filter_map(|p| Some((p, gives(&p.node)?))).next().ok_or(format!("`{ty}` lists no generator giving it"))?;
            let mut fed = BuiltPipeline::default();
            fed.instances.push(instance("g", part.name, &part.node, None, None, seed as u32));
            fed.outputs.push(("value".into(), End { instance: "g".into(), port: out.name.into() }));
            // Of a member it gives, that member is asked holding the input's parts.
            let asked = match out.standing().and(out.gives.first()) {
                Some(path) => std::iter::once(path.to_string()).chain(element.parts.iter().map(|p| format!("{path}.{p}"))).collect(),
                None => element.parts.clone(),
            };
            fed.asked.push(("value".into(), asked));
            let run = CompiledPipeline::compile_with(&fed, lib, crate::Options::default()).map_err(|e| format!("{input}: {e:?}"))?;
            runs.push((input, element, run));
        }
        Ok(Feeds { runs })
    }

    /// Each input's next value, in its stored form.
    pub fn values(&mut self) -> Result<Vec<InputValue>, Failure> {
        let mut all = vec![];
        for (name, element, p) in &mut self.runs {
            let out = p.next_stored()?;
            all.push((name.clone(), element.clone(), out.into_iter().next().map(|(_, w, _)| w.to_vec()).unwrap_or_default()));
        }
        Ok(all)
    }

    /// Sets each input of `compiled` to its next value (from the next run).
    pub fn feed(&mut self, compiled: &mut CompiledPipeline) -> Result<(), String> {
        for (name, element, words) in self.values().map_err(|f| f.to_string())? {
            compiled.set_input(&name, &element, words)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_generator_is_deterministic() {
        let (mut a, mut b) = (super::Rng(7), super::Rng(7));
        assert!((0..100).all(|_| a.next() == b.next()));
    }

    #[test]
    fn sizes_are_a_seeds_own_and_bounded_and_change() {
        let all: Vec<_> = (0..200).map(|seed| super::sizes(seed, 3, 2, 32)).collect();
        assert_eq!(all[7], super::sizes(7, 3, 2, 32));
        assert!(all.iter().flatten().flatten().flatten().all(|&side| side <= 32));
        assert!(all.iter().flatten().any(|step| step[0] != step[1]), "inputs of sizes of their own");
        assert!(all.iter().any(|g| g[0] != g[1]), "sizes that change");
        assert!(all.iter().flatten().flatten().any(|s| s.contains(&0)), "no elements");
    }
}
