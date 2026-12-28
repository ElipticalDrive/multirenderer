//! What a node's WGSL calls and gives over its edges, held to what their types declare
//! ([`EdgeFn`]) before any shader is made: each `$PORT.NAME` names an input and a function of its
//! type, each `fn $self.PORT.NAME` an output and a function of its type with the arguments and the
//! result declared, and nothing that gives a closure, nor a helper it calls, names a function
//! called one at a time ([`Called::Plain`]), nor writes: no `$put`, `$emit` or `$scatter`, no atomic
//! but the one that loads, and no store to the node instance's state ([`super::alone`]). The code
//! is read whole, whatever its lines choose ([`mr_core::chosen`]), so a mistake in a part no
//! pipeline has built yet is found too.
use std::ops::Range;

use mr_core::{Access, Called, Domain, EdgeFn, Node, Passed, Port, Read};

use super::{API, alone, arguments, extension, ident, takes};

/// The words that stand before `.NAME` and are no input (module doc of the API).
const HEADS: [&str; 15] = ["self", "bind", "call", "boxes", "corners", "len", "knob", "type", "as", "bound", "emit", "scatter", "put", "any", "count"];

/// A function the code defines: its name as written, the names of `$self.A.B` (else none), what
/// stands between its parentheses, its result and its body, and where it stands.
pub(super) struct Defined<'a> {
    pub name: &'a str,
    pub path: Vec<&'a str>,
    params: &'a str,
    gives: &'a str,
    body: &'a str,
    pub at: Range<usize>,
}

/// A function named over an edge: the port's name as written, its type and the function.
pub(super) struct Named {
    at: String,
    port: Port,
    name: String,
}

/// Why `c`'s WGSL calls or gives over its edges what their types do not declare, if it does.
pub(super) fn misfit(c: &Node) -> Option<String> {
    let code = c.code(API)?;
    let src = read(code);
    let defined = functions(&src);
    paths(&src).filter(|p| !HEADS.contains(&p[0])).find_map(|p| unknown(c, &p))
        .or_else(|| paths(&src).filter(|p| p[0] == "call").find_map(|p| itemless(c, &p)))
        .or_else(|| defined.iter().find_map(|f| misnamed(c, &defined, f)))
        .or_else(|| defined.iter().find_map(|f| misgiven(c, f)))
        .or_else(|| defined.iter().find_map(|f| plain_within(c, &defined, f)))
        .or_else(|| defined.iter().find_map(|f| written_within(c, &defined, f)))
        .or_else(|| alone::misfit(c, code))
}

/// `src` as it is read here: without its comments and the lines choosing among its others, a
/// repeated line's `#` as its first member.
pub(super) fn read(src: &str) -> String {
    let choice = |l: &str| ["$if ", "$else", "$end", "$with ", "$holds ", "$each "].iter().any(|c| l.trim_start().starts_with(c));
    let lines = src.lines().filter(|l| !choice(l));
    lines.map(|l| l.split("//").next().unwrap_or(l).replace('#', "0") + "\n").collect()
}

/// The names from the start of `s` on, joined by dots.
fn path(s: &str) -> Vec<&str> {
    let end = s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(s.len());
    s[..end].split('.').take_while(|n| !n.is_empty()).collect()
}

/// Every `$A.B..` of `src`, as its names.
fn paths(src: &str) -> impl Iterator<Item = Vec<&str>> {
    src.split('$').skip(1).map(path).filter(|p| !p.is_empty())
}

/// The functions `src` defines.
pub(super) fn functions(src: &str) -> Vec<Defined<'_>> {
    let mut all = vec![];
    let mut rest = src;
    while let Some(i) = rest.find("fn ") {
        let starts = !rest[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        rest = &rest[i + 3..];
        if !starts {
            continue;
        }
        let from = src.len() - rest.len() - 3;
        let name = rest.trim_start();
        let path = name.strip_prefix("$self.").map(path).unwrap_or_default();
        let Some((params, after)) = rest.find('(').and_then(|i| enclosed(&rest[i..], ['(', ')'])) else { break };
        let Some(opens) = after.find('{') else { break };
        let Some((body, after)) = enclosed(&after[opens..], ['{', '}']).map(|(b, a)| ((&after[..opens], b), a)) else { break };
        let name = name.split('(').next().unwrap_or(name).trim_end();
        let at = from..src.len() - after.len();
        all.push(Defined { name, path, params, gives: body.0.trim().trim_start_matches("->"), body: body.1, at });
        rest = after;
    }
    all
}

