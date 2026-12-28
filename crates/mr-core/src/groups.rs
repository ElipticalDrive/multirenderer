//! Groups: values marked as arriving together. A group is a type of members
//! ([`crate::Parts::members`]) stated as one: `group NAME : TYPE [MEMBER=A.out]...`
//! ([`GroupSpec`]) says which outputs its members are. Read whole (`NAME`), its reader is given
//! the members it reads, all of one value of the group; `NAME.MEMBER` is that member alone, the
//! very output the group was given for it.
//!
//! Where the members read together are made by different nodes (or come in by different input
//! nodes, or are themselves joined), the compiler puts one joining section into the compiled
//! pipeline ([`Join`], [`crate::CompiledPipeline::joins`]), named for the group it joins, however
//! many read it: the only place that waits for one member because of another. Members made by one
//! node need none. A reader of one member alone reads that member, not the join.
//!
//! Outputs that must arrive together are one group's: its makers are one part, the outputs of
//! parts apart arriving each at its own pace ([`crate::asynchronous`]).
//!
//! What a joining section does where it stands: nothing but wait. Within a run every member is
//! there when its reader runs, so there it has no function to run and copies nothing: its readers
//! read each member where its maker left it, fused where the rules allow. Over an asynchronous
//! edge it is what joins the makers into one producer (as any node reading them would), so each
//! value of the group arrives whole, its members of one run ([`crate::asynchronous`]).
use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};

use crate::pipeline::{End, BuiltPipeline, GroupSpec, INPUT_PORT};
use crate::{Invalid, Library, Port, Why};

crate::wire::wired! {
    /// The joining section of a group in a compiled pipeline (see the module's documentation).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Join {
        /// Its name: `join of GROUP`.
        pub name: String,
        /// The group's type ([`crate::Port::category_name`]).
        pub ty: String,
        /// The members it joins, in the order the group states them, each with what gives it: an
        /// output (`A.x`), or the joining section of a group inside this one.
        pub members: Vec<(String, String)>,
        /// What reads the joined value: inputs (`B.y`), output nodes, joining sections.
        pub readers: Vec<String>,
    }
}

impl std::fmt::Display for Join {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let members: Vec<String> = self.members.iter().map(|(m, from)| format!("{m} from {from}")).collect();
        write!(f, "{}: {}; read by {}", self.name, members.join(", "), self.readers.join(", "))
    }
}

/// A joining section as the compiler holds it.
pub(crate) struct Joined {
    pub(crate) join: Join,
    /// The nodes making what it joins, input nodes among them.
    pub(crate) makers: BTreeSet<String>,
    /// Per read of the joined value, the edges it became ([`crate::members::traced`]'s).
    pub(crate) reads: Vec<Vec<usize>>,
}

fn is_whole(e: &End) -> bool {
    e.port == INPUT_PORT
}

impl BuiltPipeline {
    fn group(&self, name: &str) -> Option<&GroupSpec> {
        self.groups.iter().find(|g| g.name == name)
    }

    /// What `end` stands for: the output a group was given for the member `end` names, else
    /// `end` itself (a whole group too; a member no group was given).
    fn stands_for<'g>(&'g self, end: &'g End) -> Cow<'g, End> {
        let mut at = Cow::Borrowed(end);
        // Each turn goes one group further; more turns than groups go round.
        for _ in 0..=self.groups.len() {
            let Some(group) = self.group(&at.instance).filter(|_| !is_whole(&at)) else { break };
            let (member, inside) = at.port.split_once('.').map_or((at.port.as_str(), None), |(m, i)| (m, Some(i)));
            let Some((_, from)) = group.members.iter().find(|(m, _)| m == member) else { break };
            at = match inside {
                None => Cow::Borrowed(from),
                // A member of a member: known where that one is a group itself.
                Some(inside) => {
                    let from = self.stands_for(from).into_owned();
                    if self.group(&from.instance).is_none() {
                        break;
                    }
                    Cow::Owned(End { instance: from.instance, port: inside.into() })
                }
            };
        }
        at
    }

    /// The outputs of nodes and input nodes whose values reach what reads `end`: `end` itself,
    /// or, from a group, those its members (and theirs) are given; for what follows a pipeline's
    /// edges back, a group being no node.
    pub fn sources(&self, end: &End) -> Vec<End> {
        let (mut out, mut seen, mut todo) = (vec![], vec![], vec![self.stands_for(end).into_owned()]);
        while let Some(end) = todo.pop() {
            match self.group(&end.instance).filter(|_| is_whole(&end)) {
                Some(g) if !seen.contains(&end) => todo.extend(g.members.iter().rev().map(|(_, from)| self.stands_for(from).into_owned())),
                Some(_) => {}
                None if out.contains(&end) => {}
                None => out.push(end.clone()),
            }
            seen.push(end);
        }
        out
    }

