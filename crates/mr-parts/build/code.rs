//! The code of the library parts, as the build derives it (`mr_core::far::Code`): a digest of
//! each part's files and of each part shared, and per part the parts it runs.
//!
//! A part is a directory of a kind of part (`edges/NAME`, `apis/NAME`, ..), a node type
//! (`nodes/TYPE`: its contract and what its nodes share), a node lying in its type's directory
//! (`nodes/TYPE/NAME`, `nodes/TYPE/PLACE/NAME`: its JSON and the code beside it, which the type's
//! part is without; it runs its type's), a module of
//! the crate's own (`src/NAME`: its file and its directory), the crate's root (`src/lib.rs`), a
//! renderer of `pipelines/` (`pipelines/NAME.rs`), the core (`mr-core`, its `src/`), and a renderer
//! built through a host from a source elsewhere (`source/NAME.rs`: its file and the directory
//! of its stem beside it, where it has one; [`source_part`]). Its digest
//! is of its files' names (relative, joined by `/`) and bytes, a text's line ends `\r\n` read as
//! `\n`: so two checkouts of the same source agree, on Linux and on Windows, wherever they lie.
//! What checks a part ([`test`], and a directory of [`CHECKS`]) is no part of what runs; the probes
//! are, of a library built to be checked ([`Parts::with_probes`]).
//!
//! What a part runs: itself, the core, and each part a text of it names, and so on: after each
//! `crate::` (or `mr_parts::`, as code it makes for elsewhere names the crate), the path, a group
//! in braces taken as each of its paths; `KIND::NAME::...` is the longest part its names lead
//! to (`KIND/NAME/...`), `NAME` the crate's module where it is one, anything else the crate's
//! root. A name in a comment counts as
//! one in code: a part may be held to run a little more than it does, never less.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// The core's part.
pub const CORE: &str = "mr-core";
/// The crate's root, as a part.
pub const ROOT: &str = "src/lib.rs";

/// The parts found: each one's digest (32 hexadecimal digits) and the parts its texts name; and
/// per node, by name, its part.
#[derive(Default)]
pub struct Parts {
    pub found: BTreeMap<String, (String, Vec<String>)>,
    pub nodes: BTreeMap<String, String>,
}

/// Files, each a name relative to its base and its bytes as compared.
type Files = Vec<(String, Vec<u8>)>;

/// FNV-1a over 128 bits.
fn fnv(bytes: &[u8], mut h: u128) -> u128 {
    for b in bytes {
        h ^= u128::from(*b);
        h = h.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B);
    }
    h
}

/// The digest of `files` (each a relative name and its bytes).
pub fn digest(files: &[(String, Vec<u8>)]) -> String {
    let mut h = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for (name, bytes) in files {
        h = fnv(name.as_bytes(), h);
        h = fnv(&(bytes.len() as u64).to_le_bytes(), fnv(&[0], h));
        h = fnv(bytes, h);
    }
    format!("{h:032x}")
}

/// A file's bytes as compared: a text's `\r\n` as `\n`.
pub fn compared(bytes: Vec<u8>) -> Vec<u8> {
    match String::from_utf8(bytes) {
        Ok(text) => text.replace("\r\n", "\n").into_bytes(),
        Err(e) => e.into_bytes(),
    }
}

/// Whether a file of this name is of the checks: no part of what runs.
pub fn test(name: &str) -> bool {
    CHECKING.contains(&name) || name.ends_with("tests.rs")
}

/// The files checking the part they lie in, by name: its known answers, the cases of its own a node is
/// checked by, the generators an edge type is fed by, what is planted to test it, and its tests
/// linked with the library.
pub const CHECKING: [&str; 5] = ["known.rs", "own_cases.rs", "fed.rs", "planted.rs", "linked.rs"];

/// The directory of a node type holding the nodes made for its checks alone.
pub const PROBES: &str = "probes";
/// The directories of a part that are of its checks.
pub const CHECKS: [&str; 2] = ["tests", PROBES];