/// What stands between the bracket `s` starts with and the one closing it, and what follows.
fn enclosed(s: &str, [open, close]: [char; 2]) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        depth += i32::from(c == open) - i32::from(c == close);
        if depth == 0 {
            return Some((&s[1..i], &s[i + 1..]));
        }
    }
    None
}

/// The port among `ports` that `path` starts with (a member of a list, or of a type of members, to
/// any depth), of several the one named longest, and the names after it.
pub(super) fn port_at<'p>(ports: &[Port], path: &[&'p str]) -> Option<(Port, Vec<&'p str>)> {
    let named = |p: &&Port| path.starts_with(&p.name.split('.').collect::<Vec<_>>());
    let port = ports.iter().filter(named).max_by_key(|p| p.name.len())?;
    let mut rest = &path[port.name.split('.').count()..];
    if port.list && rest.first().is_some_and(|n| n.parse::<usize>().is_ok()) {
        rest = &rest[1..];
    }
    let mut port = port.clone();
    while port.has_members()
        && let Some(k) = rest.first().and_then(|n| port.parts.as_ref()?.parts.iter().position(|p| p.name == *n))
    {
        (port, rest) = (port.member(k), &rest[1..]);
    }
    Some((port, rest.to_vec()))
}

/// The function `path` names over an edge of one of `ports`.
pub(super) fn named(ports: &[Port], path: &[&str]) -> Option<Named> {
    let (port, rest) = port_at(ports, path)?;
    Some(Named { at: path[..path.len() - rest.len()].join("."), port, name: rest.first()?.to_string() })
}

impl Named {
    /// What its type declares of it; an optional function stating none of its own is known by its
    /// name alone, as an optional one's own type is (a cursor's).
    pub(super) fn declared(&self) -> Result<Option<&EdgeFn>, String> {
        match self.port.called().find(|f| f.name == self.name) {
            Some(f) => Ok(Some(f)),
            None if self.port.type_fn_named(&self.name).is_some() => Ok(None),
            None => {
                let has = self.port.called().map(|f| format!("`{}`", f.name)).collect::<Vec<_>>().join(", ");
                let has = if has.is_empty() { "none".into() } else { has };
                Err(format!("the type of `{}`, {}, declares no function `{}` (it declares: {has})", self.at, self.port.category_name(), self.name))
            }
        }
    }
}

/// Why `path`, not one of the API's own names, calls nothing that is there.
fn unknown(c: &Node, path: &[&str]) -> Option<String> {
    let said = path.join(".");
    match named(&c.inputs, path) {
        None if port_at(&c.inputs, path).is_some() => Some(format!("its WGSL names `${said}`, an input and no function of it")),
        None => Some(format!("its WGSL calls `${said}`, and it has no input `{}`", path[0])),
        Some(n) => n.declared().err().map(|why| format!("its WGSL calls `${said}`, and {why}")),
    }
}

/// What a call over items asks of itself.
const OF_CALL: &str = "`$call.index`, `$call.count` and `$call.extent` are the item's index, how many items there are and the extent of the grid scattered into first";

/// Why `path`, `$call.NAME`, says nothing: no such name, or no function of `c` runs over items.
fn itemless(c: &Node, path: &[&str]) -> Option<String> {
    let said = path.join(".");
    // Of the extent, one side too: `$call.extent.x`.
    if !matches!(path, ["call", "index" | "count"] | ["call", "extent", ..]) {
        return Some(format!("its WGSL names `${said}`, and {OF_CALL}"));
    }
    let over_items = c.functions.iter().any(|f| matches!(f.domain, Domain::Items { .. }));
    (!over_items).then(|| format!("its WGSL names `${said}`, and no function of it runs over items"))
}

