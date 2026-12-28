//! The nodes laid out in their node type's directory (`nodes/TYPE/`), as the build finds them and
//! reads what their JSON says; shared with a host's build script (`src/host.rs`), whose pipeline's
//! own nodes are laid out so beside its source.
//!
//! A JSON names a node, and its code is the `.rs` of the same stem beside it or the directory of
//! that stem with a `mod.rs`; a `.rs` with no JSON is code the type's nodes share, and `contract.rs`
//! declares the type, as are the `.rs` in its `shared/`, a module of that name each. A node written for
//! one API alone is `STEM-API.rs` with `STEM-API.json`: the name says its API and its stem, by which it is
//! known with its siblings, those of the other APIs beside it, and the code says neither; its module is
//! `STEM_API`. Where a node lies says what it is. The places, the keys, their
//! kinds and the words of every error are `build/layout.json`'s, which `scripts/layout.py` reads
//! too, so it refuses the same without building, in the same words.
//!
//! In a type's `tests/` a JSON names a test procedure: a program testing any node given to it, the
//! `.rs` beside it with `pub fn test(&Tested, &str)`. Each node names one, of its type, which
//! calls those every type shares, at the root of `nodes/`; the build writes a test per node, named
//! after it ([`Read::tested`]). A `.rs` there with no JSON, named as a module of the type is (a node, code
//! they share, the contract), holds that one's unit tests, its module `tests`; any other tests the type
//! as whoever links the library sees it.
//!
//! What checks a type or a node lies beside it, by name ([`code::CHECKING`]), and the nodes made for
//! the checks alone in its `probes/`: the library has none of it, and what links the library to
//! check it has all, without another file listing any ([`checking`]).
//!
//! The facts are written as Rust ([`module`]): beside a node's module `NAME` a function `NAME`
//! giving what its code declares with the JSON's facts put in, a reference by its name.
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use serde_json::{Map, Value};

use super::code;

/// The layout's one list ([`self`]).
static LAYOUT: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("layout.json")).expect("build/layout.json is JSON"));

/// A JSON found: a node's, or a procedure's.
#[derive(Debug)]
pub struct Found {
    /// Its node type; empty for a procedure every type may name.
    pub ty: String,
    /// The directory of the type it lies in (`references`), empty for the type's own.
    pub place: String,
    /// What it is, as its place says ("a node", "a reference", ..).
    pub is: String,
    /// Its module's name; its file's too, but for one written for one API alone.
    pub name: String,
    /// Of one written for one API alone: its stem and that API.
    pub sibling: Option<(String, String)>,
    pub code: PathBuf,
    /// Its path below the root, without the extension.
    pub at: String,
    pub says: Map<String, Value>,
}

/// A node type's directory laid out so.
#[derive(Debug, Default)]
pub struct Type {
    /// The file declaring it; none: it is one of the library's, beside whose nodes these are laid.
    pub contract: Option<PathBuf>,
    /// The modules its nodes share, by name.
    pub shared: Vec<(String, PathBuf)>,
    /// Those of them in its `shared/`, by name.
    pub within: Vec<(String, PathBuf)>,
    /// What its nodes' known answers share, where they do.
    pub known: Option<PathBuf>,
    /// The tests of the type linked with the library (`tests/`), by name: none is of one module's
    /// own, which names those itself.
    pub tests: Vec<(String, PathBuf)>,
}

/// What lies in a library's or a pipeline's directory: the types by name, what their JSONs name,
/// and every error, each naming its file.
#[derive(Debug, Default)]
pub struct Read {
    pub types: BTreeMap<String, Type>,
    /// The APIs there are, the library's among them, by name.
    pub apis: Vec<String>,
    pub found: Vec<Found>,
    pub wrong: Vec<String>,
}

/// The words of the error `what`, each `{NAME}` of `with` put in.
fn said(what: &str, with: &[(&str, &str)]) -> String {
    let words = LAYOUT["says"][what].as_str().unwrap_or_else(|| panic!("build/layout.json says nothing of {what:?}"));
    with.iter().fold(words.to_string(), |s, (name, value)| s.replace(&format!("{{{name}}}"), value))
}

/// The texts of the list `v`.
fn texts(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// The names joined for people; "none" where there is none.
fn joined<S: AsRef<str>>(names: &[S]) -> String {
    let all: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    if all.is_empty() { "none".into() } else { all.join(", ") }
}

/// What lies at `place` of a node type (its own directory: empty), as the layout says; none: nothing may.
fn lies(place: &str) -> Option<&'static str> {
    LAYOUT["places"][if place.is_empty() { "nodes/T".into() } else { format!("nodes/T/{place}") }].as_str()
}

/// Whether `v` is of the kind `kind`, of those that are no thing with keys of its own.
fn fits(v: &Value, kind: &str) -> bool {
    let by_name = |of: fn(&Value) -> bool| v.as_object().is_some_and(|o| !o.is_empty() && o.values().all(of));
    match kind {
        "a text" | "a path" | "a shared module" => v.as_str().is_some_and(|t| !t.is_empty()),
        "a path or null" => v.is_null() || fits(v, "a path"),
        "a whole number" => v.is_u64(),
        "a number" => v.is_number(),
        "true" => *v == Value::Bool(true),
        "texts by name" => by_name(|v| fits(v, "a text")),
        "whole numbers by device" => by_name(Value::is_u64),
        _ => panic!("build/layout.json: no kind {kind:?}"),
    }
}