/// Every file of `dir` and below it but tests and hidden ones, each named relative to `base`
/// (joined by `/`), with its bytes as compared.
fn files(dir: &Path, base: &Path, out: &mut Files) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().to_string());
        if name.starts_with('.') || test(&name) || CHECKS.contains(&name.as_str()) && path.is_dir() {
            continue;
        }
        if path.is_dir() {
            files(&path, base, out);
        } else if let Ok(bytes) = fs::read(&path) {
            out.push((relative(&path, base), compared(bytes)));
        }
    }
}

/// `path` relative to `base`, joined by `/`.
fn relative(path: &Path, base: &Path) -> String {
    let rel = path.strip_prefix(base).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")
}

/// The paths of the crate a text names (see the module's doc), each its names.
pub fn named(text: &str) -> Vec<Vec<String>> {
    let mut found = vec![];
    for root in ["crate::", "mr_parts::"] {
        let mut from = 0;
        while let Some(k) = text[from..].find(root) {
            let at = from + k;
            from = at + root.len();
            if text[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            paths(&text[from..], &[], &mut found);
        }
    }
    found
}

/// The paths at the head of `text`, each after `prefix`, into `found`; the text after them.
fn paths<'t>(mut text: &'t str, prefix: &[String], found: &mut Vec<Vec<String>>) -> &'t str {
    let mut path = prefix.to_vec();
    loop {
        text = text.trim_start();
        if let Some(mut rest) = text.strip_prefix('{') {
            loop {
                rest = paths(rest, &path, found).trim_start();
                match (rest.strip_prefix(','), rest.strip_prefix('}')) {
                    (Some(r), _) => rest = r,
                    (_, Some(r)) => return r,
                    _ => return rest,
                }
            }
        }
        let n = text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
        if n == 0 {
            break;
        }
        path.push(text[..n].to_string());
        text = &text[n..];
        match text.strip_prefix("::") {
            Some(r) => text = r,
            None => break,
        }
    }
    path.retain(|n| n != "self");
    if !path.is_empty() {
        found.push(path);
    }
    text
}

/// The part the path `path` of the crate names, of the parts `known` (see the module's doc).
pub fn part_named(path: &[String], kinds: &[&str], known: &[String]) -> String {
    let kind = path.first().is_some_and(|a| kinds.contains(&a.as_str()));
    let led = (2..=path.len()).rev().filter(|_| kind).map(|n| path[..n].join("/"));
    let module = path.first().map(|a| format!("src/{a}"));
    led.chain(module).find_map(|p| known.iter().find(|k| module_of(k) == p).cloned()).unwrap_or_else(|| ROOT.into())
}

/// The JSONs of the part's directory `dir`, each naming what the code beside it is ([`beside`]):
/// those in it, and in each directory of it that is not one's own.
pub fn jsons(dir: &Path) -> Vec<PathBuf> {
    let of = |dir: &Path| names(dir, |p| p.is_file() && p.extension().is_some_and(|x| x == "json")).into_iter().map(|n| dir.join(n)).collect::<Vec<_>>();
    let mut all = of(dir);
    for place in names(dir, Path::is_dir) {
        let json = dir.join(format!("{place}.json"));
        if !all.contains(&json) {
            all.extend(of(&dir.join(place)));
        }
    }
    all
}

/// The code of what `json` names: the `.rs` of its stem beside it, or the `mod.rs` of that directory.
pub fn beside(json: &Path) -> Option<PathBuf> {
    [json.with_extension("rs"), json.with_extension("").join("mod.rs")].into_iter().find(|p| p.is_file())
}

/// The name of the module of what the file `name` names, without its ending: `STEM-API`, a node written for
/// one API alone, is `STEM_API`.
pub fn module_of(name: &str) -> String {
    name.replace('-', "_")
}

/// The part of the renderer source `source`: `source/` and its file's name.
pub fn source_part(source: &Path) -> String {
    format!("source/{}", source.file_name().map_or("".into(), |n| n.to_string_lossy()))
}

impl Parts {
    /// The parts of the crate at `root` (its directories of `kinds`, `src/` and `pipelines/`),
    /// the core at `core`, and the renderer sources `sources` ([`source_part`]).
    pub fn of(root: &Path, kinds: &[&str], core: &Path, sources: &[&Path]) -> Parts {
        Parts::found(root, kinds, core, sources, &CHECKS)
    }

