//! The naming rule of the binding tests, shared by `binding.rs` (over the whole tree) and
//! `node.rs` (for one part): code outside a part's directory never names it (an edge type
//! may be named by nodes, node types, worlds and renderers' sources, an API by nodes and edge
//! types, a world by nodes, which make it inside a pipeline, a node type by renderers' sources and
//! by what lies in its directory, its nodes, and a generator by the edge types and elements, which list the generators making their values, and by
//! nodes, which may share its code).
//! "Names" means, in code (comments and text for people left out, see [`code_of`]): the string
//! `"name"`, or `name` joined to a path by `::`, or a node's Rust value (`Type::Name`).
// Each test binary including this module uses a part of it.
#![allow(dead_code)]
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
pub const PARTS: &str = "crates/mr-parts";
/// Not code of the tree: build output, local notes, editor state, run data.
pub const SKIP: &[&str] = &[
    ".git", "target", "notes", ".agent", ".claude", ".idea", "runs", "plans",
];
/// Code of the tree that is not ours: third-party crates, patched copies (vendor/README.md).
/// Copied with the tree (it builds from them), never scanned.
pub const THIRD_PARTY: &[&str] = &["vendor"];
/// Not code: documentation and tours (data, which may name nodes), lock files,
/// licences, images.
pub const NOT_CODE: &[&str] = &["md", "tour", "lock", "ppm", "png", "txt"];

/// The renderers written as Rust programs, those built into the library and the graphs kept as
/// source: they say by
/// name which nodes they are made of (a string handed to `mr_core::Pipeline`); a path into
/// a part is no name and is held against them as against any code, but for an edge type's
/// ([`SOURCES`]).
pub const PIPELINES: &[&str] = &["crates/mr-parts/pipelines", "graphs"];

/// The renderers' sources besides [`PIPELINES`]: those the tests build through a host. A source
/// may define nodes of its own, which name the edge types of their ports and their node type
/// as a node of the library does; so a source may name both.
pub const SOURCES: &[&str] = &["crates/mr-parts/tests/sources"];

/// Whether `file` (its path in the tree) is test code (a node type's lies in its `tests/`, the
/// procedures any node's may call at the root of `nodes/`), read as a pipeline is: tests state pipelines, as pipelines do, so they say the names of the parts in them as strings.
fn states_pipelines(file: &Path) -> bool {
    let at: Vec<&str> = file.iter().filter_map(|c| c.to_str()).collect();
    matches!(
        at[..],
        ["crates", _, "tests", ..] | ["crates", "mr-testing", ..] | ["crates", "mr-parts", "nodes", _, "tests", ..]
            | ["crates", "mr-parts", "nodes", _] | [.., "linked.rs"]
    )
}

pub fn root() -> PathBuf {
    fs::canonicalize(ROOT).unwrap()
}

/// A part as its files say it.
pub struct Part {
    /// What it is: `edges`, `apis`, `worlds`, a node type (`nodes`) or a `node`.
    pub kind: &'static str,
    pub name: String,
    /// Its directory, or the path of its files without their ending (a node of one file).
    pub at: PathBuf,
}

/// The kind of a node, which lies in its node type's directory; every other's is its directory's.
pub const NODE: &str = "node";

impl Part {
    /// Whether `file` is one of its own: in its directory, or a node's tests, which lie in its node
    /// type's `tests/` by its name.
    pub fn holds(&self, file: &Path) -> bool {
        let tests = || file.parent().filter(|p| p.ends_with("tests")).and_then(Path::parent);
        file.starts_with(&self.at)
            || file.with_extension("") == self.at
            || self.kind == NODE && file.file_stem() == self.at.file_name() && tests().is_some_and(|ty| self.at.starts_with(ty))
    }

    /// The file holding its code.
    pub fn code(&self) -> PathBuf {
        let one = self.at.with_extension("rs");
        match self.kind {
            "nodes" => self.at.join("contract.rs"),
            NODE if one.is_file() => one,
            _ => self.at.join("mod.rs"),
        }
    }

    /// The name of the directory it lies in, which says what a node of it is.
    fn place(&self) -> &str {
        self.at.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or_default()
    }
}

