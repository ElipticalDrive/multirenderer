//! Splitting: how a value of a type divides into pieces and joins back, stated once by the type
//! ([`Split`]), and the two generic parts converting between a value and its pieces.
//!
//! **What a type states.** How its value divides into as many pieces as a work group has
//! members ([`Split::shares`], [`Split::piece`]): any division of its cells ([`Cells`]), each in one
//! share; how pieces join back ([`Split::join`]), whatever division they are of; and how far a
//! piece reads into its neighbours ([`Across`]), which says also which piece answers a query
//! crossing pieces and what happens where the answer lies in another. A type whose stored form
//! says it all, each element standing alone, states only the reach ([`Port::splits_as_stored`]).
//! A type stating none is not split, on a work group or over devices. A type may state several
//! algorithms, each of a name of its own ([`Split::NAME`]): a `split` a pipeline states divides by
//! the one it names ([`crate::pipeline::NodeInstance::by`]), else by the type's first; any division
//! joins, so what is joined does not depend on the one named.
//!
//! **The split type.** What a piece is is a type of its own ([`Split::Piece`]): the members'
//! node instances take it and write it, and splitting gives a bundle of its values. A type whose
//! pieces are values of its own form (some of a field's cells are a field) says so by naming its
//! own value as its piece, and pays nothing for it: no piece of it is made where the members read
//! the whole. Of another type, each member is given its own piece, made by [`Split::piece`]. A node
//! instance given a whole where it takes a piece, or a piece where it takes a whole, is refused
//! saying which it is given and which it takes.
//!
//! **The join a bundle carries.** A bundle is joined by the opposite of the function that split
//! it: the bundle a work group's node instances write of the piece type of a split upstream of it
//! (whose pieces reach the bundle through node instances on work groups, no join between; the
//! nearest) carries that split's join (its type's [`Split::join`]), and a `join` uses what the
//! bundle carries, looking nothing up by the type it reads. A bundle of a type that is its own
//! piece (whatever split went in) carries its own type's join, as the bundle of a type another
//! split went in carries that type's. So the join carried is the split's exactly where the members
//! write the split's piece type; else the written type's own, and a bundle of a piece type no
//! split upstream of it made has no join: refused. So stages split in series over the same
//! units (one work group, or several of the same members) each join by their own split; a part
//! whose type is made of what it gives, a circle of splits and joins, is refused by the edge
//! closing the circle. A pipeline may override the join on
//! the joining section ([`Joins`], [`joining`]), checked to take that piece type and give that
//! whole; nothing is stated or paid without one. A bundle of a type of no split of its own is
//! read by a join, or by a node instance on a work group of the same members, each member given the
//! piece its own member wrote: nothing joins it or divides it anew. Read on a group of other
//! members it would be, and is refused.
//!
//! **What a pipeline states.** A work group is a unit ([`crate::UnitSpec::members`]): units
//! standing in the place of one, a node instance on it run by each of them. What such a node
//! instance reads at its own index it reads in pieces, one per member: a node instance `split`
//! ([`GENERIC`]) makes them of a value, and what the node instance writes is in pieces too, until a
//! node instance `join` makes one value of them. Both are generic: made for the type bound to them
//! ([`typed`]), whatever it is, by what it states, a split for the algorithm named too. What a node
//! instance reads at its own index of several splits is divided by one algorithm: refused
//! otherwise, naming both. A grid it scatters into is the exception: each member writes it whole,
//! and the members' grids join by the scatter's own combine through the stored form, as the rounds
//! join theirs, so it leaves the group one value; a combine depending on the order values land in
//! is refused, and so is a grid whose extent is read in pieces (each member sizes the same grid).
//! A node instance over a grid reading nothing in pieces (rays starting at each cell of a view) is
//! given its pieces by its own grid's size, as each output's type divides it, the same rule; one
//! writing a type stating no split is refused, naming it.
//!
//! **What runs.** The members share the machine's memory, so a split hands its value on and no
//! piece of a grid is copied: a function over a grid covers its member's share of the cells, as
//! the split it reads the pieces of divides them, and reads the whole value
//! ([`crate::Io::cells`]). A function over items has no other index than the items': it is given
//! the pieces themselves. The members run at once, each on its own cores, and the join puts what
//! they wrote together, on its own unit.
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::model::split::{PIECES, Rejoin, WHOLE};
pub use crate::model::split::{Across, Cells, Joins, Split, Splitting, joined, joining};
pub(crate) use crate::model::split::Identity;
use crate::stream;
use crate::pipeline::{EdgeSpec, End, BuiltPipeline, InstanceSpec};
use crate::{Access, Node, Domain, DynInstance, FnDecl, Invalid, Io, Library, Out, Port, Read, Why, Write};