/// What is wrong with the keys of `says`, a thing of the kind `of`, into `wrong`; what leads
/// somewhere ("leads to"), by its key and path, into `led`.
fn keys(says: &Map<String, Value>, of: &str, wrong: &mut Vec<String>, led: &mut Vec<(String, String)>) {
    let stated = texts(&LAYOUT["keys"][of]).into_iter().map(|k| k.split_once(": ").expect("KEY: KIND"));
    let known: Vec<(&str, bool, &str)> = stated.map(|(k, kind)| (k.trim_end_matches('?'), !k.ends_with('?'), kind)).collect();
    let mut unknown: Vec<&String> = says.keys().filter(|k| !known.iter().any(|(n, ..)| n == *k)).collect();
    unknown.sort();
    let all = joined(&known.iter().map(|k| k.0).collect::<Vec<_>>());
    wrong.extend(unknown.iter().map(|k| said("unknown", &[("key", k), ("of", of), ("all", &all)])));
    for &(key, needed, kind) in &known {
        let Some(v) = says.get(key) else {
            if needed {
                let what = if kind.ends_with("or null") { "unsaid" } else { "missing" };
                wrong.push(said(what, &[("key", key), ("of", of)]));
            }
            continue;
        };
        let not = said("kind", &[("key", key), ("kind", kind)]);
        let (each, inner) = match kind.strip_prefix("a list of ") {
            Some(inner) => (v.as_array().map(|a| a.iter().collect()), inner),
            None => (Some(vec![v]), kind),
        };
        if kind == "one of" {
            let all = texts(&LAYOUT["one of"][key]);
            if !v.as_str().is_some_and(|t| all.contains(&t)) {
                wrong.push(said("one of", &[("key", key), ("all", &joined(&all))]));
            }
        } else if LAYOUT["keys"].get(inner).is_some() {
            match each.and_then(|all: Vec<&Value>| all.into_iter().map(Value::as_object).collect::<Option<Vec<_>>>()) {
                Some(all) => all.into_iter().for_each(|o| keys(o, inner, wrong, led)),
                None => wrong.push(not),
            }
        } else if !fits(v, kind) {
            wrong.push(not);
        } else if kind == "whole numbers by device" {
            let all = texts(&LAYOUT["one of"]["device"]);
            let other = v.as_object().into_iter().flatten().map(|(name, _)| name.as_str()).filter(|name| !all.contains(name));
            wrong.extend(other.map(|name| said("device", &[("key", key), ("name", name), ("all", &joined(&all))])));
        } else if let (Some(path), Some(_)) = (v.as_str(), LAYOUT["leads to"].get(key)) {
            led.push((key.into(), path.into()));
        }
    }
    let either = texts(&LAYOUT["either"][of]);
    if !either.is_empty() && either.iter().filter(|k| says.contains_key(**k)).count() != 1 {
        wrong.push(said("either", &[("of", of), ("all", &joined(&either))]));
    }
    for pair in LAYOUT["together"][of].as_array().into_iter().flatten() {
        let [key, other] = texts(pair)[..] else { panic!("build/layout.json: together: pairs") };
        if says.contains_key(key) && !says.contains_key(other) {
            wrong.push(said("together", &[("key", key), ("other", other)]));
        }
    }
}

/// The JSONs of the node type's directory `dir`: those in it and in each directory of it that is no
/// node's own, each with the name of that directory.
fn jsons(dir: &Path) -> Vec<(String, PathBuf)> {
    let all = code::jsons(dir);
    let place = |j: &Path| j.parent().filter(|p| *p != dir).map_or(String::new(), stem);
    all.into_iter().map(|j| (place(&j), j)).collect()
}

/// The name of the file `path` without its extension.
fn stem(path: &Path) -> String {
    path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into())
}

/// `path`, said in a JSON lying at `at` (a path below the root, without its extension), from the
/// root; none: it leaves the root.
fn from_root(at: &str, path: &str) -> Option<String> {
    let mut names: Vec<&str> = at.split('/').collect();
    names.pop();
    for name in path.split('/') {
        match name {
            ".." => drop(names.pop()?),
            "." | "" => {}
            name => names.push(name),
        }
    }
    Some(names.join("/"))
}

/// The JSON named by its path `at` below a root, of all there may be: its type and what it is.
fn known(at: &str, all: &[&Found]) -> Option<(String, String)> {
    all.iter().find(|f| f.at == at).map(|f| (f.ty.clone(), f.is.clone()))
}

