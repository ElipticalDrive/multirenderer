//! The binding tests of `docs/architecture/` ("Keeping to this document") that the
//! skeleton can already state:
//! - code outside a part's directory never names it (an edge type may be named by nodes
//!   and node types, an API by nodes and edge types, which state their code per API, a
//!   node type by the nodes of that type, for code they share);
//! - the core names no image, colour, screen or pixel: no word of its source, comments
//!   included, says one (an image's size is a value at an input node; grids are sized by values).
//! - the parts of the system (library, builder, editor, pipelines) name each other only the way
//!   they may, but for what is recorded, which only falls.
//!
//! A renderer written as a Rust program (`pipelines/`) says nodes by their Rust values, and by
//! name where text comes in (`naming::PIPELINES`); so does test code, which states pipelines.
//!
//! "Names" means, in code (comments and text for people left out, `naming::code_of`): the
//! string `"name"`, or `name` joined to a path by `::`.
//! That adding a part is adding its directory is shown in `added_parts.rs`, which builds a copy
//! of the tree. The fixture parts are read from `tests/fixtures/` by directory, so this file names none.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use crate::naming;
use mr_testing::Scratch;
use naming::{PARTS, Part, SKIP, code_of, files, parts, root, said, violations};

/// Files of a copy by their path, each with the file it copies.
type Files = BTreeMap<PathBuf, PathBuf>;

/// The files under `from` (at the top, [`SKIP`] left out) by their path below `to`, into
/// `files`, and the directories into `dirs`.
fn wanted(from: &Path, to: &Path, top: bool, files: &mut Files, dirs: &mut BTreeSet<PathBuf>) {
    dirs.insert(to.to_path_buf());
    for e in fs::read_dir(from).unwrap().flatten() {
        let name = e.file_name();
        if top && SKIP.contains(&name.to_str().unwrap_or_default()) {
            continue;
        }
        if e.path().is_dir() {
            wanted(&e.path(), &to.join(&name), false, files, dirs);
        } else {
            files.insert(to.join(&name), e.path());
        }
    }
}

/// What lies under `dir` and is neither in `files` nor `dirs`, removed.
fn unwanted(dir: &Path, files: &Files, dirs: &BTreeSet<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if dirs.contains(&path) && path.is_dir() {
            unwanted(&path, files, dirs);
        } else if path.is_dir() {
            fs::remove_dir_all(&path).unwrap();
        } else if !files.contains_key(&path) {
            fs::remove_file(&path).unwrap();
        }
    }
}

/// A copy of the tree under `target/binding/<what>`, the fixture parts laid over its library,
/// made equal to them file by file: a file already holding the same bytes is left as it was, so
/// the build of the copy (`adding_parts_touches_only_their_files`) finds new what changed since
/// its last run and nothing else (copied anew, every crate of the workspace and the vendored
/// crate it patches were built again on each run, 60 s of CPU); a file in neither is
/// removed.
pub(crate) fn tree_copy(what: &str) -> Scratch {
    let held = Scratch::kept(&format!("tree-{what}"));
    let dir = held.to_path_buf();
    let (mut files, mut dirs) = (BTreeMap::new(), BTreeSet::new());
    wanted(&root(), &dir, true, &mut files, &mut dirs);
    let fixtures = root().join(PARTS).join("tests/fixtures");
    wanted(&fixtures, &dir.join(PARTS), false, &mut files, &mut dirs);
    for d in &dirs {
        if !d.is_dir() {
            let _ = fs::remove_file(d);
            fs::create_dir_all(d).unwrap();
        }
    }
    unwanted(&dir, &files, &dirs);
    for (to, from) in &files {
        if fs::read(to).ok() != Some(fs::read(from).unwrap()) {
            fs::copy(from, to).unwrap();
        }
    }
    held
}

#[test]
fn no_part_named_outside_itself() {
    let v = violations(&root());
    assert!(v.is_empty(), "{}", v.join("\n"));
}

/// The mark `scripts/new_node.py` leaves at each place of a copy still to be rewritten.
const TO_REWRITE: &str = concat!("// NEW", "(");