/// A generic part: which way it converts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Split,
    Join,
}

/// The generic parts, by the name a node instance is given as its node; a library's own node of
/// the name goes before.
pub(crate) const GENERIC: [(&str, Side); 2] = [("split", Side::Split), ("join", Side::Join)];

/// Hands its input's value on, dividing or joining by the split.
struct HandsOn(Splitting, Side);

impl DynInstance for HandsOn {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.value(0).expect("a value bound");
        // Its writer's holds every part some reader reads; what is handed on, those read here.
        let out = match (io.stored_in[0], io.stored_out[0]) {
            (Some(gives), Some(takes)) => gives.handed_as(takes, v),
            _ => None,
        };
        let out = out.unwrap_or_else(|| self.0.same(v));
        io.put_value(0, out);
    }
    fn hands_on(&self) -> bool {
        true
    }
    fn joins(&self) -> Option<&Splitting> {
        (self.1 == Side::Join).then_some(&self.0)
    }
    fn splits(&self) -> Option<&Splitting> {
        (self.1 == Side::Split).then_some(&self.0)
    }
}

impl Side {
    /// Its input and its output.
    fn ports(self) -> [&'static str; 2] {
        match self {
            Side::Split => [WHOLE, PIECES],
            Side::Join => [PIECES, WHOLE],
        }
    }

    /// It for values of the type of `of` by the split `by` of those the type states (none: it
    /// states none, and is refused), run by any native API of `lib`; a join joining by `rejoin`
    /// where a pipeline states one. The pieces' port states that split alone.
    fn node(self, of: &Port, by: Option<&Splitting>, lib: &Library, rejoin: Option<Rejoin>) -> Node {
        let [takes, gives] = self.ports();
        let bare = |name| bare(of, name);
        let (doc, function) = match self {
            Side::Split => ("Divides a value into the pieces of a work group's members.", "split"),
            Side::Join => ("Joins the pieces a work group's members wrote into one value.", "join"),
        };
        // The bundle, of the split type where it is another.
        let bundle = |name| {
            let pieces = Port { splittings: by.cloned().into_iter().collect(), ..bare(name) };
            match by.and_then(|s| s.pieces) {
                Some((ty, ty_name)) => Port { ty, ty_name, stored: None, parts: None, category: None, ..pieces },
                None => pieces,
            }
        };
        let (input, output) = match self {
            Side::Split => (bare(takes), bundle(gives)),
            Side::Join => (bundle(takes), bare(gives)),
        };
        let (held, named) = (of.clone(), by.map(Splitting::name));
        Node {
            inputs: vec![input],
            outputs: vec![Port { carries: vec![takes], ..output }.handed_on()],
            functions: vec![FnDecl {
                reads: vec![Read::Input { input: 0, how: Access::AtAny }],
                writes: vec![Write::Output { port: 0, how: Out::One }],
                apis: lib.native_apis(),
                ..FnDecl::new(function, Domain::Once)
            }],
            doc,
            ..Node::new(crate::instance_maker(move |k| {
                // The value's own type is that of the parts its readers read.
                let parts = k.held_out.iter().filter(|h| h.0 == 0).map(|h| h.1);
                let port = held.holding(held.parts.as_ref().map_or(0, |p| p.bits(parts)));
                let by = named.and_then(|name| port.splitting_named(name)).expect("a type stating its split, whatever it holds");
                Box::new(HandsOn(rejoin.clone().map_or_else(|| by.clone(), |r| by.rejoined(r)), self))
            }))
        }
        .passive()
    }
}

/// A port named `name` of the type of `of`, as a generic node instance has it: taking an
/// asynchronous edge.
pub(crate) fn bare(of: &Port, name: &'static str) -> Port {
    of.of_its_type(name)
}

/// A name for the generic part `word` of the type of `of` by the split `by`: one per type and
/// split.
fn name(word: &str, of: &Port, by: Option<&Splitting>) -> &'static str {
    let by = by.map_or(String::new(), |s| format!(" by {}", s.name));
    crate::wire::kept(&format!("{word} of {}{by}", of.ty_name))
}