    /// It without its groups, what reads one reading each of its sources
    /// ([`BuiltPipeline::sources`]): for what asks only which nodes feed which.
    pub fn ungrouped(&self) -> BuiltPipeline {
        let mut g = BuiltPipeline { groups: vec![], ..self.clone() };
        let edge = |e: &crate::pipeline::EdgeSpec| {
            self.sources(&e.from).into_iter().map(|from| crate::pipeline::EdgeSpec { from, ..e.clone() }).collect::<Vec<_>>()
        };
        g.edges = self.edges.iter().flat_map(edge).collect();
        let output = |(name, end): &(String, End)| self.sources(end).into_iter().map(|from| (name.clone(), from)).collect::<Vec<_>>();
        g.outputs = self.outputs.iter().flat_map(output).collect();
        g
    }
}

/// `pipeline` with every end naming a member of a group as the output it stands for: what still
/// reads a group reads it whole.
pub(crate) fn direct(pipeline: &BuiltPipeline) -> Cow<'_, BuiltPipeline> {
    if pipeline.groups.is_empty() {
        return Cow::Borrowed(pipeline);
    }
    let mut g = pipeline.clone();
    let ends = g.edges.iter_mut().map(|e| &mut e.from).chain(g.outputs.iter_mut().map(|o| &mut o.1));
    for end in ends.chain(g.groups.iter_mut().flat_map(|g| &mut g.members).map(|m| &mut m.1)) {
        *end = pipeline.stands_for(end).into_owned();
    }
    Cow::Owned(g)
}

/// The outputs of `pipeline` ([`direct`]), one showing a whole group as one per member the group
/// is given, named as [`crate::members`] names it.
pub(crate) fn outputs(pipeline: &BuiltPipeline) -> Vec<(String, End)> {
    let mut out = vec![];
    // Each step into a group is one of its members: more than there are groups go round.
    let mut todo: Vec<(String, End, usize)> = pipeline.outputs.iter().rev().map(|(n, e)| (n.clone(), e.clone(), 0)).collect();
    while let Some((name, end, depth)) = todo.pop() {
        match pipeline.group(&end.instance).filter(|_| is_whole(&end) && depth <= pipeline.groups.len()) {
            Some(g) => todo.extend(g.members.iter().rev().map(|(m, from)| (format!("{name}.{m}"), from.clone(), depth + 1))),
            None => out.push((name, end)),
        }
    }
    out
}

/// The port of output `end` as declared, or why there is none.
pub(crate) fn output(pipeline: &BuiltPipeline, lib: &Library, end: &End) -> Result<Port, String> {
    let of_type = |ty: &str| crate::input::stored_type(lib, ty);
    if let Some(i) = pipeline.inputs.iter().find(|i| i.name == end.instance) {
        return of_type(&i.ty);
    }
    if let Some(g) = pipeline.group(&end.instance) {
        return if is_whole(end) { of_type(&g.ty) } else { Err(no_member(pipeline, lib, g, &end.port)) };
    }
    let instance = pipeline.instances.iter().find(|n| n.id == end.instance).ok_or(format!("no node instance `{}`", end.instance))?;
    let ports = lib.node(&instance.node).ok_or(format!("no node `{}`", instance.node))?.outputs;
    let names: Vec<&str> = ports.iter().map(|p| p.name).collect();
    let none = format!("no output `{}` on `{}` (it has: {})", end.port, end.instance, names.join(", "));
    ports.into_iter().find(|p| p.name == end.port).ok_or(none)
}

/// The names of the members of the type named `ty`.
fn members(lib: &Library, ty: &str) -> Vec<&'static str> {
    let parts = crate::input::stored_type(lib, ty).ok().filter(Port::has_members).and_then(|p| p.parts);
    parts.map_or(vec![], |p| p.parts.iter().map(|t| t.name).collect())
}