/// The parts under `root`, each node of its type's directory by the JSON beside its code.
pub fn parts(root: &Path) -> Vec<Part> {
    let entries = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let named = |path: &Path| path.file_stem().unwrap().to_str().unwrap().to_string();
    let mut out = vec![];
    for &kind in mr_parts::KINDS {
        for at in entries(&root.join(PARTS).join(kind)) {
            let part = Part { kind, name: named(&at), at };
            if kind == "nodes" {
                // Its tests' procedures lie in one directory of it, its nodes in the others that are no node's.
                let of = |dir: &Path| entries(dir).into_iter().filter(|p| p.extension().is_some_and(|x| x == "json")).collect::<Vec<_>>();
                let places = entries(&part.at).into_iter().filter(|p| p.is_dir() && !p.ends_with("tests") && !p.with_extension("json").is_file());
                let nodes = places.flat_map(|p| of(&p)).chain(of(&part.at));
                out.extend(nodes.map(|json| Part { kind: NODE, name: named(&json), at: json.with_extension("") }));
            }
            if part.code().is_file() {
                out.push(part);
            }
        }
    }
    out
}

pub fn files(dir: &Path, top: bool, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let (path, name) = (e.path(), e.file_name().into_string().unwrap_or_default());
        if top && (SKIP.contains(&name.as_str()) || THIRD_PARTY.contains(&name.as_str())) || path.ends_with("tests/fixtures") {
            continue;
        }
        if path.is_dir() {
            files(&path, false, out);
        } else if !name.starts_with("LICENSE")
            && !NOT_CODE.iter().any(|x| name.ends_with(&format!(".{x}")))
        {
            out.push(path);
        }
    }
}