/// The places in the Rust files and the JSON under `dir` still marked [`TO_REWRITE`].
fn marked_in(dir: &Path) -> Vec<String> {
    let mut all = vec![];
    files(dir, true, &mut all);
    let marked = |f: &PathBuf| {
        let text = fs::read_to_string(f).unwrap_or_default();
        let at = text.lines().enumerate().filter(|(_, l)| l.contains(TO_REWRITE));
        at.map(|(n, _)| format!("{}:{}: a place of a copied part, still to be rewritten", said(f), n + 1)).collect::<Vec<_>>()
    };
    all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs" || e == "json")).flat_map(marked).collect()
}

#[test]
fn no_copied_part_is_left_to_be_rewritten() {
    let left = marked_in(&root());
    assert!(left.is_empty(), "{}", left.join("\n"));
    let planted = Scratch::new("binding-marked");
    fs::write(planted.join("planted.rs"), format!("{TO_REWRITE}x) code: rewrite\nfn x() {{}}\n")).unwrap();
    assert_eq!(marked_in(&planted).len(), 1);
}

/// The parts of the copy `tree` ([`tree_copy`]) that are the fixtures'.
pub(crate) fn added(tree: &Path) -> Vec<Part> {
    let fixtures = root().join(PARTS).join("tests/fixtures");
    let theirs = |p: &Part| fixtures.join(p.code().strip_prefix(tree.join(PARTS)).unwrap()).is_file();
    parts(tree).into_iter().filter(theirs).collect()
}

#[test]
fn naming_a_part_outside_it_is_caught() {
    let tree = tree_copy("leak");
    let added = added(&tree);
    // Each fixture part named from the core in code, once by path and once by a string that
    // is its name; and in text, which is not code: a comment of each kind and a sentence for
    // people (escapes, a raw string and character literals around it read as Rust reads them).
    for (i, Part { kind, name, .. }) in added.iter().enumerate() {
        fs::write(
            tree.join(format!("crates/mr-core/src/leak{i}.rs")),
            format!("// {name}\n/* a {name} */\nuse crate::{kind}::{name};\n"),
        )
        .unwrap();
        fs::write(
            tree.join(format!("src/leak{i}.rs")),
            format!(
                "const S: &str = \"a \\\"field\\\" of {kind}::{name}\";\n\
                 const R: &str = r#\"of \"{name}\"\"#;\nconst Q: [char; 2] = ['\\'', '\"'];\n\
                 const N: &str = \"{name}\";\n"
            ),
        )
        .unwrap();
    }
    let v = violations(&tree);
    assert_eq!(v.len(), 2 * added.len(), "{}", v.join("\n"));
}