    /// Those of the crate at `root` ([`Parts::of`]) and its probes.
    pub fn with_probes(root: &Path, kinds: &[&str], core: &Path) -> Parts {
        Parts::found(root, kinds, core, &[], &["tests"])
    }

    /// The parts, without the nodes of the directories `without` of their types.
    fn found(root: &Path, kinds: &[&str], core: &Path, sources: &[&Path], without: &[&str]) -> Parts {
        let mut made: Vec<(String, Files)> = vec![];
        let mut one = |name: String, dirs: &[PathBuf], single: &[PathBuf], base: &Path| {
            let mut all = vec![];
            dirs.iter().for_each(|d| files(d, base, &mut all));
            for f in single.iter().filter(|f| f.is_file()) {
                all.push((relative(f, base), compared(fs::read(f).unwrap_or_default())));
            }
            all.sort();
            made.push((name, all));
        };
        // Of each part lying in another's directory with a JSON, its path and that one's.
        let mut laid: Vec<(String, String)> = vec![];
        let mut owned = BTreeMap::new();
        for kind in kinds {
            for name in names(&root.join(kind), |p| p.join("mod.rs").is_file() || p.join("contract.rs").is_file()) {
                let dir = root.join(kind).join(&name);
                one(format!("{kind}/{name}"), std::slice::from_ref(&dir), &[], root);
                let within = |json: &Path| json.parent().and_then(Path::file_name).is_some_and(|p| without.iter().any(|w| p == *w));
                for json in jsons(&dir).into_iter().filter(|j| !within(j)) {
                    let own = json.with_extension("");
                    let part = relative(&own, root);
                    one(part.clone(), std::slice::from_ref(&own), &[json.clone(), own.with_extension("rs")], root);
                    // What a type's JSON names is a node wherever it lies but among the tests, whatever
                    // writes its `node()`: its own text or a macro.
                    if *kind == "nodes" && json.parent().is_some_and(|p| !p.ends_with("tests")) {
                        owned.insert(own.file_name().map_or(String::new(), |n| module_of(&n.to_string_lossy())), part.clone());
                    }
                    laid.push((part, format!("{kind}/{name}")));
                }
            }
        }
        let src = root.join("src");
        for file in names(&src, |p| p.extension().is_some_and(|x| x == "rs")) {
            let module = file.trim_end_matches(".rs");
            if file == "lib.rs" || test(&file) {
                continue;
            }
            one(format!("src/{module}"), &[src.join(module)], &[src.join(&file)], root);
        }
        one(ROOT.into(), &[], &[src.join("lib.rs")], root);
        for file in names(&root.join("pipelines"), |p| p.extension().is_some_and(|x| x == "rs")) {
            one(format!("pipelines/{file}"), &[], &[root.join("pipelines").join(&file)], root);
        }
        one(CORE.into(), &[core.into()], &[], core);
        for &source in sources {
            let beside = source.parent().unwrap_or(Path::new(""));
            let own = source.file_stem().map(|s| beside.join(s)).into_iter().collect::<Vec<_>>();
            one(source_part(source), &own, &[source.into()], beside);
        }
        for (name, files) in &mut made {
            let own = laid.iter().filter(|(_, within)| within == name).map(|(part, _)| part);
            for part in own {
                files.retain(|(f, _)| f.strip_prefix(part.as_str()).is_none_or(|rest| !(rest.starts_with('/') || rest == ".json" || rest == ".rs")));
            }
        }
        let known: Vec<String> = made.iter().map(|(n, _)| n.clone()).collect();
        let mut parts = Parts { nodes: owned, ..Parts::default() };
        for (name, files) in made {
            let mut uses = vec![];
            for (_, bytes) in &files {
                let Ok(text) = std::str::from_utf8(bytes) else { continue };
                uses.extend(named(text).iter().map(|path| part_named(path, kinds, &known)));
            }
            // What it says of its type by `super` is no path of the crate.
            uses.extend(laid.iter().filter(|(part, _)| *part == name).map(|(_, within)| within.clone()));
            for source in sources.iter().filter(|s| source_part(s) == name) {
                let types = names(&source.with_extension("").join("nodes"), Path::is_dir);
                uses.extend(types.iter().map(|ty| format!("nodes/{ty}")).filter(|ty| known.contains(ty)));
            }
            if name != CORE {
                uses.push(CORE.into());
            }
            uses.sort();
            uses.dedup();
            uses.retain(|u| *u != name);
            parts.found.insert(name, (digest(&files), uses));
        }
        parts
    }

