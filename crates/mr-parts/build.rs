//! Finds the library parts: every directory under `nodes/` is a node type, declared by its
//! `contract.rs` (`pub fn node_type() -> mr_core::NodeType`), and holds its nodes, each a file or a
//! directory with a JSON beside it, where it lies saying what it is (`build/nodes.rs`); every
//! directory under `edges/`, `apis/` and `worlds/` with a `mod.rs` is one, named by its directory.
//! Adding a part is adding its files; no other file lists it. A node's code has `pub fn node() ->
//! mr_core::Node`, and it is a Rust value in its type's enum (`src/parts.rs`); an edge type's
//! `pub fn edge_type() -> crate::EdgeType`, which names the generators making its values; an API's
//! has `pub fn api() -> mr_core::ApiDecl` and `pub fn painting() ->
//! Option<crate::paint::Painting>`; a world's `pub fn world() ->
//! crate::World` (worlds are the pipeline's, not the library's: not in `PARTS`). Each is called by
//! the code written here, so one missing or not `pub` does not build. Beside the parts, every
//! `pipelines/<name>.rs` is a renderer written as a pipeline's code:
//! a module whose struct `Renderer` builds it (`mr_core::pipeline::Build`).
use nodes::camel;
use std::{env, fmt::Write as _, fs, path::Path};

// Shared with a host's build script (`src/host.rs`), whose part of it this one does not use.
#[allow(dead_code)]
#[path = "build/code.rs"]
mod code;
// Shared likewise.
#[allow(dead_code)]
#[path = "build/nodes.rs"]
mod nodes;