/// A node type's module is named by a node of that type and by no node of another:
/// a tree of one node type and two nodes naming it, one of its type, one not.
#[test]
fn a_node_type_is_named_by_its_nodes_alone() {
    let tree = Scratch::new("binding-types");
    for (file, text) in [
        ("nodes/kind_a/contract.rs", "pub fn shared() {}\n"),
        ("nodes/kind_b/contract.rs", "pub fn shared() {}\n"),
        ("nodes/kind_a/of_a.rs", "use crate::nodes::kind_a::shared;\n"),
        ("nodes/kind_b/of_b.rs", "use crate::nodes::kind_a::shared;\n"),
        ("nodes/kind_a/of_a.json", "{}\n"),
        ("nodes/kind_b/of_b.json", "{}\n"),
        // A generator, by nodes and the edge type listing it; a reference by none.
        ("nodes/kind_a/generators/makes/mod.rs", "pub fn made() {}\n"),
        ("nodes/kind_a/generators/makes.json", "{}\n"),
        ("nodes/kind_a/references/plain.rs", "pub fn plain() { crate::nodes::kind_a::generators::makes::made() }\n"),
        ("nodes/kind_a/references/plain.json", "{}\n"),
        ("worlds/other/mod.rs", "fn f() { crate::nodes::kind_a::generators::makes::made() }\n"),
        ("nodes/kind_a/reaches.rs", "use super::references::plain::plain;\n"),
        ("nodes/kind_a/reaches.json", "{}\n"),
        ("edges/lists/mod.rs", "const G: &[&str] = &[\"makes\", \"plain\"];\n"),
    ] {
        let file = tree.join(PARTS).join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let mut v = violations(&tree);
    v.sort();
    let named = |f: &str, what: &str| format!("crates/mr-parts/{f} names {what}");
    assert_eq!(v, [
        named("edges/lists/mod.rs", "node/plain"), named("nodes/kind_a/reaches.rs", "node/plain"), named("nodes/kind_b/of_b.rs", "nodes/kind_a"),
        named("worlds/other/mod.rs", "node/makes"), named("worlds/other/mod.rs", "nodes/kind_a"),
    ]);
}

/// A renderer written as a Rust program says its nodes' names to the pipeline it builds,
/// and reaches into none by path, as test code does; the same words elsewhere are a violation.
#[test]
fn a_pipelines_code_names_nodes_only_as_a_written_one_does() {
    let tree = Scratch::new("binding-pipelines");
    for (file, text) in [
        ("nodes/some_type/some_part.rs", "pub fn shared() {}\n"),
        ("nodes/some_type/some_part.json", "{}\n"),
        ("pipelines/says.rs", "fn compiled(s: &Pipeline) { s.add(\"some_part\".parse::<Nodes>().unwrap()); }\n"),
        ("pipelines/reaches.rs", "use mr_parts::nodes::some_type::some_part::shared;\n"),
        ("src/says.rs", "fn compiled(s: &Pipeline) { s.add(\"some_part\".parse::<Nodes>().unwrap()); }\n"),
        ("tests/says.rs", "fn compiled(s: &Pipeline) { s.add(\"some_part\".parse::<Nodes>().unwrap()); }\n"),
        ("tests/reaches.rs", "use mr_parts::nodes::some_type::some_part::shared;\n"),
        ("pipelines/places.rs", "use mr_parts::parts::SomeType::{Other, SomePart};\n"),
        ("src/places.rs", "fn compiled(s: &Pipeline) { s.add(mr_parts::parts::SomeType::SomePart); }\n"),
        ("src/groups.rs", "use mr_parts::parts::SomeType::{Other, SomePart};\n"),
        ("nodes/some_type/uses.rs", "fn c() { crate::parts::SomeType::Other; crate::parts::SomeType::SomePart.name() }\n"),
        ("nodes/some_type/uses.json", "{ \"reference\": \"references/some_part\" }\n"),
        ("src/others.rs", "use mr_parts::parts::{SomePart, SomeType::SomePartOther};\n"),
    ] {
        let file = tree.join(PARTS).join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let mut v = violations(&tree);
    v.sort();
    let named = |f: &str| format!("crates/mr-parts/{f} names node/some_part");
    assert_eq!(v, [named("nodes/some_type/uses.rs"), named("pipelines/reaches.rs"), named("src/groups.rs"), named("src/places.rs"), named("src/says.rs"), named("tests/reaches.rs")]);
}

/// The words the core never says (lower case), with what each would name.
const NOT_IN_CORE: &[&str] = &["screen", "image", "colour", "color", "rgb", "pixel"];

/// The places in the source files under `dir` saying one of [`NOT_IN_CORE`]: file, line, word.
fn said_in(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut all = vec![];
    files(dir, false, &mut all);
    for file in all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        for (n, line) in fs::read_to_string(file).unwrap_or_default().lines().enumerate() {
            let lower = line.to_lowercase();
            for w in NOT_IN_CORE.iter().filter(|w| lower.contains(*w)) {
                out.push(format!("{}:{}: {w}", said(file), n + 1));
            }
        }
    }
    out
}

#[test]
fn the_core_names_no_image_colour_screen_or_pixel() {
    let core = root().join("crates/mr-core/src");
    let said = said_in(&core);
    assert!(said.is_empty(), "the core says:\n{}", said.join("\n"));
    // Caught when said.
    let planted = Scratch::new("binding-core");
    fs::write(planted.join("planted.rs"), "// the Screen of a run\n").unwrap();
    assert_eq!(said_in(&planted).len(), 1);
}

/// The device slots the APIs reach, without their numbers: what the core never says as a string.
/// Devices are generic, and every rule of the core is stated over devices and APIs, never for one.
const NO_DEVICE_IN_CORE: &[&str] = &["cpu", "gpu"];

/// The places in the non-test code under `dir` naming a device slot ([`NO_DEVICE_IN_CORE`], with
/// its number or without) as a string of its own: file, line, slot.
fn devices_named_in(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut all = vec![];
    files(dir, false, &mut all);
    for file in all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let tests = |c: std::path::Component| c.as_os_str() == "tests" || c.as_os_str() == "tests.rs";
        if file.components().any(tests) {
            continue;
        }
        let code = without_test_items(&code_of(&fs::read_to_string(file).unwrap_or_default()));
        for (n, line) in code.lines().enumerate() {
            for literal in line.split('"').skip(1).step_by(2) {
                let slot = literal.trim_end_matches(|c: char| c.is_ascii_digit());
                if NO_DEVICE_IN_CORE.contains(&slot) {
                    out.push(format!("{}:{}: {literal}", said(file), n + 1));
                }
            }
        }
    }
    out
}