/// Why `member` of group `g` can be read of no output.
fn no_member(pipeline: &BuiltPipeline, lib: &Library, g: &GroupSpec, member: &str) -> String {
    let (head, inside) = member.split_once('.').map_or((member, false), |(h, _)| (h, true));
    let has = members(lib, &g.ty);
    if !has.contains(&head) {
        return lacks(&g.ty, head, &has);
    }
    match g.members.iter().find(|(m, _)| m == head) {
        Some((_, from)) if inside && pipeline.group(&from.instance).is_none() => {
            format!("`{member}` of group `{}`: `{from}` gives `{head}` whole; read `{}.{head}`", g.name, g.name)
        }
        Some((_, from)) => format!("`{member}` of group `{}`: `{from}` has no such member", g.name),
        None => format!("group `{}` is given no member `{head}`", g.name),
    }
}

fn lacks(ty: &str, member: &str, has: &[&str]) -> String {
    format!("`{ty}` has no member `{member}` (it has: {})", has.join(", "))
}

/// What is refused of what a pipeline says of groups.
#[derive(Default)]
struct Refused {
    errors: Vec<Invalid>,
    /// The groups refused, or given what is refused itself: what reads one is said nothing of.
    groups: HashSet<String>,
    /// The inputs of the edges refused.
    inputs: Vec<End>,
}

/// Every refusal of what `pipeline` ([`direct`]) says of groups: a group of a type without
/// members, of a name taken, given no member, one its type lacks, one twice or one of another
/// type; a reader of a member it has not, or of the whole that has no such input.
fn refused(pipeline: &BuiltPipeline, lib: &Library) -> Refused {
    let mut errors = vec![];
    let mut groups = HashSet::new();
    let mut inputs = vec![];
    // Refused where it is made a node instance: one of no known node, an input node read of no
    // known type.
    let itself = |id: &String| match (pipeline.instances.iter().find(|n| n.id == *id), pipeline.inputs.iter().find(|i| i.name == *id)) {
        (_, Some(i)) => crate::input::is_read(pipeline, id) && !crate::input::typed(pipeline, lib, i),
        (Some(n), _) => lib.node(&n.node).is_none(),
        _ => false,
    };
    for (k, g) in pipeline.groups.iter().enumerate() {
        let mut refuse = |why: Why, reason: String| errors.push(Invalid::new(why, &g.name, reason));
        let instances = pipeline.instances.iter().map(|n| &n.id).chain(pipeline.inputs.iter().map(|i| &i.name));
        if instances.chain(pipeline.groups[..k].iter().map(|g| &g.name)).any(|n| *n == g.name) {
            refuse(Why::Twice, "a second node instance, input node or group with this name".into());
        }
        let port = match crate::input::stored_type(lib, &g.ty) {
            Ok(port) if port.has_members() => port,
            Ok(_) => {
                refuse(Why::TypeMismatch, format!("`{}` is no type of members, so no group's", g.ty));
                continue;
            }
            Err(e) => {
                refuse(Why::Unknown, e);
                continue;
            }
        };
        if g.members.is_empty() {
            refuse(Why::MissingInput, "a group given no member".into());
        }
        let has = members(lib, &g.ty);
        for (i, (member, from)) in g.members.iter().enumerate() {
            let Some(part) = has.iter().position(|m| m == member) else {
                refuse(Why::Unknown, lacks(&g.ty, member, &has));
                continue;
            };
            if g.members[..i].iter().any(|(m, _)| m == member) {
                refuse(Why::Twice, format!("its member `{member}` is given twice"));
                continue;
            }
            let takes = port.member(part);
            match output(pipeline, lib, from) {
                Err(_) if itself(&from.instance) => {
                    groups.insert(g.name.clone());
                }
                Err(e) => refuse(Why::Unknown, format!("its member `{member}`: {e}")),
                Ok(gives) if gives.ty != takes.ty => refuse(Why::TypeMismatch, format!(
                    "mismatched types: {from} carries {}, its member `{member}` takes {}",
                    gives.category_name(),
                    takes.category_name()
                )),
                Ok(_) => {}
            }
        }
    }
    groups.extend(errors.iter().map(|e| e.at.clone()));
    for e in &pipeline.edges {
        let at = pipeline.edge_said(e);
        if pipeline.group(&e.to.instance).is_some() {
            inputs.push(e.to.clone());
            errors.push(Invalid::new(Why::Unknown, &at, "a group's members are given where it is stated, not by an edge"));
        }
        // A member of a group refused is said nothing of.
        let Some(g) = pipeline.group(&e.from.instance).filter(|g| is_whole(&e.from) || !groups.contains(&g.name)) else { continue };
        if !is_whole(&e.from) {
            inputs.push(e.to.clone());
            errors.push(Invalid::new(Why::Unknown, &at, no_member(pipeline, lib, g, &e.from.port)));
        } else if let Some(c) = pipeline.instances.iter().find(|n| n.id == e.to.instance).and_then(|n| lib.node(&n.node))
            && !c.inputs.iter().any(|p| crate::lists::enters(p, &e.to.port))
        {
            let names: Vec<&str> = c.inputs.iter().map(|p| p.name).collect();
            inputs.push(e.to.clone());
            errors.push(Invalid::new(Why::Unknown, &e.to, format!("no input `{}` (it has: {})", e.to.port, names.join(", "))));
        }
    }
    for (name, end) in &pipeline.outputs {
        if let Some(g) = pipeline.group(&end.instance).filter(|g| !is_whole(end) && !groups.contains(&g.name)) {
            errors.push(Invalid::new(Why::Unknown, name, no_member(pipeline, lib, g, &end.port)));
        }
    }
    Refused { errors, groups, inputs }
}