/// A pipeline and the library its node instances are made from.
type Made<'g, 'l> = (Cow<'g, BuiltPipeline>, Cow<'l, Library>);

/// Whether node instance `n` is a generic part, or a generic node instance writing or reading a
/// stream, no type is known for: refused where it is given its type ([`typed`]), or for what is
/// bound to it, so by no check after.
pub(crate) fn untyped(n: &InstanceSpec, lib: &Library) -> bool {
    let generic = GENERIC.iter().map(|g| g.0).chain(stream::GENERIC).any(|g| g == n.node);
    generic && lib.node(&n.node).is_none()
}

/// The node that node instance `instance` of `pipeline` is an instance of: `lib`'s, or for a
/// generic node instance the one made for the type bound to it ([`typed`]), where that is known;
/// for one that has strategies, the one with them ([`crate::strategy`]).
pub fn node_of(pipeline: &BuiltPipeline, lib: &Library, instance: &str) -> Option<Node> {
    let with = crate::strategy::with_strategies(pipeline, lib, &[]).0;
    let (pipeline, lib) = with.as_ref().map_or((pipeline, lib), |(s, l)| (s, l));
    let spec = pipeline.instances.iter().find(|n| n.id == instance)?;
    if !untyped(spec, lib) {
        return lib.node(&spec.node);
    }
    let (pipeline, _) = crate::meta::taken(pipeline, lib);
    let (pipeline, listed, _) = crate::lists::listed(pipeline, lib);
    let ((pipeline, lib), _) = typed(&pipeline, &listed);
    lib.node(&pipeline.instances.iter().find(|n| n.id == instance)?.node)
}

/// The parts of `pipeline` that split a value or join its pieces, generic ([`GENERIC`]) or a
/// pipeline's own joining ([`joining`]), and the joins among them by what their node states.
fn sides<'a>(pipeline: &'a BuiltPipeline, lib: &Library) -> (HashMap<&'a str, Side>, HashMap<&'a str, Rejoin>) {
    let side = |n: &InstanceSpec| {
        let own = lib.nodes().iter().any(|c| c.0 == n.node);
        GENERIC.iter().find(|g| !own && g.0 == n.node).map(|g| g.1)
    };
    let rejoins: HashMap<&str, Rejoin> = pipeline.instances.iter().filter(|n| side(n).is_none()).filter_map(|n| {
        let input = lib.node(&n.node)?.inputs.into_iter().next()?;
        Some((n.id.as_str(), input.splittings.into_iter().next()?.rejoin?))
    }).collect();
    let mut sides: HashMap<&str, Side> = pipeline.instances.iter().filter_map(|n| Some((n.id.as_str(), side(n)?))).collect();
    sides.extend(rejoins.keys().map(|&n| (n, Side::Join)));
    (sides, rejoins)
}