    /// The parts `part` runs: itself first, then the others it names and they name, sorted.
    pub fn runs(&self, part: &str) -> Vec<String> {
        let mut all = vec![part.to_string()];
        let mut k = 0;
        while k < all.len() {
            for u in self.found.get(&all[k]).map_or(&[][..], |(_, u)| &u[..]) {
                if !all.contains(u) {
                    all.push(u.clone());
                }
            }
            k += 1;
        }
        all[1..].sort();
        all
    }
}

/// Per node of `parts`, by name, the parts it runs, sorted by that; one of a stem runs the code of its
/// siblings beside its own, where it is asked in their API, and the stem all of theirs.
pub fn runs(parts: &Parts) -> Vec<(String, Vec<String>)> {
    let stem = |part: &str| part.rsplit_once('-').map(|(stem, _)| stem.to_string());
    let mut all = BTreeMap::new();
    for (node, part) in &parts.nodes {
        let mut runs = parts.runs(part);
        if let Some(of) = stem(part) {
            for sibling in parts.nodes.values().filter(|p| *p != part && stem(p).as_ref() == Some(&of)) {
                runs.extend(parts.runs(sibling));
            }
            runs[1..].sort();
            runs.dedup();
            all.insert(of.rsplit('/').next().unwrap_or(&of).to_string(), runs.clone());
        }
        all.insert(node.clone(), runs);
    }
    all.into_iter().collect()
}

/// The names in `dir` whose path `keep` keeps, sorted.
pub fn names(dir: &Path, keep: impl Fn(&Path) -> bool) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    let mut names: Vec<String> =
        entries.flatten().filter(|e| keep(&e.path())).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    names
}

/// The code `parts` derives, as Rust: that of its nodes ([`written_nodes`]), and `PIPELINES_RUN`, per
/// renderer of `pipelines/` by name, the parts the nodes it defines run.
pub fn written(parts: &Parts, features: &[String]) -> String {
    let mut pipelines = String::new();
    for name in parts.found.keys() {
        if let Some(pipeline) = name.strip_prefix("pipelines/").and_then(|p| p.strip_suffix(".rs")) {
            pipelines.push_str(&format!("    ({pipeline:?}, &{:?}),\n", parts.runs(name)));
        }
    }
    written_nodes(parts, features)
        + &format!(
            "\n/// Per renderer of `pipelines/`, by name, the parts the nodes it defines run.\n\
             const PIPELINES_RUN: &[(&str, &[&str])] = &[\n{pipelines}];\n"
        )
}

/// The code `parts` derives of a library's nodes, as Rust: `code()` (`mr_core::far::Code`: each
/// part's digest, each node's parts run, the core run by every pipeline, the library built with
/// `features`).
pub fn written_nodes(parts: &Parts, features: &[String]) -> String {
    let mut digests = String::new();
    let mut runs = String::new();
    for (name, (digest, _)) in &parts.found {
        digests.push_str(&format!("        ({name:?}, {digest:?}),\n"));
    }
    for (node, run) in self::runs(parts) {
        runs.push_str(&format!("        ({node:?}, &{run:?}),\n"));
    }
    format!(
        "/// What the code of the library's parts is, as the build derived it.\n\
         pub fn code() -> mr_core::far::Code {{\n    mr_core::far::Code::of(\n        &[\n{digests}        ],\n        \
         &[\n{runs}        ],\n        &[{CORE:?}],\n        &{features:?},\n    )\n}}\n"
    )
}

/// What the renderer source `source` runs, as `parts` (holding it, [`Parts::of`]) derives it:
/// its part, that part's digest, and the parts it runs, its own first.
pub fn source(parts: &Parts, source: &Path) -> (String, String, Vec<String>) {
    let part = source_part(source);
    let digest = parts.found.get(&part).map_or(String::new(), |(d, _)| d.clone());
    let runs = parts.runs(&part);
    (part, digest, runs)
}