/// Why `f`, where it is the text of a function of `c` over items (one of `defined`: `NAME`, or in
/// the raster form `NAME_cover` and `NAME_at`), takes other parameters than the inputs that reads at
/// its own index, each by its role.
fn misnamed(c: &Node, defined: &[Defined], f: &Defined) -> Option<String> {
    let &[name] = &f.path[..] else { return None };
    let drawn = |of: &str| defined.iter().any(|d| d.path.len() == 1 && d.path[0].strip_suffix("_cover") == Some(of));
    let mut over_items = c.functions.iter().filter(|d| matches!(d.domain, Domain::Items { .. }) && d.apis.contains(&API));
    let (of, at) = over_items.find_map(|d| match drawn(d.name) {
        false => (name == d.name).then_some((d, false)),
        true => match name.strip_prefix(d.name)? {
            "_cover" => Some((d, false)),
            "_at" => Some((d, true)),
            _ => None,
        },
    })?;
    let own = of.reads.iter().filter_map(|r| match *r {
        Read::Input { input, how: Access::AtOwn } => c.inputs.get(input).map(|p| p.name),
        _ => None,
    });
    let own: Vec<&str> = own.collect();
    let params = arguments(f.params);
    let said = own.iter().map(|p| format!("`{}`", ident(p))).chain(at.then(|| "`px`".to_string())).collect::<Vec<_>>().join(", ");
    let other = params.iter().find(|p| !(own.iter().any(|port| takes(p, port)) || at && *p == "px"));
    let left = own.iter().find(|port| !params.iter().any(|p| takes(p, port)));
    let wrong = match (other, left) {
        (Some(other), _) => format!("takes `{other}`"),
        (None, Some(left)) => format!("does not take `{}`", ident(left)),
        (None, None) => return None,
    };
    Some(format!("its WGSL's `$self.{name}` {wrong}: over items it takes the inputs it reads at its own index by their roles ({said}); {OF_CALL}"))
}

/// `t` as types are compared: no spaces, the short names of vectors written out.
fn compared(t: &str) -> String {
    let t: String = t.split_whitespace().collect();
    ["2", "3", "4"].iter().fold(t, |t, n| {
        [("f", "f32"), ("i", "i32"), ("u", "u32")].iter().fold(t, |t, (s, l)| t.replace(&format!("vec{n}{s}"), &format!("vec{n}<{l}>")))
    })
}

/// What `p` is called in the code of a provider giving it on its output `at`.
pub(super) fn in_wgsl(p: &Passed, at: &str) -> Option<String> {
    match p {
        Passed::Of(name) => extension::PASSED.iter().find(|p| p.0 == *name).map(|p| p.1.to_string()),
        Passed::Own(names) => names.iter().find(|t| t.api == API).map(|t| t.name.to_string()),
        Passed::Element => Some(format!("$type.{at}")),
        Passed::Cursor => Some(format!("ptr<function, $self.{at}.cursor>")),
    }
}

/// Why `f`, where it is given on an output, is not what that output's type declares.
fn misgiven(c: &Node, f: &Defined) -> Option<String> {
    if f.path.len() < 2 {
        return None;
    }
    let said = f.path.join(".");
    let Some(n) = named(&c.outputs, &f.path) else {
        return Some(format!("its WGSL gives `fn $self.{said}`, and it has no output `{}`", f.path[0]));
    };
    let declared = match n.declared() {
        Err(why) => return Some(format!("its WGSL gives `fn $self.{said}`, and {why}")),
        Ok(None) => return None,
        Ok(Some(declared)) => declared,
    };
    let Some(takes) = declared.takes.iter().map(|(name, p)| Some((*name, in_wgsl(p, &n.at)?))).collect::<Option<Vec<_>>>() else {
        return Some(format!("its WGSL gives `fn $self.{said}`, and what its type declares it takes has no name in WGSL"));
    };
    let Some(gives) = in_wgsl(&declared.gives, &n.at) else {
        return Some(format!("its WGSL gives `fn $self.{said}`, and what its type declares it answers with has no name in WGSL"));
    };
    let types = parameters(f.params);
    let alike = types.len() == takes.len() && types.iter().zip(&takes).all(|(a, (_, b))| compared(a) == compared(b));
    (!alike || compared(f.gives) != compared(&gives)).then(|| {
        let takes = takes.iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join(", ");
        format!("its WGSL gives `fn $self.{said}({}) -> {}`, and the type of `{}`, {}, declares `({takes}) -> {gives}`", f.params.trim(), f.gives.trim(), n.at, n.port.category_name())
    })
}

/// The types of the parameters `params`, in order.
fn parameters(params: &str) -> Vec<&str> {
    let (mut depth, mut from, mut all) = (0, 0, vec![]);
    for (i, c) in params.char_indices() {
        depth += i32::from("<(".contains(c)) - i32::from(">)".contains(c));
        if c == ',' && depth == 0 {
            all.push(&params[from..i]);
            from = i + 1;
        }
    }
    all.push(&params[from..]);
    all.into_iter().filter_map(|p| Some(p.split_once(':')?.1.trim())).collect()
}