fn main() {
    compiler();
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = Path::new(&manifest);
    let mut code = String::new();
    // Each part's line, by its kind and name.
    let mut list: Vec<(usize, String, String)> = vec![];
    let laid = nodes::Read::of(root, None);
    nodes::held(&laid);
    let (mut nodes, mut types, mut apis, mut edges) = (String::new(), String::new(), String::new(), String::new());
    let (mut paintings, mut worlds, mut linked) = (String::new(), String::new(), String::new());
    let out = env::var("OUT_DIR").unwrap();
    // The kinds of part listed, in the list's order.
    let kinds = ["EdgeType", "Node", "NodeType", "Api"];
    let part = |name: &str, kind: &str| {
        let at = kinds.iter().position(|k| *k == kind).unwrap();
        (at, name.to_string(), format!("    mr_core::LibraryPart {{ name: {name:?}, kind: mr_core::LibraryPartKind::{kind} }},\n"))
    };
    let dirs = ["edges", "nodes", "apis", "worlds"];
    for dir in dirs {
        writeln!(code, "pub mod {dir} {{").unwrap();
        writeln!(linked, "mod {dir} {{").unwrap();
        let base = root.join(dir);
        println!("cargo::rerun-if-changed={}", base.display());
        let names = match dir {
            "nodes" => laid.types.keys().cloned().collect(),
            _ => code::names(&base, |p| p.join("mod.rs").is_file()),
        };
        for name in names {
            if !nodes::module_name(&name) {
                panic!("part directory `{dir}/{name}`: a name is lower snake case (it becomes a module)");
            }
            if dir == "nodes" {
                // What tests the type as another crate sees the library.
                let linking: String = laid.types[&name].tests.iter().map(|(n, f)| format!("        #[path = {:?}]\n        mod {n};\n", f.display().to_string())).collect();
                if !linking.is_empty() {
                    writeln!(linked, "    mod {name} {{\n{linking}    }}").unwrap();
                }
                code.push_str(&nodes::module(&laid, &name, "crate"));
                writeln!(types, "            ({name:?}, nodes::{name}::node_type as fn() -> mr_core::NodeType),").unwrap();
                list.push(part(&name, "NodeType"));
                for f in laid.nodes(Some(&name)) {
                    writeln!(nodes, "            ({:?}, mr_core::node_maker(nodes::{})),", f.name, nodes::declared(f)).unwrap();
                    list.push(part(&f.name, "Node"));
                }
                continue;
            }
            let tests = base.join(&name).join("linked.rs");
            if tests.is_file() {
                writeln!(linked, "    #[path = {:?}]\n    mod {name};", tests.display().to_string()).unwrap();
            }
            println!("cargo::rerun-if-changed={}", base.join(&name).display());
            let path = base.join(&name).join("mod.rs").display().to_string();
            writeln!(code, "    #[path = {path:?}]\n    pub mod {name};").unwrap();
            match dir {
                "worlds" => writeln!(worlds, "    all.push(({name:?}, worlds::{name}::world()));").unwrap(),
                "apis" => {
                    writeln!(apis, "            ({name:?}, apis::{name}::api()),").unwrap();
                    writeln!(paintings, "        ({name:?}, apis::{name}::painting()),").unwrap();
                    list.push(part(&name, "Api"));
                }
                _ => {
                    writeln!(edges, "        ({name:?}, edges::{name}::edge_type()),").unwrap();
                    list.push(part(&name, "EdgeType"));
                }
            }
        }
        writeln!(code, "}}").unwrap();
        writeln!(linked, "}}").unwrap();
    }
    let mut values = String::from("nodes! {\n");
    for ty in laid.types.keys() {
        // A stem is a value too: that of whichever of its siblings fits.
        let mut names: Vec<&str> = laid.nodes(Some(ty)).map(|f| f.name.as_str()).chain(laid.stems(ty)).collect();
        names.sort();
        let names: String = names.iter().map(|n| format!(" {n} {}", camel(n))).collect();
        writeln!(values, "    {ty} {} {{{names} }}", camel(ty)).unwrap();
    }
    values.push_str("}\n");
    fs::write(Path::new(&out).join("nodes.rs"), values).unwrap();
    let mut pipelines = String::new();
    let base = root.join("pipelines");
    println!("cargo::rerun-if-changed={}", base.display());
    let mut found: Vec<_> = fs::read_dir(&base).map_or(vec![], |d| d.flatten().map(|e| e.path()).collect());
    found.retain(|p| p.extension().is_some_and(|x| x == "rs"));
    found.sort();
    writeln!(code, "mod pipelines {{").unwrap();
    for path in &found {
        let name = path.file_stem().unwrap().to_str().expect("pipeline names are UTF-8");
        let (module, path) = (name.replace('-', "_"), path.display().to_string());
        // A knob's value may lie near a constant of mathematics without being it.
        writeln!(code, "    #[allow(clippy::approx_constant)]\n    #[path = {path:?}]\n    pub mod {module};").unwrap();
        writeln!(pipelines, "        Written {{ name: {name:?}, text: include_str!({path:?}), pipeline: mr_core::pipeline::build::<pipelines::{module}::Renderer> }},").unwrap();
    }
    writeln!(code, "}}").unwrap();
    writeln!(code, "/// Every renderer written as a Rust pipeline (`pipelines/`), by name.\npub fn pipelines() -> Vec<Written> {{\n    vec![\n{pipelines}    ]\n}}").unwrap();
    list.sort();
    let list: String = list.into_iter().map(|l| l.2).collect();
    code_of(&manifest, &dirs);
    writeln!(code, "/// The directories the parts lie in: a node type's its directory of `nodes/`, with its nodes.\npub const KINDS: &[&str] = &{dirs:?};").unwrap();
    writeln!(code, "/// Every part found, edge types, then nodes, then node types, then APIs, each kind sorted by name.\npub const PARTS: &[mr_core::LibraryPart] = &[\n{list}];").unwrap();
    writeln!(code, "/// Every procedure a node may name, by its path.\npub const PROCEDURES: &[Procedure] = &[\n{}];", laid.procedures()).unwrap();
    writeln!(
        code,
        "/// The library the system uses: every node, by name, node type, edge type and API.\npub fn library() -> mr_core::Library {{\n    static CODE: std::sync::OnceLock<std::sync::Arc<mr_core::far::Code>> = std::sync::OnceLock::new();\n    let mut nodes = vec![\n{nodes}    ];\n    nodes.sort_by_key(|(name, _)| *name);\n    mr_core::Library::new(\n        nodes,\n        vec![\n{types}        ],\n        vec![\n{apis}        ],\n    )\n    .with_edges(edge_types().iter().map(|(name, t)| (*name, t.ports.clone())).collect())\n    .with_code(CODE.get_or_init(|| std::sync::Arc::new(code())).clone())\n}}"
    )
    .unwrap();
    writeln!(code, "/// How each API that does makes pictures on a window's device, by name.\npub fn paintings() -> Vec<(&'static str, paint::Painting)> {{\n    let all = [\n{paintings}    ];\n    all.into_iter().filter_map(|(name, p)| Some((name, p?))).collect()\n}}").unwrap();
    writeln!(code, "/// Every edge type as its directory declares it, by name, made once.\npub fn edge_types() -> &'static [(&'static str, EdgeType)] {{\n    static ALL: std::sync::OnceLock<Vec<(&'static str, EdgeType)>> = std::sync::OnceLock::new();\n    ALL.get_or_init(|| vec![\n{edges}    ])\n}}").unwrap();
    writeln!(code, "/// Every world the pipeline may feed input nodes with, by name.\n#[allow(clippy::vec_init_then_push)]\npub fn worlds() -> Vec<(&'static str, World)> {{\n    let mut all = vec![];\n{worlds}    all\n}}").unwrap();
    // The test of each node (`tests/nodes.rs`).
    fs::write(Path::new(&out).join("tested.rs"), laid.tested()).unwrap();
    // The parts' tests linked against the library as other crates link it (`tests/linked.rs`).
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("linked.rs"), linked).unwrap();
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("parts.rs"),
        code,
    )
    .unwrap();
}

