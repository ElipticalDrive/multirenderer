//! That the functions of a component's WGSL others call only read ([`misfit`]): they and the helpers
//! they call are stitched alone, the state they bind declared `read`, and naga's validation refuses
//! a store. What they call over the component's own inputs is stood in for by the signatures the
//! edge types declare ([`mr_core::EdgeFn`]), so no pipeline is needed. Every line is read: once with
//! every choice of the text left, once with every one taken, and once per branch, taken with those
//! it stands in, so the modules grow with the branches and not with the ways to combine them.
use std::collections::{BTreeMap, HashSet};
use std::sync::{LazyLock, Mutex};

use mr_core::{Component, Passed, Port};
use naga::valid::{Capabilities, FunctionError, ValidationError, ValidationFlags, Validator};
use naga::{Expression, Function, Handle, Module};

use super::called::{Defined, called_at_once, functions, in_wgsl, named, port_at, reached, read, writes};
use super::{API, PRELUDE, gpu, ident};

/// The modules found to store nothing: a node is held to this each time a pipeline with it is
/// compiled, and its text is the same.
static SOUND: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Why a function of `c` others call, or a helper it calls, stores to what `c`'s code `code`
/// binds, if one does; or why those functions make no module, so that nobody can tell.
pub(super) fn misfit(c: &Component, code: &str) -> Option<String> {
    // Without a binding declared so there is nothing to store to.
    if !code.contains("read_write") {
        return None;
    }
    ways(code).iter().find_map(|way| {
        let made = Stitched::of(c, code, way);
        let wrong = |why: String| Some(format!("the functions of its WGSL that others call cannot be read alone{}: {why}", way.said()));
        match made {
            Err(why) => wrong(why),
            Ok(Some(s)) if !SOUND.lock().unwrap().contains(&s.src) => match s.judged() {
                Ok(()) => {
                    SOUND.lock().unwrap().insert(s.src);
                    None
                }
                Err(Refused::Stores { function, to }) => Some(s.said(&function, &to)),
                Err(Refused::Other(why)) => wrong(why),
            },
            Ok(_) => None,
        }
    })
}

/// One way through the lines of a text that choose: what each says, by the line as written (a
/// repeated block's `#` its member's number), and what every other one says.
#[derive(Default)]
struct Way {
    set: Vec<(String, bool)>,
    rest: bool,
    /// Every choice of the text.
    all: Vec<String>,
}

/// The members a list is given ([`mr_core::Port::list`](fn@mr_core::Port::list)).
const MEMBERS: [usize; 2] = [0, 1];

/// The ways through `code` that read each of its lines at least once.
fn ways(code: &str) -> Vec<Way> {
    // Per open block its choice (none: a repeated one) and whether it is taken.
    let mut open: Vec<Option<(&str, bool)>> = vec![];
    let (mut branches, mut all) = (vec![], vec![]);
    let each = |line: &str| MEMBERS.map(|k| line.replace('#', &k.to_string()));
    for t in code.lines().map(str::trim) {
        if t.starts_with("$each ") {
            open.push(None);
            continue;
        } else if ["$if ", "$with ", "$holds "].iter().any(|c| t.starts_with(c)) {
            open.push(Some((t, true)));
            all.extend(each(t));
        } else if t == "$else" {
            if let Some(Some(last)) = open.last_mut() {
                last.1 = false;
            }
        } else {
            if t == "$end" {
                open.pop();
            }
            continue;
        }
        branches.push(open.iter().flatten().flat_map(|&(line, taken)| each(line).map(|l| (l, taken))).collect());
    }
    let way = |set, rest| Way { set, rest, all: all.clone() };
    [way(vec![], false), way(vec![], true)].into_iter().chain(branches.into_iter().map(|set| way(set, false))).collect()
}

impl Way {
    /// Whether the choice `line` is taken.
    fn takes(&self, line: &str) -> bool {
        self.set.iter().find(|s| s.0 == line).map_or(self.rest, |s| s.1)
    }
    /// The choices taken, for a refusal.
    fn said(&self) -> String {
        let taken: Vec<String> = self.all.iter().filter(|l| self.takes(l)).map(|l| format!("`{l}`")).collect();
        if taken.is_empty() { String::new() } else { format!(" with {}", taken.join(", ")) }
    }
    /// `p` holding the parts this way says it holds, and those they need.
    fn held(&self, p: &Port) -> Port {
        let Some(parts) = &p.parts else { return p.clone() };
        let of = format!("$holds {}.", p.name);
        let taken = self.all.iter().filter(|l| self.takes(l)).filter_map(|l| l.strip_prefix(&of));
        p.holding(parts.closed(parts.bits(taken)))
    }
}

/// The functions of a component others call, with what they call, as one module of text.
struct Stitched {
    src: String,
    /// Per function in it: its name there, its name as written, and the called function that
    /// reaches it.
    names: Vec<(String, String, String)>,
}