#[test]
fn the_core_names_no_device() {
    let named = devices_named_in(&root().join("crates/mr-core/src"));
    assert!(named.is_empty(), "the core names a device:\n{}", named.join("\n"));
    // Caught when named, with a number too; not in a comment, a sentence or a test.
    let planted = Scratch::new("binding-core-device");
    let code = "fn f(d: &str) -> bool { d == \"gpu\" || d == \"cpu1\" } // \"gpu\"\n\
                const S: &str = \"on the gpu\";\n#[cfg(test)]\nmod t { const D: &str = \"gpu\"; }\n";
    fs::write(planted.join("planted.rs"), code).unwrap();
    assert_eq!(devices_named_in(&planted).len(), 2);
}

/// The number written first in `text`, blanks before it left out, if one is.
fn numbered(text: &str) -> bool {
    text.trim_start().starts_with(|c: char| c.is_ascii_digit())
}

/// The places in the code under `dir` where a number stands for an input or an output: in a fact of
/// a function (`input: 1`, `port: 0`) or first in a call of `io` (`io.read(1)`): file, line.
fn ports_numbered_in(dir: &Path) -> Vec<String> {
    let mut all = vec![];
    files(dir, false, &mut all);
    all.retain(|f| f.extension().is_some_and(|e| e == "rs"));
    let mut out = vec![];
    for file in &all {
        let code = code_of(&fs::read_to_string(file).unwrap_or_default());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let whole = |at: usize| !code[..at].ends_with(word);
        let after = |what: &'static str| code.match_indices(what).filter(|&(at, _)| whole(at)).map(|(at, _)| at + what.len()).collect::<Vec<_>>();
        let facts = ["input", "port"].map(after).concat().into_iter().filter(|&at| code[at..].trim_start().strip_prefix(':').is_some_and(numbered));
        let calls = after("io.").into_iter().filter(|&at| {
            let call = code[at..].trim_start_matches(word);
            // The type it is called for goes before what it is called with.
            let given = if call.starts_with("::<") { call.find(">(").map(|k| &call[k + 1..]) } else { Some(call) };
            given.and_then(|g| g.strip_prefix('(')).is_some_and(numbered)
        });
        out.extend(facts.chain(calls).map(|at| format!("{}:{}", said(file), code[..at].matches('\n').count() + 1)));
    }
    out.sort();
    out
}

/// A part names its inputs and outputs by their roles ([`mr_core::Role`]), wherever it states what
/// its functions read and write and wherever its nodes' code does so.
#[test]
fn no_number_names_an_input_or_an_output() {
    let of = |dir: &str| ports_numbered_in(&root().join(PARTS).join(dir));
    let numbered = ["nodes", "edges", "worlds", "src"].map(of).concat();
    assert!(numbered.is_empty(), "an input or an output named by a number, not by its role:\n{}", numbered.join("\n"));
    // Caught when named so, in each fact and each call; not in a comment, nor where a role names it.
    let planted = Scratch::new("binding-numbered");
    let code = "// io.read(0), input: 0\nfn f(io: &mut Io) {\n    let r = Read::Input { input: 1, how };\n    let w = Write::Output { port:\n 0, how };\n    \
                io.write::<Vec<u32>>(0, vec![]);\n    io.read(In::x);\n    let (input, port) = (io.read(2), In::x.read(how));\n}\n";
    fs::write(planted.join("planted.rs"), code).unwrap();
    let lines: Vec<String> = ports_numbered_in(&planted).iter().map(|p| p.rsplit(':').next().unwrap_or_default().to_string()).collect();
    assert_eq!(lines, ["3", "4", "6", "8"]);
}