impl Read {
    /// What lies in `root`; beside it, where it is a pipeline's, `library`: the library's own
    /// directory, whose types and references its nodes may be of and name.
    pub fn of(root: &Path, library: Option<&Path>) -> Read {
        let beside = library.map(|l| Read::of(l, None)).unwrap_or_default();
        let mut read = Read { apis: code::names(&root.join("apis"), |p| p.join("mod.rs").is_file()), ..Read::default() };
        read.apis.extend(beside.apis.iter().cloned());
        for ty in code::names(&root.join("nodes"), Path::is_dir) {
            let dir = root.join("nodes").join(&ty);
            let (contract, all) = (dir.join("contract.rs"), jsons(&dir));
            let declares = |of: &Path| Some(of.join("nodes").join(&ty).join("contract.rs")).filter(|f| f.is_file());
            let own = |dir: &Path| {
                let rust = |p: &Path| p.extension().is_some_and(|x| x == "rs") && *p != contract && !p.with_extension("json").is_file();
                code::names(dir, rust).into_iter().map(|f| (stem(Path::new(&f)), dir.join(f))).collect::<Vec<_>>()
            };
            let shared: Vec<_> = own(&dir).into_iter().filter(|(_, f)| !f.file_name().is_some_and(|n| code::test(&n.to_string_lossy()))).collect();
            let within = own(&dir.join("shared"));
            // Of a module's own unit tests, that module's code.
            let module = |name: &str| {
                let node = all.iter().filter(|(place, _)| place != "tests").find(|(_, json)| stem(json) == name).and_then(|(_, json)| code::beside(json));
                let shared = shared.iter().chain(&within).find(|(n, _)| n == name).map(|(_, f)| f.clone());
                node.or(shared).or((stem(&contract) == name).then(|| contract.clone()))
            };
            let (units, tests): (Vec<_>, Vec<_>) = own(&dir.join("tests")).into_iter().partition(|(name, _)| module(name).is_some());
            for (name, _) in &units {
                let text = module(name).and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
                if !text.contains(&format!("tests/{name}.rs\"]")) {
                    read.wrong.push(format!("nodes/{ty}/tests/{name}.rs: {}", said("unrun", &[("name", name)])));
                }
            }
            let known = Some(dir.join("known.rs")).filter(|f| f.is_file());
            let one = Type { contract: declares(root), shared, within, known, tests };
            if one.contract.is_none() && library.and_then(declares).is_none() {
                read.wrong.push(format!("nodes/{ty}: {}", said("undeclared", &[("type", &ty)])));
            }
            read.types.insert(ty.clone(), one);
            for (place, json) in all {
                read.json(&ty, &place, lies(&place), &json);
            }
        }
        let shared = code::names(&root.join("nodes"), |p| p.is_file() && p.extension().is_some_and(|x| x == "json"));
        for json in shared {
            read.json("", "", LAYOUT["places"]["nodes"].as_str(), &root.join("nodes").join(json));
        }
        let every: Vec<&Found> = read.found.iter().chain(&beside.found).collect();
        let mut wrong = vec![];
        for f in &read.found {
            let mut put = |why: String| wrong.push(format!("{}.json: {why}", f.at));
            let node = |o: &Found| o.is != "a procedure";
            let stem = |o: &Found| o.sibling.as_ref().map(|s| s.0.clone());
            let before = || read.found.iter().take_while(|o| o.at != f.at).filter(|o| node(f) && node(o));
            // A stem is known as a node is: no node has its name.
            let named = |o: &&Found| o.name == f.name || stem(o).as_ref() == Some(&f.name) || stem(f).as_ref() == Some(&o.name);
            if let Some(other) = before().find(named) {
                put(said("twice", &[("other", &format!("{}.json", other.at))]));
            }
            if let Some(other) = before().find(|o| stem(f).is_some() && stem(o) == stem(f)) {
                let layout = |f: &Found| f.says.get("layout").map_or("none".to_string(), Value::to_string);
                let other_at = format!("{}.json", other.at);
                if (&other.ty, &other.place) != (&f.ty, &f.place) {
                    put(said("stem", &[("other", &other_at)]));
                } else if layout(other) != layout(f) {
                    put(said("layouts", &[("layout", &layout(f)), ("other", &other_at), ("others", &layout(other))]));
                }
            }
            let (mut why, mut led) = (vec![], vec![]);
            keys(&f.says, &f.is, &mut why, &mut led);
            why.into_iter().for_each(&mut put);
            if let Some(path) = f.says.get("layout").and_then(Value::as_str).filter(|p| !p.is_empty()) {
                let of = [&read, &beside].into_iter().filter_map(|r| r.types.get(&f.ty)).flat_map(|t| &t.within);
                let mut of: Vec<String> = of.map(|(name, _)| format!("{}shared/{name}", if f.place.is_empty() { "" } else { "../" })).collect();
                of.sort();
                if !of.iter().any(|m| from_root(&f.at, m) == from_root(&f.at, path)) {
                    put(said("module", &[("key", "layout"), ("path", path), ("all", &joined(&of))]));
                }
            }
            for (key, path) in &led {
                let what = LAYOUT["leads to"][key].as_str().unwrap();
                let up = if f.place.is_empty() { "" } else { "../" };
                let its = every.iter().filter(|o| o.ty == f.ty && !f.ty.is_empty() && o.is == format!("a {what}"));
                let mut of: Vec<String> = its.map(|o| format!("{up}{}/{}", o.place, o.at.rsplit('/').next().unwrap())).collect();
                of.sort();
                let of = joined(&of);
                let with = [("key", key.as_str()), ("path", path), ("what", what), ("all", &of)];
                match from_root(&f.at, path).and_then(|at| known(&at, &every)) {
                    None => put(said("nothing", &with)),
                    Some((ty, _)) if ty.is_empty() => put(said("shared", &[("key", key), ("path", path), ("type", &f.ty)])),
                    Some((ty, _)) if ty != f.ty => put(said("type", &[("key", key), ("path", path), ("type", &ty)])),
                    Some((_, is)) if is != format!("a {what}") => put(said("what", &with)),
                    Some(_) => {}
                }
            }
        }
        read.wrong.extend(wrong);
        read
    }