/// Why a stitched module is refused.
enum Refused {
    /// Its function `function` stores to `to`, as both are named there.
    Stores { function: String, to: String },
    Other(String),
}

impl Stitched {
    /// `c`'s code `code` read `way`; none where it defines no function others call.
    fn of(c: &Component, code: &str, way: &Way) -> Result<Option<Stitched>, String> {
        let [inputs, outputs] = [&c.inputs, &c.outputs].map(|ports| ports.iter().map(|p| way.held(p)).collect::<Vec<_>>());
        let ports: Vec<Port> = inputs.iter().chain(&outputs).cloned().collect();
        let holds = |port: &str, part: &str| match ports.iter().find(|p| p.name == port).and_then(|p| Some((p, p.parts.as_ref()?))) {
            Some((p, parts)) => parts.bits([part]) & p.held != 0,
            None => way.takes(&format!("$holds {port}.{part}")),
        };
        let own = |name: &str| c.knobs.iter().find(|k| k.name == name);
        let chosen = mr_core::chosen(
            code,
            |port, name| way.takes(&format!("$if {port}.{name}")),
            |feature| way.takes(&format!("$with {feature}")),
            holds,
            |_| MEMBERS.to_vec(),
            // A knob reaching the node from elsewhere: any value reads the same.
            |name| own(name).is_none().then_some(1.0),
        )?;
        let text = read(&chosen).replace("read_write", "read");
        let defined = functions(&text);
        let mut kept: Vec<(&Defined, &Defined)> = vec![];
        for f in defined.iter().filter(|f| called_at_once(c, f)) {
            for at in reached(&defined, f) {
                if !kept.iter().any(|k| std::ptr::eq(k.0, at)) {
                    kept.push((at, f));
                }
            }
        }
        if kept.is_empty() {
            return Ok(None);
        }
        // All that is no function, then those kept.
        let (mut whole, mut from) = (String::new(), 0);
        for d in &defined {
            whole += &text[from..d.at.start];
            from = d.at.end;
        }
        whole += &text[from..];
        for (d, _) in &kept {
            whole = whole + &text[d.at.clone()] + "\n";
        }
        let mut stubs = BTreeMap::new();
        let dotted: Vec<String> = ports.iter().flat_map(|p| under(p).into_iter().map(|u| u.0)).filter(|n| n.contains('.')).collect();
        let dotted: Vec<&str> = dotted.iter().map(String::as_str).collect();
        let whole = gpu::rewrite(&whole, &dotted, |head, name, sub| stood(c, [&inputs, &outputs, &ports], &mut stubs, [head, name], sub))?;
        let mut decls: Vec<&str> = vec![];
        for d in ports.iter().flat_map(under).flat_map(|u| u.1.decls(API)) {
            if !decls.contains(&d) {
                decls.push(d);
            }
        }
        // Ray queries are an extension of WGSL.
        let enable = if whole.contains("acceleration_structure") { "enable wgpu_ray_query;\n" } else { "" };
        let stubs: String = stubs.into_values().collect();
        let names = kept.iter().map(|(d, f)| {
            let there = if d.path.is_empty() { d.name.to_string() } else { format!("n_{}", d.path.join("__")) };
            (there, d.name.to_string(), f.name.to_string())
        });
        Ok(Some(Stitched { src: format!("{enable}{PRELUDE}{}{stubs}\n{whole}", decls.concat()), names: names.collect() }))
    }

    /// Whether it is a module that stores nothing.
    fn judged(&self) -> Result<(), Refused> {
        let module = naga::front::wgsl::parse_str(&self.src).map_err(|e| Refused::Other(e.message().to_string()))?;
        let Err(e) = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module) else { return Ok(()) };
        Err(match e.as_inner() {
            ValidationError::Function { handle, name, source: FunctionError::InvalidStorePointer(at) } => {
                Refused::Stores { function: name.clone(), to: place(&module, &module.functions[*handle], *at) }
            }
            e => Refused::Other(format!("{e:?}")),
        })
    }

    /// The refusal of a store to `to` in `function`.
    fn said(&self, function: &str, to: &str) -> String {
        let (_, at, f) = self.names.iter().find(|n| n.0 == function).expect("a function of the text it was made of");
        let to = to.strip_prefix("n_").map_or(to.to_string(), |n| format!("$self.{n}"));
        writes(&format!("`{to}`"), at, f)
    }
}

/// The name of what the pointer `at` of `f` points into.
fn place(module: &Module, f: &Function, mut at: Handle<Expression>) -> String {
    loop {
        at = match f.expressions[at] {
            Expression::Access { base, .. } | Expression::AccessIndex { base, .. } => base,
            Expression::GlobalVariable(v) => return module.global_variables[v].name.clone().unwrap_or_default(),
            // No storage is reached by a pointer handed on: naga takes no such argument.
            _ => return "what it binds".into(),
        }
    }
}