/// The code of `text`, lexed: comments (`//` to the line's end, `/* */`) dropped, and string
/// literals holding text for people (any space in them: a sentence, a hint, a label) emptied;
/// a literal of one word (a key, a path) is code and kept. Raw strings, escapes and character
/// literals are read as Rust reads them, which covers the tree's languages.
pub fn code_of(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    while i < c.len() {
        if at(i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if at(i, "/*") {
            let (mut depth, start) = (0, i);
            while i < c.len() {
                if at(i, "/*") {
                    depth += 1;
                    i += 2;
                } else if at(i, "*/") {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            // Its lines kept, so a line of the rest stays where it was.
            out.extend(c[start..i].iter().filter(|x| **x == '\n'));
        } else if c[i] == '\'' && (c.get(i + 1) == Some(&'\\') || c.get(i + 2) == Some(&'\'')) {
            // A character literal (a lifetime goes on as code).
            let from = i + 2 + (c[i + 1] == '\\') as usize;
            let end = (from..c.len()).find(|&k| c[k] == '\'').unwrap_or(c.len() - 1);
            out.extend(&c[i..=end]);
            i = end + 1;
        } else if c[i] == '"'
            || c[i] == 'r'
                && matches!(c.get(i + 1), Some('"' | '#'))
                && (i == 0 || !c[i - 1].is_alphanumeric() && c[i - 1] != '_')
        {
            let raw = c[i] == 'r';
            let mut j = i + raw as usize;
            let hashes = c[j..].iter().take_while(|x| **x == '#').count();
            if raw && c.get(j + hashes) != Some(&'"') {
                out.push(c[i]);
                i += 1;
                continue;
            }
            j += hashes + 1;
            let start = j;
            while j < c.len() {
                if !raw && c[j] == '\\' {
                    j += 2;
                } else if c[j] == '"'
                    && c[j + 1..].iter().take(hashes).filter(|x| **x == '#').count() == hashes
                {
                    break;
                } else {
                    j += 1;
                }
            }
            let inner: String = c[start..j.min(c.len())].iter().collect();
            if inner.chars().any(char::is_whitespace) {
                out.push_str("\"\"");
                out.extend(inner.chars().filter(|x| *x == '\n'));
            } else {
                out.push('"');
                out.push_str(&inner);
                out.push('"');
            }
            i = j + 1 + hashes;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

pub fn names(code: &str, name: &str) -> bool {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    code.match_indices(name).any(|(i, _)| {
        let before = code[..i].chars().next_back();
        let after = &code[i + name.len()..];
        if before.is_some_and(ident) || after.starts_with(ident) {
            return false;
        }
        // A role (`In::camera`) is a port's, whatever part has the same name.
        let role = ["In::", "Out::"].iter().any(|r| code[..i].strip_suffix(r).is_some_and(|b| !b.ends_with(ident)));
        before == Some('"') && after.starts_with('"')
            || code[..i].ends_with("::") && !role
            || after.starts_with("::")
    })
}

/// Whether `code` names the node `name` as the Rust value a pipeline places
/// (`Type::Value`, the value alone or in a group in braces), in a file naming the module of these.
pub fn names_value(code: &str, name: &str) -> bool {
    let value: String = name.split('_').map(|w| w[..1].to_uppercase() + &w[1..]).collect();
    let of_type = |before: &str| {
        let ident = before.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next();
        ident.is_some_and(|t| t.starts_with(|c: char| c.is_ascii_uppercase()))
    };
    code.contains("parts::") && code.match_indices("::").filter(|(i, _)| of_type(&code[..*i])).any(|(i, _)| {
        let after = &code[i + 2..];
        let named = after.strip_prefix('{').map_or(after, |g| g.split('}').next().unwrap_or(g));
        let mut words = named.split(|c: char| !c.is_ascii_alphanumeric());
        if after.starts_with('{') { words.any(|w| w == value) } else { words.next() == Some(&value) }
    })
}

/// Every file under `root` that names a part it may not name.
pub fn violations(root: &Path) -> Vec<String> {
    violations_of(root, None)
}

/// [`violations`] that concern the part `only` (its kind, its name) alone, if given: its own
/// files naming another part, and other files naming it. Only the files of the tree are read,
/// no part built, so it takes a fraction of a second.
/// `path` as said to people and held against what is expected: with `/` on every system.
pub fn said(path: &Path) -> String {
    path.display().to_string().replace(std::path::MAIN_SEPARATOR, "/")
}

pub fn violations_of(root: &Path, only: Option<(&str, &str)>) -> Vec<String> {
    let parts = parts(root);
    let mut all = vec![];
    files(root, true, &mut all);
    let mine = |p: &Part| only.is_none_or(|(kind, name)| p.kind == kind && p.name == name);
    let own: Vec<&Part> = parts.iter().filter(|p| mine(p)).collect();
    let mut out = vec![];
    for file in &all {
        let of_it = own.iter().any(|p| p.holds(file));
        let mut code = code_of(&fs::read_to_string(file).unwrap_or_default());
        let states = states_pipelines(file.strip_prefix(root).unwrap());
        if PIPELINES.iter().any(|p| file.starts_with(root.join(p))) || states {
            code = code.replace('"', " ");
        }
        // The path to a generator goes by its node type.
        if ["edges", "nodes"].iter().any(|k| file.starts_with(root.join(PARTS).join(k))) {
            for ty in parts.iter().filter(|p| p.kind == "nodes") {
                code = code.replace(&format!("nodes::{}::generators::", ty.name), "generators::");
            }
        }
        let under = |k: &str| file.starts_with(root.join(PARTS).join(k));
        let source = PIPELINES.iter().chain(SOURCES).any(|p| file.starts_with(root.join(p)));
        for part in &parts {
            if !of_it && !mine(part) {
                continue;
            }
            let user = match part.kind {
                // What feeds an edge type where it is checked is the checks' code: it says the types of
                // the values fed, which may be another's of values of its own.
                "edges" => under("nodes") || under("worlds") || source || under("edges") && file.ends_with("fed.rs"),
                "apis" => under("nodes") || under("edges"),
                "worlds" => under("nodes"),
                "nodes" => source,
                // An element listing its generators may be the library's own (`src/`).
                NODE if part.place() == "generators" => under("edges") || under("nodes") || under("src"),
                _ => false,
            };
            // A node's Rust value is its name too, said by what states pipelines alone.
            let value = part.kind == NODE && !source && !states && names_value(&code, &part.name);
            if !part.holds(file) && !user && (names(&code, &part.name) || value) {
                out.push(format!("{} names {}/{}", said(file.strip_prefix(root).unwrap()), part.kind, part.name));
            }
        }
    }
    out
}