    /// The JSON `json`, of the type `ty` in its directory `place`, where `is` lies.
    fn json(&mut self, ty: &str, place: &str, is: Option<&str>, json: &Path) {
        let file = stem(json);
        let name = file.as_str();
        let at = ["nodes", ty, place, name].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("/");
        let mut wrong = |what: &str, with: &[(&str, &str)]| self.wrong.push(format!("{at}.json: {}", said(what, with)));
        let Some(is) = is else {
            let places = LAYOUT["places"].as_object().into_iter().flatten();
            let all: Vec<&str> = places.filter_map(|(p, _)| p.strip_prefix("nodes/T/")).collect();
            return wrong("place", &[("place", place), ("all", &joined(&all))]);
        };
        // A procedure tests nodes, whatever they are written for.
        let sibling = name.split_once('-').filter(|_| is != "a procedure");
        if !sibling.map_or(module_name(name), |(stem, _)| module_name(stem)) {
            wrong("name", &[]);
        }
        if let Some((_, api)) = sibling.filter(|(_, api)| !self.apis.iter().any(|a| a == api)) {
            wrong("api", &[("api", api), ("all", &joined(&self.apis))]);
        }
        let code = code::beside(json);
        if code.is_none() {
            wrong("code", &[("name", name)]);
        }
        let sibling = sibling.map(|(stem, api)| (stem.to_string(), api.to_string()));
        let name = code::module_of(name);
        match (code, fs::read_to_string(json).ok().and_then(|t| serde_json::from_str(&t).ok())) {
            (_, None) => wrong("json", &[]),
            (None, _) => {}
            (Some(code), Some(says)) => self.found.push(Found { ty: ty.into(), place: place.into(), is: is.into(), name, sibling, code, at, says }),
        }
    }

    /// The nodes found, those of the type `ty` alone where it is given, those of the checks alone
    /// among them.
    pub fn nodes(&self, ty: Option<&str>) -> impl Iterator<Item = &Found> {
        self.found.iter().filter(move |f| f.is != "a procedure" && ty.is_none_or(|t| t == f.ty))
    }

    /// The stems of the nodes of the type `ty` ([`Found::sibling`]), by name.
    pub fn stems(&self, ty: &str) -> Vec<&str> {
        let mut all: Vec<&str> = self.nodes(Some(ty)).filter_map(|f| Some(f.sibling.as_ref()?.0.as_str())).collect();
        all.sort();
        all.dedup();
        all
    }

    /// Of these, those of the library: all but the probes.
    pub fn listed(&self, ty: Option<&str>) -> impl Iterator<Item = &Found> {
        self.nodes(ty).filter(|f| f.place != code::PROBES)
    }

    /// The nodes of these `of` keeps as Rust values: the list `src/parts.rs` makes its enums of.
    pub fn values(&self, of: impl Fn(&Found) -> bool) -> String {
        let mut values = String::from("nodes! {\n");
        for ty in self.types.keys() {
            // A stem is a value too: that of whichever of its siblings fits.
            let mut names: Vec<&str> = self.nodes(Some(ty)).filter(|f| of(f)).map(|f| f.name.as_str()).chain(self.stems(ty)).collect();
            names.sort();
            let names: String = names.iter().map(|n| format!(" {n} {}", camel(n))).collect();
            writeln!(values, "    {ty} {} {{{names} }}", camel(ty)).unwrap();
        }
        values + "}\n"
    }

    /// The path of the procedure the node `n` names; empty where its JSON is wrong.
    fn procedure(n: &Found) -> String {
        n.says.get("procedure").and_then(Value::as_str).and_then(|p| from_root(&n.at, p)).unwrap_or_default()
    }

    /// A test per node, as Rust, named after it, which runs the procedure its JSON names; beside
    /// them the procedures: those every type shares a module each, a type's in a module of its name.
    pub fn tested(&self) -> String {
        let procedures = |ty: &str| {
            let of = self.found.iter().filter(|f| f.is == "a procedure" && f.ty == ty);
            of.map(|p| format!("#[path = {:?}]\npub mod {};\n", p.code.display().to_string(), p.name)).collect::<String>()
        };
        let mut all = procedures("");
        for ty in self.types.keys() {
            writeln!(all, "mod {ty} {{\n{}}}", procedures(ty)).unwrap();
        }
        let mut nodes: Vec<&Found> = self.nodes(None).collect();
        nodes.sort_by(|a, b| a.name.cmp(&b.name));
        for n in &nodes {
            let at = Read::procedure(n);
            let by = at.rsplit('/').next().unwrap();
            writeln!(all, "#[test]\nfn {}() {{\n    {}::{by}::test(&TESTED, {:?});\n}}", n.name, n.ty, n.name).unwrap();
        }
        let names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).collect();
        writeln!(all, "/// The nodes with a test here, by name.\nconst NODES: &[&str] = &{names:?};").unwrap();
        all
    }

    /// The procedures found, as Rust: each its path, what its JSON says and the nodes naming it.
    pub fn procedures(&self) -> String {
        let mut all = String::new();
        for p in self.found.iter().filter(|f| f.is == "a procedure") {
            let of: Vec<&str> = self.nodes(None).filter(|n| Read::procedure(n) == p.at).map(|n| n.name.as_str()).collect();
            let text = |key: &str| p.says[key].as_str().unwrap_or_default();
            let [does, judges, gate] = ["does", "judges", "gate"].map(text);
            writeln!(all, "    Procedure {{ at: {:?}, does: {does:?}, judges: {judges:?}, gate: {gate:?}, of: &{of:?} }},", p.at).unwrap();
        }
        all
    }
}