/// `pipeline` with each generic part made for the type bound to it: a node of its own, in the
/// library returned; and what is refused, the checks after it going on. Refused: one bound to
/// nothing (it stays [`untyped`]) or to a type stating no split, one naming a split its type does
/// not state, a node instance naming one that is no `split`, and whatever is read in pieces
/// where a whole value is taken, or the other way round ([`Pieces::refused`]). The generic node
/// instances writing a value as a raw stream and reading it back ([`crate::stream`]) are made here
/// too, a
/// `read` for the type the pipeline names, refused where it names none of the library's.
pub(crate) fn typed<'g, 'l>(pipeline: &'g BuiltPipeline, lib: &'l Library) -> (Made<'g, 'l>, Vec<Invalid>) {
    let (sides, rejoins) = sides(pipeline, lib);
    let no_split_by = |n: &InstanceSpec| {
        let by = n.by.as_ref().filter(|_| sides.get(n.id.as_str()) != Some(&Side::Split))?;
        Some(Invalid::new(Why::Conflict, &n.id, format!("is to divide by `{by}`, and it is no `split`: only one divides a value")))
    };
    let mut errors: Vec<Invalid> = pipeline.instances.iter().filter_map(no_split_by).collect();
    // The choices given a node instance, each by its name in the library.
    let given = |n: &InstanceSpec| -> Vec<(&'static str, crate::Choice)> {
        let named = |name: &String| lib.choices().iter().find(|c| c.0 == name.as_str()).cloned();
        n.choices.iter().filter_map(named).collect()
    };
    for n in &pipeline.instances {
        for name in n.choices.iter().filter(|name| !lib.choices().iter().any(|c| c.0 == name.as_str())) {
            errors.push(Invalid::new(Why::Unknown, &n.id, format!("is given the choice `{name}`, and the library it is compiled with holds none of that name")));
        }
    }
    let streams = |n: &InstanceSpec| stream::GENERIC.contains(&n.node.as_str()) && untyped(n, lib);
    for n in &pipeline.instances {
        if let Some(of) = n.of.as_ref().filter(|_| !(streams(n) && n.node == stream::READ)) {
            errors.push(Invalid::new(Why::Conflict, &n.id, format!("is to read `{of}` back, and it is no `read`: only one is told its type")));
        }
    }
    for n in pipeline.instances.iter().filter(|n| !streams(n)) {
        for (_, c) in given(n) {
            errors.push(Invalid::new(Why::Conflict, &n.id, format!("is given {c}, and `{}` takes no choice of a `{}`", n.node, c.knob())));
        }
    }
    if sides.is_empty() && !pipeline.instances.iter().any(streams) && !pipeline.topology.units.iter().any(|u| u.is_group()) {
        return ((Cow::Borrowed(pipeline), Cow::Borrowed(lib)), errors);
    }
    let direct = crate::groups::direct(pipeline);
    // The splits upstream of the bundle `instance` writes, nearest first: those whose pieces reach
    // it through node instances on work groups, no join between, each with the edge leaving it
    // toward `instance`.
    let upstream = |instance: &str| -> Vec<(&str, &EdgeSpec)> {
        let (mut on, mut found) = (vec![instance], vec![]);
        let mut at = 0;
        while let Some(&n) = on.get(at) {
            at += 1;
            for e in direct.edges.iter().filter(|e| e.to.instance == n) {
                let from = e.from.instance.as_str();
                match sides.get(from) {
                    Some(Side::Split) if !found.iter().any(|(s, _)| *s == from) => found.push((from, e)),
                    None if group_of(pipeline, from).is_some() && !on.contains(&from) => on.push(from),
                    _ => {}
                }
            }
        }
        found
    };
    let (mut g, mut l) = (pipeline.clone(), lib.clone());
    let made = |l: &mut Library, n: &mut InstanceSpec, of: &Port| -> Vec<Invalid> {
        let (made, wrong) = stream::node(&n.node, of, &given(n), lib);
        let wrong = wrong.into_iter().map(|(why, said)| Invalid::new(why, &n.id, said)).collect();
        let Some((name, made)) = made else { return wrong };
        if l.listed(name).is_none() {
            l.nodes_mut().push((name, crate::node_maker(move || made.clone())));
        }
        // The node says the type and the choices now.
        (n.node, n.of, n.choices) = (name.into(), None, vec![]);
        wrong
    };
    // What a `read` gives waits for nothing: the pipeline says its type.
    for n in g.instances.iter_mut().filter(|n| streams(n) && n.node == stream::READ) {
        let of = n.of.as_ref().ok_or_else(|| "names no type to read back (`of`): bytes do not say what they are of".to_string());
        let of = of.and_then(|of| crate::input::stored_type(lib, of));
        errors.extend(match of {
            Ok(of) => made(&mut l, n, &of),
            Err(why) => vec![Invalid::new(Why::Unknown, &n.id, why)],
        });
    }
    // Per split made, the value it splits and the split it divides by.
    let mut wholes: HashMap<&str, (Port, Option<Splitting>)> = HashMap::new();
    let mut left: Vec<usize> = (0..g.instances.len()).filter(|&n| sides.contains_key(g.instances[n].id.as_str()) || streams(&g.instances[n]) && g.instances[n].node == stream::WRITE).collect();
    // Per part waiting, the part it waits for and the edge it waits through.
    let mut waits: HashMap<&str, (&str, &EdgeSpec)> = HashMap::new();
    while !left.is_empty() {
        let waiting: HashSet<&str> = left.iter().map(|&n| pipeline.instances[n].id.as_str()).collect();
        let before = left.len();
        left.retain(|&n| {
            let InstanceSpec { id, node, by: named, .. } = &pipeline.instances[n];
            // None: a `write`.
            let side = sides.get(id.as_str()).copied();
            let takes = side.map_or(stream::VALUE, |s| s.ports()[0]);
            let Some(e) = direct.edges.iter().find(|e| e.to.instance == *id && e.to.port == takes) else {
                errors.push(Invalid::new(Why::MissingInput, id, format!("nothing is bound to its input `{takes}`")));
                return false;
            };
            // A join waits for the splits upstream of its bundle.
            let splits = match side {
                Some(Side::Join) if group_of(pipeline, &e.from.instance).is_some() => upstream(&e.from.instance),
                _ => vec![],
            };
            let mut first = std::iter::once((e.from.instance.as_str(), e)).chain(splits.iter().copied());
            if let Some(wait) = first.find(|(w, _)| waiting.contains(w)) {
                waits.insert(id.as_str(), wait);
                return true;
            }
            let splits: Vec<&str> = splits.into_iter().map(|(s, _)| s).collect();
            // Of no known node: refused itself, and nothing says what it gives.
            if g.instances.iter().any(|n| n.id == e.from.instance && l.node(&n.node).is_none()) {
                return false;
            }
            let port = match crate::groups::output(&g, &l, &e.from) {
                Err(why) => {
                    errors.push(Invalid::new(Why::Unknown, pipeline.edge_said(e), why));
                    return false;
                }
                Ok(port) => port,
            };
            let Some(side) = side else {
                errors.extend(made(&mut l, &mut g.instances[n], &port));
                return false;
            };
            // What a split splits, by the one named; what a join joins into, by the join the bundle
            // carries: the type and the split of a split it reads itself, else of its own type's
            // where that is its own piece, else of the split its pieces are of.
            let first = |port: &Port| (port.clone(), port.splitting().cloned());
            let (whole, by) = match (side, wholes.get(e.from.instance.as_str())) {
                (Side::Split, _) => {
                    let named = named.as_ref().filter(|_| !port.splittings.is_empty());
                    let found = named.and_then(|name| port.splitting_named(name));
                    if let Some(name) = named.filter(|_| found.is_none()) {
                        let states: Vec<String> = port.splittings.iter().map(|s| format!("`{}`", s.name)).collect();
                        let why = format!("`{}` states no split named `{name}`: it states {}", port.category_name(), states.join(", "));
                        errors.push(Invalid::new(Why::Unknown, id, why));
                    }
                    (port.clone(), found.or(port.splitting()).cloned())
                }
                (Side::Join, Some(split)) => split.clone(),
                (Side::Join, None) => match port.splittings.iter().find(|s| s.is_own()) {
                    Some(own) => (port.clone(), Some(own.clone())),
                    None => {
                        let carried = splits.iter().filter_map(|s| wholes.get(s)).find(|(_, by)| {
                            by.as_ref().and_then(Splitting::piece_type) == Some(port.typed())
                        });
                        carried.cloned().unwrap_or_else(|| first(&port))
                    }
                },
            };
            // Its type is known all the same, for the checks after this one.
            if by.is_none() {
                errors.push(Invalid::new(Why::TypeMismatch, id, no_split(&whole)));
            }
            let rejoin = rejoins.get(id.as_str()).cloned();
            if let Some(r) = &rejoin {
                let (bundle, joined) = (port.category_name(), whole.category_name());
                if r.piece.0 != port.typed() {
                    errors.push(Invalid::new(Why::TypeMismatch, id, format!("its join takes pieces of `{}`, and the bundle bound to it is of `{bundle}`", r.piece.1)));
                } else if r.whole.0 != whole.typed() {
                    errors.push(Invalid::new(Why::TypeMismatch, id, format!("its join gives `{}`, and the bundle bound to it joins into `{joined}`", r.whole.1)));
                }
            }
            if side == Side::Split {
                wholes.insert(id.as_str(), (port.clone(), by.clone()));
            }
            let name = name(node, &whole, by.as_ref());
            if !l.nodes().iter().any(|c| c.0 == name) {
                let made = side.node(&whole, by.as_ref(), lib, rejoin);
                l.nodes_mut().push((name, crate::node_maker(move || made.clone())));
            }
            // The node says the split now.
            (g.instances[n].node, g.instances[n].by) = (name.into(), None);
            false
        });
        if left.len() == before {
            let stuck: Vec<&str> = left.iter().map(|&n| pipeline.instances[n].id.as_str()).collect();
            errors.extend(circles(pipeline, &stuck, &waits));
            break;
        }
    }
    for n in (0..pipeline.instances.len()).filter(|&n| streams(&pipeline.instances[n])) {
        let made = l.node(&g.instances[n].node);
        errors.extend(made.and_then(|c| crate::strategy::at_their_pace(&mut g, n, &c)));
    }
    errors.extend(Pieces { pipeline: &g, lib: &l, sides: &sides }.refused());
    ((Cow::Owned(g), Cow::Owned(l)), errors)
}