/// `pipeline` as [`direct`] gives it, what it says of groups checked, and what is refused: it is
/// without the groups refused, what reads those marked
/// ([`BuiltPipeline::refused`](field@BuiltPipeline::refused)).
pub(crate) fn checked<'g>(pipeline: &'g BuiltPipeline, lib: &Library) -> (Cow<'g, BuiltPipeline>, Vec<Invalid>) {
    let g = direct(pipeline);
    if g.groups.is_empty() {
        return (g, vec![]);
    }
    let Refused { errors, mut groups, inputs } = refused(&g, lib);
    if errors.is_empty() && groups.is_empty() {
        return (g, errors);
    }
    let mut g = g.into_owned();
    // A group given a refused one has no value either.
    loop {
        let given = |h: &&GroupSpec| !groups.contains(&h.name) && h.members.iter().any(|(_, from)| groups.contains(&from.instance));
        let more: Vec<String> = g.groups.iter().filter(given).map(|h| h.name.clone()).collect();
        if more.is_empty() {
            break;
        }
        groups.extend(more);
    }
    let reads = g.edges.iter().filter(|e| groups.contains(&e.from.instance)).map(|e| e.to.clone());
    let reads: Vec<End> = reads.chain(inputs).collect();
    g.refused.extend(reads);
    let mut outputs = std::mem::take(&mut g.outputs);
    outputs.retain(|(_, e)| !groups.contains(&e.instance) && (is_whole(e) || g.group(&e.instance).is_none()));
    g.outputs = outputs;
    g.groups.retain(|h| !groups.contains(&h.name));
    (Cow::Owned(g), errors)
}

/// The output giving member `part` of the whole group `instance`, if it is a group given it.
pub(crate) fn member<'g>(pipeline: &'g BuiltPipeline, instance: &str, part: &str) -> Option<&'g End> {
    pipeline.group(instance)?.members.iter().find(|(m, _)| m == part).map(|(_, from)| from)
}

/// A whole read of a group: what reads it, its members read, and the edges it became.
struct Whole {
    reader: String,
    members: BTreeSet<String>,
    edges: Vec<usize>,
    makers: BTreeSet<String>,
    /// The read of the group holding this one it comes from: the group, the read.
    within: Option<(usize, usize)>,
}

/// The whole reads of each group of a pipeline.
struct Reads<'g> {
    pipeline: &'g BuiltPipeline,
    per: Vec<Vec<Whole>>,
}

/// A value read: its path within the group, the node making it, the edge it became (none: an
/// output node shows it).
type Leaf = (String, String, Option<usize>);