/// Whether `name` is a part's: lower snake case, as it becomes a module.
pub fn module_name(name: &str) -> bool {
    let snake = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(snake)
}

/// The part's name `name` as that of a Rust type or value: `some_part` as `SomePart`.
pub fn camel(name: &str) -> String {
    name.split('_').filter(|w| !w.is_empty()).map(|w| w[..1].to_uppercase() + &w[1..]).collect()
}

/// The path of the function giving the declaration of the node `f`, below the module of the types.
pub fn declared(f: &Found) -> String {
    [&f.ty, &f.place, &f.name].into_iter().filter(|p| !p.is_empty()).map(String::as_str).collect::<Vec<_>>().join("::")
}

/// The module of the type `ty` of `read`, as Rust: what declares it, its shared code, and its nodes,
/// each a module and, of the same name, the function giving its declaration. `library`: the path of
/// the library's crate in it.
pub fn module(read: &Read, ty: &str, library: &str) -> String {
    let one = &read.types[ty];
    let place = |path: &Path| format!("#[path = {:?}]\n", path.display().to_string());
    let mut text = format!("pub mod {ty} {{\n");
    match &one.contract {
        Some(file) => {
            write!(text, "{}mod contract;\npub use contract::*;\n", place(file)).unwrap();
            if library != "crate" {
                // A pipeline's own, which wires it by its placed node instance; the library's are
                // placed outside it (`src/placed.rs`).
                text.push_str("by_role! { mr_core::placed }\n");
            }
        }
        None => writeln!(text, "pub use {library}::nodes::{ty}::*;").unwrap(),
    }
    for (name, file) in &one.shared {
        writeln!(text, "{}pub mod {name};", place(file)).unwrap();
    }
    if !one.within.is_empty() {
        let within: String = one.within.iter().map(|(name, file)| format!("{}pub mod {name};\n", place(file))).collect();
        writeln!(text, "pub mod shared {{\n{within}}}").unwrap();
    }
    let mut places: BTreeMap<&str, Vec<&Found>> = BTreeMap::new();
    read.listed(Some(ty)).for_each(|f| places.entry(&f.place).or_default().push(f));
    if let Some(known) = one.known.as_ref().filter(|_| library == "crate") {
        // Of the library's own unit tests.
        writeln!(text, "#[cfg(test)]\n{}pub mod known;", place(known)).unwrap();
    }
    for (within, nodes) in places {
        if !within.is_empty() {
            writeln!(text, "pub mod {within} {{").unwrap();
        }
        nodes.iter().for_each(|f| text.push_str(&one_module(f)));
        if !within.is_empty() {
            text.push_str("}\n");
        }
    }
    text + "}\n"
}

/// The module of the node `f` and the function giving its declaration.
fn one_module(f: &Found) -> String {
    let (name, facts) = (&f.name, facts(f));
    let is = format!("{}In", if f.place.is_empty() { "" } else { "super::" });
    format!(
        "#[path = {:?}]\npub mod {name};\n\
         /// The declaration of the node `{name}`: its code's, with what its JSON says.\n\
         pub fn {name}() -> mr_core::Node {{\n    \
         mr_core::Node {{ is: Some(std::any::TypeId::of::<{is}>()), {facts}..mr_core::unsaid({name}::node()) }}\n}}\n",
        f.code.display().to_string()
    )
}

