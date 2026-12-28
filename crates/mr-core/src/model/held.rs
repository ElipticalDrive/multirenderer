//! What the ports of a node hold of their types ([`Held`]), and the node as declared so: each port of
//! a type stating parts as the type holding them ([`declared`]), each of a type of members standing
//! as its members held ([`expand`]).
use crate::{GridSize, Need, Node, PartBits, Port, Read, Write};

/// What one node's ports hold: per input and per output (by name), the bits of the parts held
/// ([`crate::Parts::bits`]); a port not listed holds none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// Per input, its name and the bits of the parts its value holds.
    pub inputs: Vec<(&'static str, PartBits)>,
    /// Per output, its name and the bits of the parts its value holds.
    pub outputs: Vec<(&'static str, PartBits)>,
    /// The knobs needing recompilation ([`crate::InputKnob::recompiles`]) whose values reach
    /// its inputs from the input nodes stating them, through the edges and the nodes passing a
    /// value of their type on: each name once, with its value.
    pub knobs: Vec<(&'static str, f64)>,
}

impl Held {
    fn of(list: &[(&'static str, PartBits)], port: &str) -> PartBits {
        list.iter().find(|(p, _)| *p == port).map_or(0, |(_, m)| *m)
    }
    /// The bits of the parts held on input `port`; 0 where none.
    pub fn input(&self, port: &str) -> PartBits {
        Held::of(&self.inputs, port)
    }
    /// The bits of the parts held on output `port`; 0 where none.
    pub fn output(&self, port: &str) -> PartBits {
        Held::of(&self.outputs, port)
    }
}

/// `decl` with each port of a type stating parts declared as the type holding what `held`
/// says it holds.
pub fn declared(mut decl: Node, held: &Held) -> Node {
    for p in &mut decl.inputs {
        *p = p.holding(held.input(p.name));
    }
    for p in &mut decl.outputs {
        *p = p.holding(held.output(p.name));
    }
    expand(&mut decl, held);
    decl
}

/// The name of the member `part` of `port`: `PORT.PART`, one string for each name.
pub fn name(port: &str, part: &str) -> &'static str {
    crate::wire::kept(&format!("{port}.{part}"))
}

/// The members `port` holds by `bits`, in the order of its parts: (part's index, its name).
pub(crate) fn held(port: &Port, bits: crate::PartBits) -> Vec<(usize, &'static str)> {
    match &port.parts {
        Some(p) if p.members => p.parts.iter().enumerate().filter(|(k, _)| bits >> k & 1 == 1).map(|(k, t)| (k, t.name)).collect(),
        _ => vec![],
    }
}

/// `decl` (its ports holding the parts `held` says) with each port of a type of members
/// standing as its members held (see the module's doc).
pub(crate) fn expand(decl: &mut Node, held: &Held) {
    // The members pushed are expanded in turn: a member of a type of members stands as its
    // own members held, each member holding the parts held under its name.
    let mut i = 0;
    while i < decl.inputs.len() {
        let members = self::held(&decl.inputs[i], held.input(decl.inputs[i].name));
        if !decl.inputs[i].has_members() {
            i += 1;
            continue;
        }
        let mut at = vec![];
        for (k, _) in members {
            at.push(decl.inputs.len());
            let m = decl.inputs[i].member(k);
            decl.inputs.push(m.holding(held.input(m.name)));
        }
        // Holding no member (nothing bound to it), it stands as declared: needed as it states.
        if at.is_empty() {
            i += 1;
            continue;
        }
        // The members its node is handed (not those only bound, [`asked`]).
        let port = &decl.inputs[i];
        let part = |m: usize| member_part(&decl.inputs[m], port);
        let asked: Vec<usize> = at.iter().copied().filter(|&m| self::asked(&decl.outputs, port, part(m))).collect();
        let p = &mut decl.inputs[i];
        (p.need, p.stored) = (Need::Optional, None);
        // The size of a grid stated from the port is stated from its one member asked.
        let stated = |size: &mut GridSize| match (size, &asked[..]) {
            (GridSize::Extent { input, .. }, &[m]) if *input == i => *input = m,
            _ => {}
        };
        decl.outputs.iter_mut().filter_map(|o| o.extent.as_mut()).for_each(stated);
        for f in &mut decl.functions {
            f.extents_mut().for_each(stated);
            // A domain over the port is over its one member asked (the items of that member).
            if let ([m], crate::Domain::Items { input }) = (&asked[..], &mut f.domain)
                && *input == i
            {
                *input = *m;
            }
            let reads = std::mem::take(&mut f.reads);
            for r in reads {
                match r {
                    Read::Input { input, how } if input == i => f.reads.extend(asked.iter().map(|&input| Read::Input { input, how })),
                    r => f.reads.push(r),
                }
            }
        }
        i += 1;
    }
    let mut o = 0;
    while o < decl.outputs.len() {
        let members = self::held(&decl.outputs[o], held.output(decl.outputs[o].name));
        if !decl.outputs[o].has_members() {
            o += 1;
            continue;
        }
        let mut at = vec![];
        for (k, _) in members {
            at.push(decl.outputs.len());
            let m = decl.outputs[o].member(k);
            decl.outputs.push(m.holding(held.output(m.name)));
        }
        decl.outputs[o].stored = None;
        for f in &mut decl.functions {
            let writes = std::mem::take(&mut f.writes);
            for w in writes {
                match w {
                    Write::Output { port, how } if port == o => {
                        f.writes.push(w);
                        f.writes.extend(at.iter().map(|&port| Write::Output { port, how }));
                    }
                    w => f.writes.push(w),
                }
            }
        }
        o += 1;
    }
}

/// Per port of a type of members among `ports` (declared, or as [`expand`] left them), each
/// member held (`held` by the port's name): the port's index, the part's name, and the index of
/// the port its member is (none where not expanded).
pub(crate) fn indices(ports: &[Port], held: impl Fn(&str) -> crate::PartBits) -> Vec<(usize, &'static str, usize)> {
    let mut out = vec![];
    for (i, p) in ports.iter().enumerate() {
        for (_, part) in self::held(p, held(p.name)) {
            if let Some(m) = ports.iter().position(|q| q.name == name(p.name, part)) {
                out.push((i, part, m));
            }
        }
    }
    out
}

/// Whether the node of input `port` (of a type of members) asks its member `part`: it reads
/// it, or an output of `outputs` carries the port (for its readers), or it names no part read.
/// A member held and not asked (brought by an observed edge) is bound, not handed to the node.
pub(crate) fn asked(outputs: &[Port], port: &Port, part: &str) -> bool {
    let heads = || port.reads.iter().map(|r| r.0.split('.').next().unwrap_or(r.0));
    port.reads.is_empty() || outputs.iter().any(|o| o.carries.contains(&port.name)) || heads().any(|h| h == part)
}

/// Per port of a type of members holding one member, to any depth (each member of a member
/// holding one again): the port and the member it stands as (`members` as
/// [`crate::Knobs::members_in`] lists them). A node reads such a port as that member.
pub fn standing(members: &[(usize, &'static str, usize)]) -> Vec<(usize, usize)> {
    let one = |p: usize| match members.iter().filter(|m| m.0 == p).collect::<Vec<_>>()[..] {
        [m] => Some(m.2),
        _ => None,
    };
    let mut out = vec![];
    for p in members.iter().map(|m| m.0).collect::<std::collections::BTreeSet<_>>() {
        let mut at = p;
        while let Some(m) = one(at) {
            at = m;
        }
        if at != p {
            out.push((p, at));
        }
    }
    out
}

/// The part of `port` (of a type of members) that its member `member` is.
pub(crate) fn member_part<'a>(member: &'a Port, port: &Port) -> &'a str {
    member.name.strip_prefix(port.name).and_then(|r| r.strip_prefix('.')).unwrap_or(member.name)
}