/// The circles among the parts `stuck` of `pipeline`, each part waiting for another ([`typed`]'s
/// `waits`): per circle, the edge closing it refused: the one the part of it written first waits
/// through.
fn circles(pipeline: &BuiltPipeline, stuck: &[&str], waits: &HashMap<&str, (&str, &EdgeSpec)>) -> Vec<Invalid> {
    let written = |n: &str| pipeline.instances.iter().position(|m| m.id == n);
    let (mut seen, mut errors): (HashSet<&str>, Vec<Invalid>) = (HashSet::new(), vec![]);
    for &start in stuck {
        let mut path = vec![];
        let mut at = start;
        while !seen.contains(at) && !path.contains(&at) {
            path.push(at);
            match waits.get(at) {
                Some((next, _)) => at = next,
                None => break,
            }
        }
        let circle = path.iter().position(|&p| p == at).map(|k| path[k..].to_vec());
        seen.extend(path);
        let Some(circle) = circle else { continue };
        let first = *circle.iter().min_by_key(|&&p| written(p)).expect("a circle has parts");
        let (_, edge) = waits[first];
        let parts = circle.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ");
        errors.push(Invalid::new(
            Why::Cycle,
            pipeline.edge_said(edge),
            format!(
                "closes a circle of splits and joins ({parts}): what `{first}` is given is made of what it \
                 gives, so no type is known for it"
            ),
        ));
    }
    errors
}