/// What checks the nodes of `read` and the edge types beside them at `root`, as Rust: the module
/// `nodes`, over that of the crate `of` declaring them, with their known answers, their cases of
/// their own and the probes, each in the module of its node; the module `edges` likewise, with what
/// feeds each type and what is planted beside it; and `fn checked(Bench) -> Bench`, which puts all of
/// it on a library having the nodes, the probes added to it. In the crate's own unit tests (`of` is
/// `crate`) what several known answers share is the crate's module, and nothing is planted.
pub fn checking(read: &Read, root: &Path, of: &str) -> String {
    let own = of == "crate";
    let (mut text, mut puts, mut probes) = (format!("pub mod nodes {{\npub use {of}::nodes::*;\n"), String::new(), String::new());
    let file = |path: &Path, name: &str| format!("#[path = {:?}]\npub mod {name};\n", path.display().to_string());
    for (ty, one) in &read.types {
        let mut places: BTreeMap<&str, String> = BTreeMap::new();
        if let Some(known) = one.known.as_ref().filter(|_| !own) {
            places.entry("").or_default().push_str(&file(known, "known"));
        }
        for f in read.nodes(Some(ty)) {
            let at = declared(f);
            // A node of one file has none of its own.
            let beside = |name: &str| Some(f.code.with_file_name(name)).filter(|p| f.code.ends_with("mod.rs") && p.is_file());
            let mut within = String::new();
            if let Some(known) = beside("known.rs") {
                within += &file(&known, "known");
                writeln!(puts, "    on = on.knowing({:?}, nodes::{at}::known::answers);", f.name).unwrap();
            }
            if let Some(cases) = beside("own_cases.rs") {
                within += &file(&cases, "own_cases");
                writeln!(puts, "    on = on.owning({:?}, nodes::{at}::own_cases::cases());", f.name).unwrap();
            }
            let place = places.entry(&f.place);
            if f.place == code::PROBES {
                place.or_default().push_str(&one_module(f));
                writeln!(probes, "        ({:?}, mr_core::node_maker(nodes::{at})),", f.name).unwrap();
            } else if !within.is_empty() {
                write!(place.or_default(), "pub mod {} {{\npub use {of}::nodes::{at}::*;\n{within}}}\n", f.name).unwrap();
            }
        }
        if places.is_empty() {
            continue;
        }
        writeln!(text, "pub mod {ty} {{\npub use {of}::nodes::{ty}::*;").unwrap();
        for (place, inner) in places {
            match place {
                "" => text += &inner,
                code::PROBES => write!(text, "pub mod {place} {{\n{inner}}}\n").unwrap(),
                _ => write!(text, "pub mod {place} {{\npub use {of}::nodes::{ty}::{place}::*;\n{inner}}}\n").unwrap(),
            }
        }
        text += "}\n";
    }
    text += "}\n";
    let edges = root.join("edges");
    let types = code::names(&edges, |p| p.join("mod.rs").is_file());
    if !types.is_empty() {
        write!(text, "pub mod edges {{\npub use {of}::edges::*;\n").unwrap();
    }
    for ty in &types {
        let of_it = ["known", "fed", "planted"].into_iter().filter(|name| !own || *name == "fed");
        let files: Vec<_> = of_it.map(|name| (name, edges.join(ty).join(format!("{name}.rs")))).filter(|(_, p)| p.is_file()).collect();
        if files.is_empty() {
            continue;
        }
        let within: String = files.iter().map(|(name, path)| file(path, name)).collect();
        write!(text, "pub mod {ty} {{\npub use {of}::edges::{ty}::*;\n{within}}}\n").unwrap();
        if files.iter().any(|(name, _)| *name == "fed") {
            writeln!(puts, "    on = edges::{ty}::fed::fed().iter().fold(on, |on, (port, by)| on.feeding(port, by));").unwrap();
        }
    }
    if !types.is_empty() {
        text += "}\n";
    }
    text + &format!(
        "/// `on`, a library having the nodes checked here, with what checks them.\n\
         pub fn checked(mut on: mr_core::scoring::Bench) -> mr_core::scoring::Bench {{\n    \
         let probes: Vec<(&'static str, mr_core::MakeNode)> = vec![\n{probes}    ];\n    \
         on.nodes_mut().extend(probes);\n    on.nodes_mut().sort_by_key(|(name, _)| *name);\n\
         {puts}    on\n}}\n"
    )
}

/// What the JSON of the node `f` says, as the fields of its declaration.
fn facts(f: &Found) -> String {
    let mut all = String::new();
    let mut put = |field: &str, value: String| write!(all, "{field}: {value}, ").unwrap();
    if f.is != "a node" {
        let is = f.is.trim_start_matches("a ");
        let job = f.says.get("job").and_then(Value::as_object).into_iter().flatten();
        let meta: Vec<(&str, &str)> = [("is", is)].into_iter().chain(job.map(|(k, v)| (k.as_str(), v.as_str().unwrap()))).collect();
        put("meta", format!("&{meta:?}"));
    }
    if let Some((stem, api)) = &f.sibling {
        put("api", format!("Some({api:?})"));
        put("stem", format!("Some({stem:?})"));
    }
    for (key, v) in &f.says {
        match key.as_str() {
            "does" => put("doc", format!("{:?}", v.as_str().unwrap())),
            "reference" => put("tested", match v.as_str().and_then(|p| from_root(&f.at, p)) {
                None => "None".into(),
                // Known to be there, and a reference of its type ([`Read::of`]).
                Some(at) => format!("Some({:?})", code::module_of(at.rsplit('/').next().unwrap())),
            }),
            "loss" => put("loss", loss(v)),
            "layout" => put("layout", format!("{:?}", v.as_str().and_then(|p| from_root(&f.at, p)))),
            "settles" => put("settles", format!("Some({v})")),
            "unlisted" => put("unlisted", format!("Some({:?})", v.as_str().unwrap())),
            // What it is ("job") stands above; its procedure runs apart ([`Read::tested`]).
            _ => {}
        }
    }
    all
}

/// The loss `v` says, as Rust.
fn loss(v: &Value) -> String {
    let steps = |v: &Value| {
        let of = v["rounding"].as_object().into_iter().flatten();
        format!("&{:?}", of.map(|(device, n)| (device.as_str(), n.as_u64().unwrap())).collect::<Vec<_>>())
    };
    let departs = |d: &Value| match d["without"].as_str() {
        Some(feature) => format!("mr_core::Departs::Without({feature:?})"),
        None => format!("mr_core::Departs::Knob({:?}, {:?})", d["knob"].as_str().unwrap(), d["at"].as_f64().unwrap()),
    };
    match (v.get("rounding"), v["departs"].as_array()) {
        (None, _) => "mr_core::Loss::Design".into(),
        (_, None) => format!("mr_core::Loss::Rounding({})", steps(v)),
        (_, Some(all)) => {
            let all: Vec<String> = all.iter().map(|d| format!("({}, {})", departs(d), steps(d))).collect();
            format!("mr_core::Loss::RoundingAt({}, &[{}])", steps(v), all.join(", "))
        }
    }
}