/// What each of the renderer sources `paths` runs ([`source`]), as Rust: `own(K)` giving that of
/// the one at `K` (`mr_parts::host::Own`).
pub fn written_sources(parts: &Parts, paths: &[&Path]) -> String {
    let mut arms = String::new();
    for (k, path) in paths.iter().enumerate() {
        let (part, digest, runs) = source(parts, path);
        let runs: Vec<String> = runs.iter().map(|r| format!("{r:?}.into()")).collect();
        let own = format!("part: {part:?}.into(), digest: {digest:?}.into(), runs: vec![{}]", runs.join(", "));
        arms.push_str(&format!("        {k} => mr_parts::host::Own {{ {own} }},\n"));
    }
    format!(
        "/// What the nodes the renderer at `of` defines run, as the build derived it.\n\
         fn own(of: usize) -> mr_parts::host::Own {{\n    match of {{\n{arms}        \
         _ => unreachable!(\"no renderer is at {{of}}\"),\n    }}\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ends_and_where_a_checkout_lies_change_no_digest() {
        let unix = vec![("nodes/a/mod.rs".to_string(), compared(b"fn a() {}\nfn b() {}\n".to_vec()))];
        let windows = vec![("nodes/a/mod.rs".to_string(), compared(b"fn a() {}\r\nfn b() {}\r\n".to_vec()))];
        assert_eq!(digest(&unix), digest(&windows));
        let other = vec![("nodes/a/mod.rs".to_string(), compared(b"fn a() {}\nfn c() {}\n".to_vec()))];
        assert_ne!(digest(&unix), digest(&other));
        let moved = vec![("nodes/b/mod.rs".to_string(), unix[0].1.clone())];
        assert_ne!(digest(&unix), digest(&moved), "a file's name is part of what it is");
        let base = Path::new("/a/checkout");
        assert_eq!(relative(&base.join("edges").join("image").join("mod.rs"), base), "edges/image/mod.rs");
    }

    #[test]
    fn the_paths_named_are_found_in_groups_and_beside_words() {
        let text = "use crate::{blend, edges::{self, made::Made, made_up}};\n\
                    let x = crate::FAR; // see mr_parts::narrowing::{Unchanged::<V>}\n\
                    my_crate::not_this(); \"crate::grid::cells\"";
        let named = named(text);
        let want: [&[&str]; 7] = [
            &["blend"], &["edges"], &["edges", "made", "Made"], &["edges", "made_up"], &["FAR"],
            &["grid", "cells"], &["narrowing", "Unchanged"],
        ];
        for path in want {
            assert!(named.iter().any(|n| n == path), "{path:?} in {named:?}");
        }
        assert!(!named.iter().any(|n| n[0] == "not_this"), "{named:?}");
    }

    #[test]
    fn a_path_names_the_longest_part_it_leads_to() {
        let known = ["edges/e", "edges/e/generators/g", "src/grid", ROOT].map(String::from);
        let part = |text: &str| part_named(&named(text)[0], &["edges", "nodes"], &known);
        assert_eq!(part("crate::edges::e::generators::g::technique()"), "edges/e/generators/g");
        assert_eq!(part("crate::edges::e::generators::h::technique()"), "edges/e");
        assert_eq!(part("crate::edges::e::Pose"), "edges/e");
        assert_eq!(part("crate::grid::cells"), "src/grid");
        assert_eq!(part("crate::edges::other"), ROOT);
        assert_eq!(part("crate::FAR"), ROOT);
    }

    #[test]
    fn a_part_runs_what_it_names_and_they_name() {
        let mut parts = Parts::default();
        let mut put = |name: &str, uses: &[&str]| {
            parts.found.insert(name.into(), ("0".into(), uses.iter().map(|u| u.to_string()).collect()));
        };
        put("nodes/a", &["src/m", CORE]);
        put("src/m", &["edges/e", CORE]);
        put("edges/e", &[CORE]);
        put("nodes/b", &[CORE]);
        put(CORE, &[]);
        assert_eq!(parts.runs("nodes/a"), ["nodes/a", "edges/e", CORE, "src/m"]);
        assert_eq!(parts.runs("nodes/b"), ["nodes/b", CORE]);
    }
}