/// The places in the code under `dir` where a pipeline is said by text the source holds: a node placed
/// by the literal of its name (`.instance("name")`), or, but in `roles_by_text`, one of its inputs
/// read by one (`.read("port", from)`, `.read_each("port", from)`): file, line.
fn said_by_text_in(dir: &Path, roles_by_text: &[&str]) -> Vec<String> {
    let mut all = vec![];
    files(dir, true, &mut all);
    all.retain(|f| f.extension().is_some_and(|e| e == "rs"));
    let mut out = vec![];
    for file in &all {
        let code = code_of(&fs::read_to_string(file).unwrap_or_default());
        let instances_alone = roles_by_text.iter().any(|b| file.starts_with(dir.join(b)));
        // What follows the literal a call is first given, where it is given one.
        let after = |at: usize| code[at..].trim_start().strip_prefix('(')?.trim_start().strip_prefix('"')?.split_once('"').map(|(_, rest)| rest.trim_start());
        for (call, of_two) in [(".instance", false), (".read", true), (".read_each", true)] {
            if of_two && instances_alone {
                continue;
            }
            let given = code.match_indices(call).filter(|(at, _)| after(at + call.len()).is_some_and(|rest| !of_two || rest.starts_with(',')));
            out.extend(given.map(|(at, _)| format!("{}:{}", said(file.strip_prefix(dir).unwrap()), code[..at].matches('\n').count() + 1)));
        }
    }
    out.sort();
    out
}

/// A node is placed by its value and its inputs and outputs are named by their roles, in pipelines,
/// tests and the crates' own code: text becomes either where it comes in alone
/// (`pipeline::resolved`).
#[test]
fn no_pipeline_is_said_by_text_in_the_source() {
    // The core's own tests, in its source, name a role by its text.
    let text = said_by_text_in(&root(), &["crates/mr-core/src"]);
    assert!(text.is_empty(), "a node instance or a port said by a literal, not by its value or its role:\n{}", text.join("\n"));
    // Caught in each call; not in a comment or a text, a read of one argument, nor where a value says it.
    let planted = Scratch::new("binding-text");
    let code = "// s.instance(\"a\")\nfn f(s: &Pipeline) {\n    let a = s.instance(\"a\");\n    a.read(\n        \"in\", a.out(Out::out));\n    \
                a.read_each(\"in\", []);\n    let t = \"say s.instance(a)\";\n    data.read(\"ab\");\n    s.add(X::A).read(In::r#in, t);\n}\n";
    fs::write(planted.join("planted.rs"), code).unwrap();
    assert_eq!(said_by_text_in(&planted, &[]), ["planted.rs:3", "planted.rs:4", "planted.rs:6"]);
    assert_eq!(said_by_text_in(&planted, &["planted.rs"]), ["planted.rs:3"], "a role alone may be said by text there");
}

/// What a part never reaches for: files, the environment, the clock and the network. Camera, time
/// and the world enter through the boundary, and nothing reaches a node by another route; what a
/// part wants of the world it says over the world's edge.
const NOT_IN_A_PART: &[&str] =
    &["std::fs", "std::env", "std::time", "std::net", "SystemTime", "Instant", "wgpu"];

/// The text with every item under `#[cfg(test)]` (up to its `;` or its closing brace) blanked,
/// the lines kept.
fn without_test_items(code: &str) -> String {
    let mut c: Vec<char> = code.chars().collect();
    let attr: Vec<char> = "#[cfg(test)]".chars().collect();
    let mut i = 0;
    while i + attr.len() <= c.len() {
        if c[i..i + attr.len()] != attr[..] {
            i += 1;
            continue;
        }
        let (mut j, mut depth) = (i + attr.len(), 0);
        while j < c.len() {
            match c[j] {
                '{' => depth += 1,
                '}' => depth -= 1,
                ';' if depth == 0 => break,
                _ => {}
            }
            if depth == 0 && c[j] == '}' {
                break;
            }
            j += 1;
        }
        for k in i..(j + 1).min(c.len()) {
            if c[k] != '\n' {
                c[k] = ' ';
            }
        }
        i = j + 1;
    }
    c.into_iter().collect()
}