/// Whether `f` gives a closure on an output of `c`: others call it as often as they like, also at
/// once. (An optional function its type says no form of is one: only [`Called::Plain`] is not.)
pub(super) fn called_at_once(c: &Node, f: &Defined) -> bool {
    f.path.len() > 1 && named(&c.outputs, &f.path).is_some_and(|n| n.declared().is_ok_and(|d| d.is_none_or(|d| d.form == Called::Closure)))
}

/// `f` and every function of `defined` it calls, itself or through others, each once.
pub(super) fn reached<'d, 'a>(defined: &'d [Defined<'a>], f: &'d Defined<'a>) -> Vec<&'d Defined<'a>> {
    let (mut all, mut k) = (vec![f], 0);
    while let Some(&at) = all.get(k) {
        k += 1;
        // A helper is met by its name, `$self.A.B` or `$self.A`, whatever is taken of its result, or
        // as a word where it is written without `$self`.
        let calls = |d: &Defined| match d.path.is_empty() {
            true => at.body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == d.name),
            false => paths(at.body).any(|p| p[0] == "self" && p[1..] == d.path[..]),
        };
        let found: Vec<&Defined> = defined.iter().filter(|d| !all.iter().any(|t| std::ptr::eq(*t, *d)) && calls(d)).collect();
        all.extend(found);
    }
    all
}

/// Where, inside the function named `f`, the function named `at` stands: in itself, or through it.
fn inside(at: &str, f: &str) -> String {
    let through = if at == f { String::new() } else { format!(", through `{at}`") };
    format!("inside `{f}`{through}, which is called at once")
}

/// Why `f`, where it gives a closure, or a helper it calls names a function called one at a time,
/// if so: its caller calls it as often as it likes, also at once.
fn plain_within(c: &Node, defined: &[Defined], f: &Defined) -> Option<String> {
    let plain = |ports: &[Port], path: &[&str]| {
        named(ports, path).is_some_and(|n| n.declared().is_ok_and(|f| f.is_some_and(|f| f.form == Called::Plain)))
    };
    let is = |p: &Vec<&str>| if p[0] == "self" { plain(&c.outputs, &p[1..]) } else { !HEADS.contains(&p[0]) && plain(&c.inputs, p) };
    let within = if called_at_once(c, f) { reached(defined, f) } else { vec![] };
    within.into_iter().find_map(|at| {
        let p = paths(at.body).find(is)?;
        Some(format!("its WGSL calls `${}`, which is called one at a time, {}: only closures can be called there", p.join("."), inside(at.name, f.name)))
    })
}

/// Why `f`, where it gives a closure, or a helper it calls writes what its text alone shows, if so:
/// by `$put`, `$emit`, `$scatter` or an atomic.
fn written_within(c: &Node, defined: &[Defined], f: &Defined) -> Option<String> {
    let within = if called_at_once(c, f) { reached(defined, f) } else { vec![] };
    within.into_iter().find_map(|at| {
        let by_name = paths(at.body).find(|p| ["put", "emit", "scatter"].contains(&p[0])).map(|p| format!("`${}`", p.join(".")));
        Some(writes(&by_name.or_else(|| atomic(at.body))?, at.name, f.name))
    })
}

/// The refusal of `f`, which gives a closure, writing `what` in `at`, itself or a helper it calls.
pub(super) fn writes(what: &str, at: &str, f: &str) -> String {
    format!("its WGSL writes {what} {}: a function others call only reads", inside(at, f))
}

/// What `body` writes by an atomic, and by which, if it does; one that loads writes nothing.
fn atomic(body: &str) -> Option<String> {
    body.match_indices("atomic").find_map(|(i, _)| {
        let starts = !body[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        let rest = &body[i..];
        let name = &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?];
        let args = rest[name.len()..].trim_start();
        let (args, _) = enclosed(args.starts_with('(').then_some(args)?, ['(', ')'])?;
        let to = args.trim_start_matches(['&', ' ', '(']).split(['[', ',', ')']).next()?.trim();
        (starts && name != "atomicLoad").then(|| format!("`{to}` by `{name}`"))
    })
}