/// Of a host's build: the module of the nodes laid out beside the renderer source `source`, in the
/// directory of its stem, written into `out` as `STEM.nodes.rs`, where it changes, for the source to
/// include; nothing where none are. An error ends the build, saying every one.
pub fn beside(source: &Path, library: &Path, out: &Path) {
    let root = source.with_extension("");
    if !root.join("nodes").is_dir() {
        return;
    }
    let read = Read::of(&root, Some(library));
    held(&read);
    let text: String = read.types.keys().map(|ty| module(&read, ty, "mr_parts")).collect();
    let to = out.join(format!("{}.nodes.rs", stem(source)));
    if fs::read_to_string(&to).ok().as_deref() != Some(text.as_str()) {
        fs::write(&to, text).unwrap();
    }
}

/// Of the build of a program checking the renderer source `source`: what checks the nodes laid out
/// beside it ([`checking`]), over a module of them of its own (`laid`), written into `out` as
/// `checks.rs` for the program to include in its module `checks`.
pub fn beside_checked(source: &Path, library: &Path, out: &Path) {
    let root = source.with_extension("");
    let read = Read::of(&root, Some(library));
    held(&read);
    let laid: String = read.types.keys().map(|ty| module(&read, ty, "mr_parts")).collect();
    let text = format!("#[allow(dead_code)]\nmod laid {{\npub mod nodes {{\n{laid}}}\n}}\n");
    fs::write(out.join("checks.rs"), text + &checking(&read, &root, "crate::checks::laid")).unwrap();
}