/// The work group node instance `instance` of `pipeline` is on.
fn group_of<'a>(pipeline: &'a BuiltPipeline, instance: &str) -> Option<&'a str> {
    let unit = pipeline.instances.iter().find(|n| n.id == instance)?.unit.as_deref()?;
    pipeline.topology.unit(unit).filter(|u| u.is_group()).map(|u| u.name.as_str())
}

/// Whether work groups `a` and `b` of `pipeline` divide alike: the same members in the same order,
/// so the piece member k of the one wrote is member k's of the other.
fn alike(pipeline: &BuiltPipeline, a: &str, b: &str) -> bool {
    let members = |g: &str| pipeline.topology.unit(g).map(|u| &u.members);
    a == b || members(a) == members(b)
}

/// Why `gives` cannot be bound to `takes` where the one is a whole and the other a piece of it,
/// by name.
pub(crate) fn whole_or_piece(gives: &Port, takes: &Port) -> Option<String> {
    let piece_of = |whole: &Port, piece: &Port| whole.splittings.iter().any(|s| s.piece_type() == Some(piece.typed()));
    let (g, t) = (gives.category_name(), takes.category_name());
    if piece_of(gives, takes) {
        Some(format!(": it gives a whole `{g}` where a piece of it (`{t}`) is taken: put a `split` between"))
    } else if piece_of(takes, gives) {
        Some(format!(": it gives a piece (`{g}`) where a whole `{t}` is taken: put a `join` between"))
    } else {
        None
    }
}

/// Why a value of the type of `port` is not split.
pub(crate) fn no_split(port: &Port) -> String {
    format!("`{}` states no split: nothing says how a value of it divides into pieces and joins back", port.category_name())
}

/// What a value is in: one piece, the pieces of a split, those a work group's members wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum In<'a> {
    One,
    Split,
    Group(&'a str),
}

/// Where the values of a pipeline ([`typed`]) are in pieces.
struct Pieces<'a> {
    pipeline: &'a BuiltPipeline,
    lib: &'a Library,
    sides: &'a HashMap<&'a str, Side>,
}