/// `p`, the members of its list and of its type, to any depth, each by its name in the text.
fn under(p: &Port) -> Vec<(String, Port)> {
    fn parts(name: String, p: &Port, into: &mut Vec<(String, Port)>) {
        if p.has_members() {
            for (k, part) in p.parts.iter().flat_map(|q| q.parts).enumerate() {
                parts(format!("{name}.{}", part.name), &p.member(k), into);
            }
        }
        into.push((name, p.clone()));
    }
    let mut all = vec![];
    parts(p.name.to_string(), p, &mut all);
    if p.list {
        MEMBERS.iter().for_each(|k| parts(format!("{}.{k}", p.name), p, &mut all));
    }
    all
}

/// What `$HEAD.NAME` (`.SUB` after it) stands for in a module of `c` alone, and whether `.SUB` is
/// taken too ([`gpu::rewrite`]); what it calls that is not `c`'s own goes to `stubs`, by its name.
/// `ports`: `c`'s inputs, its outputs and both.
fn stood(
    c: &Component,
    ports: [&[Port]; 3],
    stubs: &mut BTreeMap<String, String>,
    [head, name]: [&str; 2],
    sub: Option<&str>,
) -> Result<(String, bool), String> {
    let [inputs, outputs, ports] = ports;
    let whole = |ports: &[Port], name: &str| port_at(ports, &name.split('.').collect::<Vec<_>>()).filter(|p| p.1.is_empty()).map(|p| p.0);
    let element = |name: &str| {
        let p = whole(ports, name)?;
        p.stored.or(p.element)?.element(API).map(|t| t.name)
    };
    let no = |name: &str| format!("`${head}.{name}`: no port `{name}` with a stored form in WGSL");
    let number = || name.parse::<usize>().map_err(|_| format!("`${head}.{name}` is not a number"));
    Ok(match head {
        "self" => match sub.filter(|_| whole(outputs, name).is_some_and(|p| p.called().next().is_some() || !p.type_fns.is_empty())) {
            Some(sub) => (format!("n_{}__{sub}", ident(name)), true),
            None => (format!("n_{}", ident(name)), false),
        },
        // Each kind of binding numbered apart.
        "bind" => (number()?.to_string(), false),
        "boxes" => ((1000 + number()?).to_string(), false),
        "corners" => ((2000 + number()?).to_string(), false),
        "len" | "count" => ("1u".into(), false),
        "bound" => ("true".into(), false),
        "knob" => (format!("({:?})", c.knobs.iter().find(|k| k.name == name).ok_or(format!("no knob `{name}`"))?.default_value()), false),
        "type" => (element(name).ok_or_else(|| no(name))?.into(), false),
        "as" => {
            let sub = sub.ok_or(format!("`$as.{name}` is not `$as.PORT.FROM`"))?;
            let (to, from) = (element(name).ok_or_else(|| no(name))?, element(sub).ok_or_else(|| no(sub))?);
            let f = if to == from { String::new() } else { format!("{to}_of_{from}") };
            if to != from {
                stubs.insert(f.clone(), format!("fn {f}(v: {from}) -> {to} {{ return {to}(); }}\n"));
            }
            (f, true)
        }
        "any" => {
            let (f, of) = (format!("sys_any_{}", ident(name)), element(name).ok_or_else(|| no(name))?);
            stubs.insert(f.clone(), format!("fn {f}(k: u32) -> {of} {{ return {of}(); }}\n"));
            (f, false)
        }
        "put" | "emit" | "scatter" => return Err(format!("`${head}.{name}` in a function others call")),
        port => {
            let path: Vec<&str> = port.split('.').chain([name]).collect();
            let n = named(inputs, &path).ok_or(format!("`${port}` is no input"))?;
            let cursor = format!("p_{}__cursor", ident(port));
            let f = format!("p_{}__{name}", ident(port));
            let mut there = |p: &Passed| match p {
                Passed::Element => element(port).map(String::from),
                Passed::Cursor => {
                    stubs.insert(cursor.clone(), format!("struct {cursor} {{ at: u32 }}\n"));
                    Some(format!("ptr<function, {cursor}>"))
                }
                p => in_wgsl(p, port),
            };
            match n.declared()? {
                Some(d) => {
                    let unnamed = || format!("`${port}.{name}`: what its type declares of it has no name in WGSL");
                    let takes = d.takes.iter().enumerate().map(|(k, (_, p))| Some(format!("a{k}: {}", there(p)?))).collect::<Option<Vec<_>>>();
                    let (takes, gives) = (takes.ok_or_else(unnamed)?.join(", "), there(&d.gives).ok_or_else(unnamed)?);
                    stubs.insert(f.clone(), format!("fn {f}({takes}) -> {gives} {{ return {gives}(); }}\n"));
                }
                // Known by its name alone, it is a type: the provider's cursor.
                None => {
                    stubs.insert(f.clone(), format!("struct {f} {{ at: u32 }}\n"));
                }
            }
            (f, false)
        }
    })
}
