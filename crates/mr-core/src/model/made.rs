//! A library's declarations, each made once ([`Made`]), with what each node is to the checks by what
//! its node type's fields say ([`means`]).
use std::sync::Arc;

use crate::{EdgeOf, Library, Meaning, MetaField, Node, NodeType, Port};

/// The library's declarations, each made once ([`Library::made`]).
pub struct Made {
    /// The identity of the library they were made from ([`Library::identity`]).
    identity: u64,
    /// The node types by name.
    pub types: Vec<(&'static str, NodeType)>,
    /// The nodes in the library's order.
    pub parts: Vec<MadeNode>,
    /// A port of each edge type, each type once: those the library's edge types declare
    /// ([`Library::edges`]) and their members, to any depth, whether or not a node carries
    /// them; then those only its nodes carry ([`Made::undeclared`]). Every walk over edge
    /// types goes over this list.
    pub edges: Vec<Port>,
    /// How many of [`Made::edges`] are declared: the first of them.
    declared: usize,
    /// The stored ones among them, found once when first asked
    /// ([`crate::input::stored_types`]).
    pub(crate) stored: std::sync::OnceLock<Vec<(String, crate::Port)>>,
}

/// A node of the library: its name, declaration, node type (an index into
/// [`Made::types`]) and meaning ([`crate::meta::meaning`]).
pub struct MadeNode {
    /// Its name in the library.
    pub name: &'static str,
    /// Its declaration.
    pub node: Node,
    /// Its node type: an index into [`Made::types`].
    pub ty: Option<usize>,
    /// What it is to the checks.
    pub meaning: Option<Meaning>,
}

impl Made {
    /// The index into [`Made::types`] of `c`'s node type.
    pub(crate) fn type_at(&self, c: &Node) -> Option<usize> {
        c.is.and_then(|is| self.types.iter().position(|(_, t)| t.is == Some(is)))
    }

    /// The name of `p`'s node type.
    pub fn type_name(&self, p: &MadeNode) -> Option<&'static str> {
        p.ty.map(|t| self.types[t].0)
    }

    /// The name the user sees for edge type `e`: the category its ports declare
    /// ([`crate::Port::category_name`]); a type the library has not by its Rust type's name,
    /// paths cut.
    pub fn edge_named(&self, e: &EdgeOf) -> String {
        self.edges.iter().find(|p| p.typed() == e.ty).map_or_else(|| shortened(e.ty_name), crate::Port::category_name)
    }

    /// Every port the nodes state.
    pub fn ports(&self) -> impl Iterator<Item = &Port> {
        self.parts.iter().flat_map(|p| p.node.inputs.iter().chain(&p.node.outputs))
    }

    /// A port of each edge type the library's edge types declare, their members among them.
    pub(crate) fn declared(&self) -> &[Port] {
        &self.edges[..self.declared]
    }

    /// A port of each edge type a node carries and no edge type of the library declares: a
    /// pipeline's own.
    pub fn undeclared(&self) -> &[Port] {
        &self.edges[self.declared..]
    }

    /// The nodes of node type `ty`, in the library's order.
    pub fn of_type<'a>(&'a self, ty: &'a str) -> impl Iterator<Item = &'a MadeNode> + 'a {
        self.parts.iter().filter(move |p| self.type_name(p) == Some(ty))
    }

    /// The inputs of the role named `role` the nodes of node type `ty` have.
    pub(crate) fn inputs_of<'a>(&'a self, ty: &'a str, role: &'a str) -> impl Iterator<Item = &'a Port> + 'a {
        self.of_type(ty).flat_map(|p| &p.node.inputs).filter(move |p| p.name == role)
    }

    /// The node `name`.
    pub fn part(&self, name: &str) -> Option<&MadeNode> {
        self.parts.iter().find(|p| p.name == name)
    }
}