impl<'a> Pieces<'a> {
    /// The work group node instance `instance` is on.
    fn group(&self, instance: &str) -> Option<&'a str> {
        group_of(self.pipeline, instance)
    }

    /// What output `end` (of a node instance or an input node) is in: a grid a work group's node
    /// instance scatters into is one value, its members' grids joined by the scatter's combine.
    fn is_in(&self, end: &End) -> In<'a> {
        match (self.sides.get(end.instance.as_str()), self.group(&end.instance)) {
            (Some(Side::Split), _) => In::Split,
            (Some(Side::Join), _) | (None, None) => In::One,
            (None, Some(_)) if self.scattered(end) => In::One,
            (None, Some(group)) => In::Group(group),
        }
    }

    /// Whether output `end` is of a node instance scattering into it.
    fn scattered(&self, end: &End) -> bool {
        let Some(n) = self.pipeline.instances.iter().find(|n| n.id == end.instance) else { return false };
        let Some(decl) = self.lib.node(&n.node) else { return false };
        let Some(port) = decl.outputs.iter().position(|p| p.name == end.port) else { return false };
        let into = |w: &Write| matches!(*w, Write::Output { port: p, how: Out::Scatter(..) } if p == port);
        decl.functions.iter().any(|f| f.writes.iter().any(into))
    }

    fn alike(&self, a: &str, b: &str) -> bool {
        alike(self.pipeline, a, b)
    }

    /// What reading `end` gives; a group of values with a member in pieces is in pieces.
    fn read(&self, end: &End) -> In<'a> {
        let all = self.pipeline.sources(end);
        all.iter().map(|s| self.is_in(s)).find(|i| *i != In::One).unwrap_or(In::One)
    }

    /// Every edge, output and node instance of a work group reading or giving values in other
    /// pieces than it can.
    fn refused(&self) -> Vec<Invalid> {
        let mut errors = vec![];
        let whole = "is in pieces, and only a node instance on their work group reads those: put a `join` between";
        for e in &self.pipeline.edges {
            let (at, read, to) = (self.pipeline.edge_said(e), self.read(&e.from), e.to.instance.as_str());
            let values = self.pipeline.groups.iter().any(|g| g.name == e.from.instance);
            let why = match (self.sides.get(to), self.group(to), read) {
                (Some(Side::Split), _, In::Split | In::Group(_)) => "is in pieces already".into(),
                (Some(Side::Join), _, In::One) => "is one value, and a `join` takes the pieces of one".into(),
                (Some(_), ..) => continue,
                (None, Some(_), In::One | In::Split) if read == In::One || !values => continue,
                (None, Some(on), In::Group(of)) if self.alike(on, of) && !values => continue,
                (None, None, In::One) => continue,
                (None, Some(on), In::Group(of)) if !self.alike(on, of) => {
                    let port = crate::groups::output(self.pipeline, self.lib, &e.from).ok();
                    let lacks = port.filter(|p| p.splittings.is_empty()).map(|p| format!(" ({})", no_split(&p)));
                    let lacks = lacks.unwrap_or_default();
                    format!("is in the pieces of work group `{of}`, and is read on `{on}`, of other members{lacks}: put a `join` and a `split` between")
                }
                _ => whole.into(),
            };
            errors.push(Invalid::new(Why::TypeMismatch, at, format!("`{}` {why}", e.from)));
        }
        for (name, end) in self.pipeline.outputs.iter().filter(|o| self.read(&o.1) != In::One) {
            errors.push(Invalid::new(Why::TypeMismatch, name, format!("`{end}` {whole}")));
        }
        for n in &self.pipeline.instances {
            let Some(group) = self.group(&n.id) else { continue };
            if self.sides.contains_key(n.id.as_str()) {
                errors.push(Invalid::new(Why::Placement, &n.id, format!("a `split` or `join` stands before or after a work group, not on one (`{group}`)")));
            } else if let Some(decl) = self.lib.node(&n.node) {
                errors.extend(self.on_group(n, &decl).into_iter().map(|why| Invalid::new(Why::Unfit, &n.id, format!("on work group `{group}`: {why}"))));
            }
        }
        errors
    }

    /// Why node instance `n`, declared as `decl`, cannot run in pieces, by what it reads: inputs
    /// read at its own index in the pieces of splits of different algorithms, one read so whole,
    /// one read at any index where pieces cannot answer, or one giving the extent of a grid it
    /// scatters into in pieces (by what it writes: refused as a node instance over several devices
    /// is, where it is placed, [`crate::Combine::join_words`] joining its scatters).
    fn on_group(&self, n: &InstanceSpec, decl: &Node) -> Vec<String> {
        let bound = |port: &Port| self.pipeline.edges.iter().find(|e| e.to.instance == n.id && e.to.port == port.name);
        let read: Vec<Option<In>> = decl.inputs.iter().map(|p| bound(p).map(|e| self.read(&e.from))).collect();
        let mut out = vec![];
        if !read.iter().flatten().any(|r| *r != In::One) {
            // Its own grid's size gives the pieces, as each output's type divides it.
            let mut written: Vec<usize> = decl.functions.iter()
                .filter(|f| matches!(f.domain, Domain::Grid(_)))
                .flat_map(|f| &f.writes)
                .filter_map(|w| match *w { Write::Output { port, how: Out::One } => Some(port), _ => None })
                .collect();
            written.sort_unstable();
            written.dedup();
            // A grid it only scatters over divides evenly.
            if !decl.functions.iter().any(|f| matches!(f.domain, Domain::Grid(_))) {
                out.push("no input of it is in pieces, and no grid of its own gives them: put a `split` before one".into());
            }
            for port in written {
                let given = &decl.outputs[port];
                if given.splittings.is_empty() {
                    out.push(format!("no input of it is in pieces, and its output `{}`: {}", given.name, no_split(given)));
                }
            }
        }
        // The splits it reads the pieces of at its own index, and their algorithms.
        let at_own = |k: usize, r: &Read| matches!(*r, Read::Input { input, how: Access::AtOwn } if input == k);
        let own = |k: usize| decl.functions.iter().flat_map(|f| &f.reads).any(|r| at_own(k, r));
        let ports = decl.inputs.iter().enumerate().filter(|(k, _)| own(*k)).filter_map(|(_, p)| bound(p));
        let ends = ports.flat_map(|e| self.pipeline.sources(&e.from));
        let splits: Vec<(String, &str)> = ends.filter(|end| self.is_in(end) == In::Split).filter_map(|end| {
            let port = crate::groups::output(self.pipeline, self.lib, &end).ok()?;
            Some((end.instance.to_string(), port.splitting()?.name))
        }).collect();
        if let Some((first, by)) = splits.first()
            && let Some((other, another)) = splits.iter().find(|s| s.1 != *by)
        {
            out.push(format!(
                "what it reads at each call's own index is in the pieces of `{first}`, by `{by}`, and of `{other}`, by \
                 `{another}`: they divide by one algorithm"
            ));
        }
        // What is bound, as its writer declares it.
        let given: Vec<Option<Port>> = decl.inputs.iter().map(|p| crate::groups::output(self.pipeline, self.lib, &bound(p)?.from).ok()).collect();
        for f in &decl.functions {
            for w in &f.writes {
                let &Write::Output { port, how: Out::Scatter(_) } = w else { continue };
                // One its own knobs size is the same in every member.
                let Some(input) = decl.outputs[port].extent.and_then(crate::GridSize::input) else { continue };
                if read[input].is_some_and(|r| r != In::One) {
                    out.push(format!(
                        "`{}` gives the extent of the grid `{}` scatters into, and is in pieces: each member writes the same whole grid",
                        decl.inputs[input].name, decl.outputs[port].name
                    ));
                }
            }
            let items = matches!(f.domain, Domain::Items { .. });
            for r in &f.reads {
                let Read::Input { input, how } = *r else { continue };
                let (port, Some(read)) = (&decl.inputs[input], read[input]) else { continue };
                let reach = given[input].as_ref().and_then(Port::splitting).or(port.splitting()).map(|s| s.reach);
                match (how, read) {
                    (Access::AtOwn, In::One) => out.push(format!("`{}` is read at each call's own index, so it is taken in pieces: put a `split` before it", port.name)),
                    (Access::AtAny, In::Split | In::Group(_)) if reach == Some(Across::Never) => out.push(format!(
                        "`{}` is read at any index, and a piece of `{}` reads nothing of its neighbours",
                        port.name,
                        port.category_name()
                    )),
                    (Access::AtAny, In::Split | In::Group(_)) if items => out.push(format!(
                        "`{}` is read at any index by `{}`, which runs over the items of a piece and knows no index outside it",
                        port.name, f.name
                    )),
                    _ => {}
                }
            }
        }
        out
    }
}