/// The paths a `use` tree names, groups expanded (`std::{fs, io::{self}}` is `std::fs` and
/// `std::io::self`); spaces around `::`, braces and commas are already removed.
fn use_paths(tree: &str) -> Vec<String> {
    let (mut items, mut depth, mut from) = (vec![], 0, 0);
    for (i, ch) in tree.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                items.push(&tree[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    items.push(&tree[from..]);
    let mut out = vec![];
    for item in items.into_iter().filter(|i| !i.is_empty()) {
        match item.find('{') {
            Some(open) => {
                let inner = &item[open + 1..item.rfind('}').unwrap_or(item.len())];
                out.extend(use_paths(inner).into_iter().map(|p| format!("{}{p}", &item[..open])));
            }
            None => out.push(item.split(" as ").next().unwrap_or(item).to_string()),
        }
    }
    out
}

/// The `use` statements of the code: the line each starts on and the paths it names.
fn imports_of(code: &str) -> Vec<(usize, Vec<String>)> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = vec![];
    for (at, _) in code.match_indices("use ") {
        if code[..at].ends_with(ident) {
            continue;
        }
        let Some(end) = code[at..].find(';') else { continue };
        let mut tree = code[at + 4..at + end].split_whitespace().collect::<Vec<_>>().join(" ");
        for glue in ["::", "{", "}", ","] {
            tree = tree.replace(&format!(" {glue}"), glue).replace(&format!("{glue} "), glue);
        }
        let line = code[..at].matches('\n').count() + 1;
        out.push((line, use_paths(tree.trim_start_matches("::"))));
    }
    out
}

/// The places in the non-test code under `dir` (a file's code ends at its `#[cfg(test)]`) saying
/// one of [`NOT_IN_A_PART`] as a whole word: one sentence each, naming file, line, word and why.
fn reached_in(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut all = vec![];
    files(dir, false, &mut all);
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    for file in all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        // Test code: a directory `tests/`, or the procedures at the root of `nodes/`.
        if file.components().any(|c| c.as_os_str() == "tests") || file.parent().is_some_and(|d| d.ends_with("mr-parts/nodes")) {
            continue;
        }
        let text = fs::read_to_string(file).unwrap_or_default();
        let code = without_test_items(&code_of(&text));
        let why = "a part reaches nothing past the boundary (camera, time and the world enter \
                   through it, and what a part wants of the world it says over the world's edge)";
        for (n, paths) in imports_of(&code) {
            for w in NOT_IN_A_PART.iter().filter(|w| w.contains("::")) {
                if paths.iter().any(|p| p == w || p.starts_with(&format!("{w}::"))) {
                    out.push(format!("{}:{n}: {w}: {why}", said(file)));
                }
            }
        }
        for (n, line) in code.lines().enumerate() {
            for w in NOT_IN_A_PART {
                let whole = line.match_indices(w).any(|(i, _)| {
                    !line[..i].ends_with(ident) && !line[i + w.len()..].starts_with(ident)
                });
                if whole {
                    out.push(format!("{}:{}: {w}: {why}", said(file), n + 1));
                }
            }
        }
    }
    out
}

#[test]
fn no_part_reaches_for_files_the_environment_the_clock_or_the_network() {
    for kind in ["nodes", "edges"] {
        let said = reached_in(&root().join(PARTS).join(kind));
        assert!(said.is_empty(), "{kind} reach past the boundary:\n{}", said.join("\n"));
    }
    // Caught when reached: a node reading the clock.
    let planted = Scratch::new("binding-clock");
    fs::create_dir_all(planted.join("grain")).unwrap();
    fs::write(
        planted.join("grain/mod.rs"),
        "fn jitter() -> u64 { std::time::Instant::now().elapsed().as_nanos() as u64 }\n\
         #[cfg(test)]\nmod tests { fn t() { let _ = std::fs::read(\"x\"); } }\n",
    )
    .unwrap();
    let named = reached_in(&planted);
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(named.iter().all(|m| m.contains("grain/mod.rs:1:") && m.contains("past the boundary")));
    assert!(named.iter().any(|m| m.contains("std::time")) && named.iter().any(|m| m.contains("Instant")));
    // Caught when imported in a group, nested or over lines; an item under cfg(test) is skipped
    // and the code after it is not; the graphics API is not a part's either.
    let planted = Scratch::new("binding-grouped");
    fs::create_dir_all(planted.join("grain")).unwrap();
    fs::write(
        planted.join("grain/mod.rs"),
        "use std::{fs, sync::Arc};\n\
         use std::{\n    sync::Mutex,\n    io::{self, Read},\n    net::{TcpStream},\n};\n\
         #[cfg(test)]\nuse std::env;\n\
         #[cfg(test)]\nmod tests {\n    use std::time::Duration;\n}\n\
         use std::{sync::mpsc, env as vars};\n\
         fn device(d: &wgpu::Device) {}\n\
         use std::{io::{Write}, sync::Arc as Shared};\n",
    )
    .unwrap();
    let named = reached_in(&planted);
    let at = |line: &str, w: &str| named.iter().any(|m| m.contains(&format!("mod.rs:{line}: {w}:")));
    assert!(at("1", "std::fs") && at("2", "std::net") && at("13", "std::env"), "{named:?}");
    assert!(at("14", "wgpu"), "{named:?}");
    assert_eq!(named.len(), 4, "{named:?}");
}