impl Library {
    /// The library's entry of node `name`: the name as listed and the function making it.
    pub fn listed(&self, name: &str) -> Option<&(&'static str, crate::MakeNode)> {
        self.nodes().iter().find(|(n, _)| *n == name)
    }

    /// Every node and node type of the library made once, with each node's type and
    /// meaning: kept while the library keeps its identity, made anew when it changes. A
    /// node's function gives the same declaration each time while it is listed under the
    /// same name.
    pub fn made(&self) -> Arc<Made> {
        let identity = self.identity();
        let lock = || self.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = lock().as_ref().filter(|m| m.identity == identity) {
            return m.clone();
        }
        let types: Vec<(&'static str, NodeType)> =
            self.types().iter().map(|(n, f)| (*n, f())).collect();
        let mut made = Made { identity, types, parts: vec![], edges: vec![], declared: 0, stored: Default::default() };
        made.parts = self
            .nodes()
            .iter()
            .map(|(name, f)| {
                let node = self.declaration(name, f);
                let ty = made.type_at(&node);
                let meaning = ty.and_then(|t| means(&made.types[t].1, &node).ok().flatten());
                MadeNode { name, node, ty, meaning }
            })
            .collect();
        let mut edges = vec![];
        self.edges().iter().flat_map(|e| &e.1).for_each(|p| with_members(p, &mut edges));
        made.declared = edges.len();
        made.ports().for_each(|p| with_members(p, &mut edges));
        made.edges = edges;
        let made = Arc::new(made);
        *lock() = Some(made.clone());
        made
    }
}

/// The meaning `meta` carries under `t`'s fields, or why it does not fit the fields: every field of
/// the fields stated once with a value it allows, or not stated where the field has a default
/// (which it is then given) or values carrying meanings (whoever states none is none of these), no
/// other field, at most one value carrying a meaning. A subtype field ([`MetaField::subtype`])
/// lists no values and has no default: any value fits the fields, and a reference states one. That
/// a node is compared is no value of a form ([`means`]).
pub fn fit(t: &NodeType, meta: &[(&'static str, &'static str)]) -> Result<Option<Meaning>, String> {
    if let Some(f) = t.fields.iter().find(|f| f.subtype && (!f.values.is_empty() || f.default.is_some())) {
        let field = f.name;
        return Err(format!("its type's field `{field}` is a subtype, whose values are those its references declare, yet it lists values or a default of its own"));
    }
    let compared = |f: &&MetaField| f.values.iter().any(|v| v.meaning == Some(Meaning::Compared));
    if let Some(f) = t.fields.iter().find(compared) {
        return Err(format!("its type's field `{}` has a value saying that a node is compared, which one says by naming its reference", f.name));
    }
    let unallowed = |f: &MetaField| f.default.filter(|d| !f.values.iter().any(|v| v.name == *d));
    if let Some((f, d)) = t.fields.iter().find_map(|f| unallowed(f).map(|d| (f, d))) {
        let allowed: Vec<&str> = f.values.iter().map(|v| v.name).collect();
        let field = f.name;
        let allowed = list(&allowed);
        return Err(format!("its type's field `{field}` defaults to `{d}`, a value it does not allow (it allows: {allowed})"));
    }
    let mut meaning = None;
    let unstated = t.fields.iter().filter(|f| !meta.iter().any(|(g, _)| *g == f.name));
    let given = unstated.filter_map(|f| Some((f.name, f.default?)));
    let meta: Vec<(&str, &str)> = meta.iter().copied().chain(given).collect();
    for (field, value) in &meta {
        let Some(f) = t.fields.iter().find(|f| f.name == *field) else {
            let known: Vec<&str> = t.fields.iter().map(|f| f.name).collect();
            return Err(format!("its type has no field `{field}` (its fields: {})", list(&known)));
        };
        if meta.iter().filter(|(g, _)| g == field).count() > 1 {
            return Err(format!("it states field `{field}` more than once"));
        }
        if f.subtype {
            continue;
        }
        let Some(v) = f.values.iter().find(|v| v.name == *value) else {
            let allowed: Vec<&str> = f.values.iter().map(|v| v.name).collect();
            return Err(format!("field `{field}` allows no value `{value}` (it allows: {})", list(&allowed)));
        };
        if let Some(m) = v.meaning {
            if meaning.is_some() {
                return Err("more than one of its values carries a meaning to the checks".into());
            }
            meaning = Some(m);
        }
    }
    let required = |f: &MetaField| if f.subtype { meaning == Some(Meaning::Reference) } else { !carries_meaning(f) };
    if let Some(f) = t.fields.iter().find(|f| required(f) && !meta.iter().any(|(g, _)| *g == f.name)) {
        return Err(format!("it states no value of field `{}`", f.name));
    }
    Ok(meaning)
}

/// What node `c` of node type `t` is to the checks, or why what it states does not fit the
/// type's fields ([`fit`]): the meaning its metadata carries; compared, where it names the
/// reference it is tested by ([`Node::tested`]), or states nothing and is a source whose type
/// declares what checks it ([`NodeType::checked_by`]); else none: it is unchecked.
pub fn means(t: &NodeType, c: &Node) -> Result<Option<Meaning>, String> {
    let stated = fit(t, c.meta)?;
    let states = |of: fn(&MetaField) -> bool| c.meta.iter().find(|(f, _)| t.fields.iter().any(|g| g.name == *f && of(g)));
    match (stated, c.tested) {
        (Some(_), Some(r)) => {
            let (field, value) = states(carries_meaning).copied().unwrap_or_default();
            Err(format!("it states `{field}` `{value}` and names the reference `{r}`: it is the one or compared with the other"))
        }
        (None, Some(r)) => match states(|f| f.subtype) {
            Some((field, value)) => Err(format!("it states `{field}` `{value}` and names the reference `{r}`, which says that of both")),
            None => Ok(Some(Meaning::Compared)),
        },
        (None, None) if states(carries_meaning).is_none() && c.inputs.is_empty() && !t.checked_by.is_empty() => Ok(Some(Meaning::Compared)),
        (stated, None) => Ok(stated),
    }
}

/// Whether a value of `f` carries a meaning to the checks.
pub(crate) fn carries_meaning(f: &MetaField) -> bool {
    f.values.iter().any(|v| v.meaning.is_some())
}

fn list(names: &[&str]) -> String {
    if names.is_empty() { "none".into() } else { names.join(", ") }
}

/// Adds to `types` a port of `port`'s type and of each of its members', to any depth, each type
/// once.
pub(crate) fn with_members(port: &Port, types: &mut Vec<Port>) {
    if types.iter().any(|p| p.ty == port.ty) {
        return;
    }
    types.push(port.clone());
    if let Some(parts) = port.parts.as_ref().filter(|p| p.members) {
        (0..parts.parts.len()).for_each(|k| with_members(&port.member(k), types));
    }
}

/// The auto traits a type of open functions names, which tell no two apart.
const AUTO: [&str; 5] = ["marker::Send", "marker::Sync", "marker::Unpin", "panic::unwind_safe::UnwindSafe", "panic::unwind_safe::RefUnwindSafe"];

/// `ty_name` without auto traits and spaces (but after `dyn`), each path cut to its last
/// segment: the name of a type no category is declared of.
pub(crate) fn shortened(ty_name: &str) -> String {
    let mut name = ty_name.to_string();
    for auto in AUTO {
        name = name.replace(&format!(" + core::{auto}"), "");
    }
    let mut out = String::new();
    let mut path = String::new();
    let last = |p: &str| p.rsplit("::").next().unwrap_or_default().to_string();
    for c in name.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            path.push(c);
        } else {
            out.push_str(&last(&path));
            if c != ' ' || path == "dyn" {
                out.push(c);
            }
            path.clear();
        }
    }
    out + &last(&path)
}