/// Tells the library which compiler it is built with, by its path in its sysroot (`rustc.txt`): what
/// cargo runs may be a proxy that chooses one by the directory it is run in.
fn compiler() {
    println!("cargo::rerun-if-env-changed=RUSTC");
    let rustc = env::var("RUSTC").expect("cargo sets RUSTC");
    let out = std::process::Command::new(rustc).args(["--print", "sysroot"]).output().expect("rustc runs");
    let sysroot = String::from_utf8(out.stdout).expect("a UTF-8 path");
    let path = Path::new(sysroot.trim()).join("bin").join(format!("rustc{}", env::consts::EXE_SUFFIX));
    let to = Path::new(&env::var("OUT_DIR").unwrap()).join("rustc.txt");
    fs::write(to, path.to_str().expect("a UTF-8 path")).unwrap();
}

/// Writes `code.rs`: what the code of the library parts is (`build/code.rs`), the parts of the
/// kinds `kinds`, the crate's own modules and renderers, and the core, and the features it is
/// built with ([`features`]).
fn code_of(manifest: &str, kinds: &[&str]) {
    let root = Path::new(manifest);
    let core = root.join("..").join("mr-core").join("src");
    for dir in [root.join("src"), root.join("pipelines"), core.clone()] {
        println!("cargo::rerun-if-changed={}", dir.display());
    }
    let parts = code::Parts::of(root, kinds, &core, &[]);
    let written = code::written(&parts, &features(&root.join("Cargo.toml")));
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("code.rs"), written).unwrap();
}

/// The features of the manifest `manifest` (its table `[features]`) this build has on, as cargo
/// tells a build script (`CARGO_FEATURE_NAME`, upper case, `-` as `_`), sorted.
fn features(manifest: &Path) -> Vec<String> {
    let text = fs::read_to_string(manifest).unwrap_or_default();
    let table = text.lines().skip_while(|l| l.trim() != "[features]").skip(1);
    let table = table.take_while(|l| !l.trim_start().starts_with('[')).filter(|l| !l.trim_start().starts_with('#'));
    let names = table.filter_map(|l| l.split_once('='));
    let mut on: Vec<String> = names
        .map(|(n, _)| n.trim().to_string())
        .filter(|n| env::var_os(format!("CARGO_FEATURE_{}", n.to_uppercase().replace('-', "_"))).is_some())
        .collect();
    on.sort();
    on
}