/// Ends the build where `read` found an error, saying every one.
pub fn held(read: &Read) {
    if !read.wrong.is_empty() {
        read.wrong.iter().for_each(|w| eprintln!("error: {w}"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
    }

    /// The files under `from`, into the same places under `to`.
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap().flatten() {
            let to = to.join(e.file_name());
            if e.path().is_dir() {
                copy(&e.path(), &to);
            } else {
                fs::copy(e.path(), to).unwrap();
            }
        }
    }

    #[test]
    fn a_type_s_nodes_are_found_in_its_directory_with_what_their_json_says() {
        let read = Read::of(&fixtures(), None);
        assert!(read.wrong.is_empty(), "{:?}", read.wrong);
        let found: Vec<(&str, &str)> = read.found.iter().map(|f| (f.at.as_str(), f.is.as_str())).collect();
        let want = [
            ("nodes/probe_laid/laid_one", "a node"),
            ("nodes/probe_laid/laid_two", "a node"),
            ("nodes/probe_laid/generators/laid_generator", "a generator"),
            ("nodes/probe_laid/references/laid_reference", "a reference"),
            ("nodes/probe_laid/tests/laid_check", "a procedure"),
            ("nodes/probe_node_type/probe_node", "a node"),
            ("nodes/probe_node_type/references/probe_reference", "a reference"),
            ("nodes/probe_node_type/tests/laid_whole", "a procedure"),
            ("nodes/laid_everywhere", "a procedure"),
        ];
        assert_eq!(found, want);
        let one = read.types.values().next().unwrap();
        let named = |of: &[(String, PathBuf)]| of.iter().map(|s| s.0.clone()).collect::<Vec<_>>();
        // The unit tests of `laid_one` are its own.
        assert_eq!((read.types.len(), named(&one.shared), named(&one.tests)), (2, vec!["shared".into()], vec!["laid_linked".into()]));
        let text = module(&read, &read.found[0].ty, "crate");
        for says in [
            "tested: Some(\"laid_reference\")",
            "tested: None",
            "doc: \"Gives the probe value, from one file.\"",
            "loss: mr_core::Loss::RoundingAt(&[(\"cpu\", 0)], &[(mr_core::Departs::Knob(\"by\", 2.0), &[(\"cpu\", 1)])])",
            "meta: &[(\"is\", \"reference\"), (\"made\", \"constant\")]",
            "meta: &[(\"is\", \"generator\")]",
            "pub mod references {",
        ] {
            assert!(text.contains(says), "{says}\n{text}");
        }
        let procedures = read.procedures();
        assert!(procedures.contains("judges: \"node against reference\", gate: \"step\", of: &[\"laid_one\", \"laid_two\", \"laid_generator\", \"laid_reference\"]"), "{procedures}");
        let tested = read.tested();
        for says in [
            "laid_everywhere.rs\"]\npub mod laid_everywhere;\nmod probe_laid {\n",
            "#[test]\nfn laid_reference() {\n    probe_laid::laid_check::test(&TESTED, \"laid_reference\");\n}",
            "#[test]\nfn probe_node() {\n    probe_node_type::laid_whole::test(&TESTED, \"probe_node\");\n}",
        ] {
            assert!(tested.contains(says), "{says}\n{tested}");
        }
        assert_eq!(tested.matches("#[test]").count(), 6);
    }

    /// `scripts/layout.py --self-check` holds the same cases, so both refuse in the same words.
    #[test]
    fn what_is_laid_out_wrong_is_refused() {
        let cases: Value = serde_json::from_str(&fs::read_to_string(fixtures().join("refused.json")).unwrap()).unwrap();
        for case in cases.as_array().unwrap() {
            let root = mr_seeded::Scratch::new("laid-refused");
            copy(&fixtures().join("nodes"), &root.join("nodes"));
            for (file, text) in case["with"].as_object().unwrap() {
                let file = root.join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                match text.as_str() {
                    Some(text) => fs::write(file, text).unwrap(),
                    None => fs::remove_file(file).unwrap(),
                }
            }
            assert_eq!(Read::of(&root, None).wrong, texts(&case["says"]), "{}", case["case"]);
        }
    }

    /// A pipeline's node of a type of the library's names a reference of its own or of the
    /// library's.
    #[test]
    fn a_pipeline_s_nodes_are_laid_over_the_library_s() {
        let root = mr_seeded::Scratch::new("laid-over");
        let dir = root.join("nodes/probe_laid");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("own.rs"), "").unwrap();
        fs::write(dir.join("own.json"), "{\"does\": \"Gives.\", \"reference\": \"references/laid_reference\", \"procedure\": \"tests/laid_check\"}").unwrap();
        let read = Read::of(&root, Some(&fixtures()));
        assert!(read.wrong.is_empty(), "{:?}", read.wrong);
        let text = module(&read, &read.found[0].ty, "mr_parts");
        assert!(text.contains("tested: Some(\"laid_reference\")"), "{text}");
        assert!(text.contains("pub use mr_parts::nodes::probe_laid::*;"), "{text}");
        assert!(!text.contains("mr_core::placed"), "{text}");
        // Of a type the pipeline declares itself, its placed node instance too.
        fs::write(dir.join("contract.rs"), "").unwrap();
        let own = module(&Read::of(&root, Some(&fixtures())), &read.found[0].ty, "mr_parts");
        assert!(own.contains("pub use contract::*;\nby_role! { mr_core::placed }"), "{own}");
        fs::remove_file(dir.join("contract.rs")).unwrap();
        assert_eq!(Read::of(&root, None).wrong.len(), 3);
    }

    /// A node written for one API is told so and its stem by its file's name, and the stem is known as a
    /// node is; what it runs is its siblings' code too.
    #[test]
    fn siblings_are_told_their_api_and_stem_by_their_files_names() {
        let root = mr_seeded::Scratch::new("laid-siblings");
        copy(&fixtures().join("nodes"), &root.join("nodes"));
        let put = |file: &str, text: &str| {
            let file = root.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        put("apis/one/mod.rs", "");
        put("apis/two/mod.rs", "");
        put("nodes/probe_laid/shared/pair.rs", "");
        for api in ["one", "two"] {
            put(&format!("nodes/probe_laid/pair-{api}.rs"), "pub fn node() {}");
            put(&format!("nodes/probe_laid/pair-{api}.json"), "{\"does\": \"Gives.\", \"reference\": null, \"procedure\": \"tests/laid_check\", \"layout\": \"shared/pair\"}");
        }
        let read = Read::of(&root, None);
        assert!(read.wrong.is_empty(), "{:?}", read.wrong);
        let ty = &read.found[0].ty;
        assert_eq!(read.stems(ty), ["pair"]);
        let text = module(&read, ty, "crate");
        for says in [
            "pub mod shared {\n#[path = ", "nodes/probe_laid/shared/pair.rs\"]\npub mod pair;\n}\n",
            "nodes/probe_laid/pair-one.rs\"]\npub mod pair_one;\n", "pub fn pair_two() -> mr_core::Node {",
            "api: Some(\"one\"), stem: Some(\"pair\"), ", "api: Some(\"two\"), stem: Some(\"pair\"), ",
            "layout: Some(\"nodes/probe_laid/shared/pair\"), ",
        ] {
            assert!(text.contains(says), "{says}\n{text}");
        }
        let runs = code::runs(&code::Parts::of(&root, &["nodes"], &root.join("core"), &[]));
        for name in ["pair", "pair_one", "pair_two"] {
            let (_, of) = runs.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name} in {runs:?}"));
            assert!(["nodes/probe_laid/pair-one", "nodes/probe_laid/pair-two"].iter().all(|p| of.iter().any(|o| o == p)), "{name}: {of:?}");
        }
    }

    /// The code of a node laid out so is a part of its own, its type's without it; it runs its type's.
    #[test]
    fn a_node_s_code_is_its_own_part() {
        let root = mr_seeded::Scratch::new("laid-parts");
        copy(&fixtures().join("nodes"), &root.join("nodes"));
        let parts = || code::Parts::of(&root, &["nodes"], &root.join("core"), &[]);
        let (one, ty) = ("nodes/probe_laid/laid_one", "nodes/probe_laid");
        let before = parts();
        assert!(before.nodes.values().any(|p| p == "nodes/probe_laid/references/laid_reference"), "{:?}", before.nodes);
        assert!(before.nodes.len() == 6 && before.runs(one).iter().any(|p| p == ty), "{:?}", before.nodes);
        fs::write(root.join(one).with_extension("json"), "{}").unwrap();
        let after = parts();
        assert_ne!(before.found[one].0, after.found[one].0);
        assert_eq!(before.found[ty].0, after.found[ty].0);
    }
}