impl Reads<'_> {
    /// Notes `reader` reading group `g` for `leaves`, and what it so reads of the groups inside.
    fn note(&mut self, g: usize, reader: &str, leaves: &[Leaf], within: Option<(usize, usize)>) {
        let head = |l: &Leaf| l.0.split('.').next().unwrap_or(&l.0).to_string();
        let members: BTreeSet<String> = leaves.iter().map(head).collect();
        self.per[g].push(Whole {
            reader: reader.into(),
            edges: leaves.iter().filter_map(|l| l.2).collect(),
            makers: leaves.iter().map(|l| l.1.clone()).collect(),
            members: members.clone(),
            within,
        });
        let me = (g, self.per[g].len() - 1);
        for (member, from) in self.pipeline.groups[g].members.iter().filter(|(m, _)| members.contains(m)) {
            let Some(inner) = self.pipeline.groups.iter().position(|h| h.name == from.instance) else { continue };
            let inside = |l: &Leaf| Some((l.0.strip_prefix(member.as_str())?.strip_prefix('.')?.to_string(), l.1.clone(), l.2));
            self.note(inner, reader, &leaves.iter().filter_map(inside).collect::<Vec<_>>(), Some(me));
        }
    }

    /// The members of group `g` read together, in the order it states them.
    fn together(&self, g: usize) -> Vec<&(String, End)> {
        let read = |m: &str| self.per[g].iter().any(|r| r.members.len() > 1 && r.members.contains(m));
        self.pipeline.groups[g].members.iter().filter(|(m, _)| read(m)).collect()
    }

    /// What makes member `from` of a group: a node, or for a group its joining section, or the one
    /// node making what is read of it (several where they are never read together).
    fn makers(&self, from: &End) -> BTreeSet<String> {
        let Some(h) = self.pipeline.groups.iter().position(|h| h.name == from.instance) else { return [from.instance.clone()].into() };
        match self.joins(h) {
            true => [name(&from.instance)].into(),
            false => {
                let read = |m: &str| self.per[h].iter().any(|r| r.members.contains(m));
                let inner = &self.pipeline.groups[h].members;
                inner.iter().filter(|(m, _)| read(m)).flat_map(|(_, from)| self.makers(from)).collect()
            }
        }
    }

    /// Whether the members of group `g` read together are made by more than one.
    fn joins(&self, g: usize) -> bool {
        self.together(g).iter().flat_map(|(_, from)| self.makers(from)).collect::<BTreeSet<_>>().len() > 1
    }
}

/// The name of the joining section of group `group`: no name of a pipeline's, which are words.
fn name(group: &str) -> String {
    format!("join of {group}")
}

/// The joining sections of `pipeline`, given it as traced ([`crate::members::traced`]: `traced`,
/// per edge of it the edge of `pipeline` it is made from), in the order `pipeline` states their
/// groups.
pub(crate) fn joins(pipeline: &BuiltPipeline, traced: &BuiltPipeline, of: &[usize]) -> Vec<Joined> {
    if pipeline.groups.is_empty() {
        return vec![];
    }
    let pipeline = &*direct(pipeline);
    let at = |end: &End| pipeline.groups.iter().position(|g| g.name == end.instance);
    let mut reads = Reads { pipeline, per: pipeline.groups.iter().map(|_| vec![]).collect() };
    for (k, e) in pipeline.edges.iter().enumerate() {
        let Some(g) = at(&e.from) else { continue };
        let became = traced.edges.iter().enumerate().filter(|(i, _)| of[*i] == k);
        let leaves: Vec<Leaf> = became
            .filter_map(|(i, t)| Some((t.to.port.strip_prefix(&e.to.port)?.strip_prefix('.')?.into(), t.from.instance.clone(), Some(i))))
            .collect();
        reads.note(g, &e.to.to_string(), &leaves, None);
    }
    for (name, end) in &pipeline.outputs {
        let Some(g) = at(end) else { continue };
        let leaf = |(n, t): &(String, End)| Some((n.strip_prefix(name.as_str())?.strip_prefix('.')?.into(), t.instance.clone(), None));
        reads.note(g, name, &traced.outputs.iter().filter_map(leaf).collect::<Vec<_>>(), None);
    }
    let made = (0..pipeline.groups.len()).filter(|&g| reads.joins(g)).map(|g| {
        let spec = &pipeline.groups[g];
        let whole: Vec<&Whole> = reads.per[g].iter().filter(|r| r.members.len() > 1).collect();
        // A read by way of a group holding this one is that group's joining section's, where it
        // has one and the read is of what it joins.
        let reader = |r: &&Whole| {
            let mut at = r.within;
            while let Some((h, i)) = at {
                let outer = &reads.per[h][i];
                if outer.members.len() > 1 && reads.joins(h) {
                    return name(&pipeline.groups[h].name);
                }
                at = outer.within;
            }
            r.reader.clone()
        };
        let mut readers: Vec<String> = vec![];
        for r in whole.iter().map(reader) {
            if !readers.contains(&r) {
                readers.push(r);
            }
        }
        let given = |from: &End| match at(from).filter(|&h| reads.joins(h)) {
            Some(_) => name(&from.instance),
            None => from.to_string(),
        };
        let members = reads.together(g).into_iter().map(|(m, from)| (m.clone(), given(from))).collect();
        Joined {
            join: Join { name: name(&spec.name), ty: spec.ty.clone(), members, readers },
            makers: whole.iter().flat_map(|r| r.makers.iter().cloned()).collect(),
            reads: whole.iter().map(|r| r.edges.clone()).collect(),
        }
    });
    made.collect()
}
