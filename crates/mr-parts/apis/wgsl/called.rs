//! What a component's WGSL calls and gives over its edges, held to what their types declare
//! ([`EdgeFn`]) before any shader is made: each `$PORT.NAME` names an input and a function of its
//! type, each `fn $self.PORT.NAME` an output and a function of its type with the arguments and the
//! result declared, and nothing that gives a closure, nor a helper it calls, names a function
//! called one at a time ([`Called::Plain`]). The code is read whole, whatever its lines choose
//! ([`mr_core::chosen`]), so a mistake in a part no program has built yet is found too.
use mr_core::{Called, Component, EdgeFn, Passed, Port};

use super::{API, extension};

/// The words that stand before `.NAME` and are no input (module doc of the API).
const HEADS: [&str; 14] = ["self", "bind", "boxes", "corners", "len", "knob", "type", "as", "bound", "emit", "scatter", "put", "any", "count"];

/// A function the code defines: the names of `$self.A.B` (else none), what stands between its
/// parentheses, its result and its body.
struct Defined<'a> {
    path: Vec<&'a str>,
    params: &'a str,
    gives: &'a str,
    body: &'a str,
}

/// A function named over an edge: the port's name as written, its type and the function.
struct Named {
    at: String,
    port: Port,
    name: String,
}

/// Why `c`'s WGSL calls or gives over its edges what their types do not declare, if it does.
pub(super) fn misfit(c: &Component) -> Option<String> {
    let src = read(c.code(API)?);
    let defined = functions(&src);
    paths(&src).filter(|p| !HEADS.contains(&p[0])).find_map(|p| unknown(c, &p))
        .or_else(|| defined.iter().find_map(|f| misgiven(c, f)))
        .or_else(|| defined.iter().find_map(|f| plain_within(c, &defined, f)))
}

/// `src` as it is read here: without its comments and the lines choosing among its others, a
/// repeated line's `#` as its first member.
fn read(src: &str) -> String {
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
fn functions(src: &str) -> Vec<Defined<'_>> {
    let mut all = vec![];
    let mut rest = src;
    while let Some(i) = rest.find("fn ") {
        let starts = !rest[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        rest = &rest[i + 3..];
        if !starts {
            continue;
        }
        let name = rest.trim_start();
        let path = name.strip_prefix("$self.").map(path).unwrap_or_default();
        let Some((params, after)) = rest.find('(').and_then(|i| enclosed(&rest[i..], ['(', ')'])) else { break };
        let Some(opens) = after.find('{') else { break };
        let Some((body, after)) = enclosed(&after[opens..], ['{', '}']).map(|(b, a)| ((&after[..opens], b), a)) else { break };
        all.push(Defined { path, params, gives: body.0.trim().trim_start_matches("->"), body: body.1 });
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
fn port_at<'p>(ports: &[Port], path: &[&'p str]) -> Option<(Port, Vec<&'p str>)> {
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
fn named(ports: &[Port], path: &[&str]) -> Option<Named> {
    let (port, rest) = port_at(ports, path)?;
    Some(Named { at: path[..path.len() - rest.len()].join("."), port, name: rest.first()?.to_string() })
}

impl Named {
    /// What its type declares of it; an optional function stating none of its own is known by its
    /// name alone, as an optional one's own type is (a cursor's).
    fn declared(&self) -> Result<Option<&EdgeFn>, String> {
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
fn unknown(c: &Component, path: &[&str]) -> Option<String> {
    let said = path.join(".");
    match named(&c.inputs, path) {
        None if port_at(&c.inputs, path).is_some() => Some(format!("its WGSL names `${said}`, an input and no function of it")),
        None => Some(format!("its WGSL calls `${said}`, and it has no input `{}`", path[0])),
        Some(n) => n.declared().err().map(|why| format!("its WGSL calls `${said}`, and {why}")),
    }
}

/// `t` as types are compared: no spaces, the short names of vectors written out.
fn compared(t: &str) -> String {
    let t: String = t.split_whitespace().collect();
    ["2", "3", "4"].iter().fold(t, |t, n| {
        [("f", "f32"), ("i", "i32"), ("u", "u32")].iter().fold(t, |t, (s, l)| t.replace(&format!("vec{n}{s}"), &format!("vec{n}<{l}>")))
    })
}

/// What `p` is called in the code of a provider giving it on its output `at`.
fn in_wgsl(p: &Passed, at: &str) -> Option<String> {
    match p {
        Passed::Of(name) => extension::PASSED.iter().find(|p| p.0 == *name).map(|p| p.1.to_string()),
        Passed::Own(names) => names.iter().find(|t| t.api == API).map(|t| t.name.to_string()),
        Passed::Element => Some(format!("$type.{at}")),
        Passed::Cursor => Some(format!("ptr<function, $self.{at}.cursor>")),
    }
}

/// Why `f`, where it is given on an output, is not what that output's type declares.
fn misgiven(c: &Component, f: &Defined) -> Option<String> {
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

/// Why `f`, where it gives a closure, or a helper it calls names a function called one at a time,
/// if so: its caller calls it as often as it likes, also at once.
fn plain_within(c: &Component, defined: &[Defined], f: &Defined) -> Option<String> {
    let is = |ports: &[Port], path: &[&str], form: Called| {
        named(ports, path).is_some_and(|n| n.declared().is_ok_and(|f| f.is_some_and(|f| f.form == form)))
    };
    if !is(&c.outputs, &f.path, Called::Closure) {
        return None;
    }
    let (mut todo, mut k) = (vec![f], 0);
    while let Some(&at) = todo.get(k) {
        k += 1;
        for p in paths(at.body) {
            let plain = if p[0] == "self" { is(&c.outputs, &p[1..], Called::Plain) } else { !HEADS.contains(&p[0]) && is(&c.inputs, &p, Called::Plain) };
            if plain {
                let through = if std::ptr::eq(at, f) { String::new() } else { format!(", through `$self.{}`", at.path.join(".")) };
                return Some(format!(
                    "its WGSL calls `${}`, which is called one at a time, inside `$self.{}`{through}, which is called at once: only closures can be called there",
                    p.join("."), f.path.join(".")
                ));
            }
            // A helper is met by its name, `$self.A.B` or `$self.A`, whatever is taken of its result.
            let helper = |d: &&Defined| p[0] == "self" && !d.path.is_empty() && p[1..] == d.path[..] && !todo.iter().any(|t| std::ptr::eq(*t, *d));
            let found: Vec<&Defined> = defined.iter().filter(helper).collect();
            todo.extend(found);
        }
    }
    None
}