/// The script making a new part knows every kind of part the library finds
/// (`mr_parts::KINDS`, which the build script writes from its own list).
#[test]
fn the_new_part_script_knows_every_kind_of_part() {
    let script = fs::read_to_string(root().join("scripts/new_node.py")).unwrap();
    let line = script.lines().find(|l| l.starts_with("KINDS = ")).expect("KINDS in scripts/new_node.py");
    let mut said: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
    let mut kinds = mr_parts::KINDS.to_vec();
    said.sort();
    kinds.sort();
    assert_eq!(said, kinds, "scripts/new_node.py: {line}");
}

/// No more than is recorded crosses a line between the library, the builder, the editor and the
/// pipelines the wrong way, nor from what defines a part to any of them (`scripts/parting.py`); and
/// the script finds a wrong use planted.
#[test]
fn no_part_of_the_system_names_more_of_another_than_is_recorded() {
    for asked in ["--self-check", "--check"] {
        let ran = std::process::Command::new("python3").arg(root().join("scripts/parting.py")).arg(asked).output();
        let Ok(out) = ran else { return eprintln!("SKIPPED: no python3 runs here") };
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}

/// What a test names a scratch file's place by past [`mr_testing::Scratch`]: a directory every
/// run of a tree, or of the machine, shares. Split, so this file does not say them.
const SHARED_PLACES: &[&str] = &[concat!("CARGO_TARGET_", "TMPDIR"), concat!("temp_", "dir"), concat!("\"target", "/"), concat!("/target", "/"), concat!("\"target", "\")")];

/// The lines of the source files under `dir` naming one of [`SHARED_PLACES`] or the directory
/// every run shares ([`mr_testing::shared_dir`]), file and line, the exempt left out: what
/// is shared on purpose and a build's cache, each by its file and what its line says.
fn shared_places_in(dir: &Path) -> Vec<String> {
    let exempt: [(&str, &str); 4] = [
        // Files named by what they hold, written beside and moved into place.
        ("crates/mr-editor/tests/common/mod.rs", concat!("shared_", "dir(\"sources\")")),
        // The cache of the builds of the tree's copies.
        ("crates/mr-parts/tests/added_parts.rs", concat!("\"target", "/binding/build\"")),
        // No test: the check of a build, in a directory of its process and call.
        ("crates/mr-parts/apis/scalar/mod.rs", concat!("temp_", "dir")),
        // No test: where the machine's processes share their tokens, on purpose.
        ("crates/mr-core/src/cores.rs", concat!("temp_", "dir")),
    ];
    let shared = concat!("shared_", "dir(");
    let mut all = vec![];
    files(dir, false, &mut all);
    let mut out = vec![];
    for file in all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let name = file.strip_prefix(root()).unwrap_or(file).display().to_string().replace('\\', "/");
        // The helper itself, and where it is handed on.
        if name.starts_with("crates/mr-seeded/") {
            continue;
        }
        for (n, line) in fs::read_to_string(file).unwrap_or_default().lines().enumerate() {
            let names = SHARED_PLACES.iter().any(|p| line.contains(p)) || line.contains(shared);
            if names && !exempt.iter().any(|(f, what)| name == *f && line.contains(what)) {
                out.push(format!("{name}:{}", n + 1));
            }
        }
    }
    out
}

#[test]
fn no_test_writes_its_scratch_files_where_another_run_does() {
    let named: Vec<String> = ["crates", "src", "tests"].iter().flat_map(|d| shared_places_in(&root().join(d))).collect();
    assert!(named.is_empty(), "a scratch file's place is `mr_testing::Scratch`:\n{}", named.join("\n"));
    // Caught when named.
    let planted = Scratch::new("binding-shared-places");
    let code: String = SHARED_PLACES.iter().map(|p| format!("let dir = {p}x;\n")).collect();
    fs::write(planted.join("planted.rs"), code + "let dir = Scratch::new(\"own\");\n").unwrap();
    assert_eq!(shared_places_in(&planted).len(), SHARED_PLACES.len());
}
