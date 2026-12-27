//! Finds the library's parts: every directory under `components/`, `nodes/`, `edges/`, `apis/` and
//! `worlds/` with a `mod.rs` is one, named by its directory. Adding a part is adding its directory;
//! no other file lists it. A component's `mod.rs` has `pub fn component() -> mr_core::Component`
//! and the line `pub type Is<'s> = ...::nodes::TYPE::NAME<'s>;` (its node type's placed node), read
//! here: it is a Rust value in that type's enum (`src/parts.rs`), which is the type it is listed as
//! of; a node type's `pub fn node_type() -> mr_core::NodeType`. A node may lie in its node type's
//! directory instead, its facts in a JSON beside its code (`build/nodes.rs`); an edge
//! type's `pub fn edge_type() -> crate::EdgeType`, and its directory may hold `generators/`, every
//! subdirectory of it with a `mod.rs` a generator
//! the type supplies (a component making its values, written as any and listed in the library with
//! the others; the type's module includes their modules, `pub mod generators { include!(...) }`, as
//! written here); an API's has `pub fn api() -> mr_core::ApiDecl` and `pub fn painting() ->
//! Option<crate::paint::Painting>`; a world's `pub fn world() ->
//! crate::World` (worlds are the program's, not the library's: not in `PARTS`). Each is called by
//! the code written here, so one missing or not `pub` does not build. Beside the parts, every
//! `programs/<name>.rs` is a renderer written as a Rust program:
//! a module whose struct `Renderer` builds it (`mr_core::structure::Build`).
use nodes::camel;
use std::{collections::BTreeMap, env, fmt::Write as _, fs, path::Path};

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
    let roots = [Path::new(&manifest)];
    let mut code = String::new();
    // Each part's line, by its kind and name.
    let mut list: Vec<(usize, String, String)> = vec![];
    let mut components = String::new();
    let laid = nodes::Read::of(Path::new(&manifest), None);
    // (One that is not there would have the build run again each time.)
    for dir in [Path::new(&manifest).join("procedures")].iter().filter(|d| d.is_dir()) {
        println!("cargo::rerun-if-changed={}", dir.display());
    }
    nodes::held(&laid);
    let mut nodes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut apis = String::new();
    let mut edges = String::new();
    let mut paintings = String::new();
    let mut types = String::new();
    let mut generators = String::new();
    let mut worlds = String::new();
    let mut linked = String::new();
    let out = env::var("OUT_DIR").unwrap();
    fs::create_dir_all(Path::new(&out).join("generators")).unwrap();
    let kinds = [
        ("edges", "EdgeType"),
        ("components", "Component"),
        ("nodes", "NodeType"),
        ("apis", "Api"),
        ("worlds", ""),
    ];
    for (at, (dir, kind)) in kinds.into_iter().enumerate() {
        writeln!(code, "pub mod {dir} {{").unwrap();
        writeln!(linked, "mod {dir} {{").unwrap();
        for root in &roots {
            let base = root.join(dir);
            println!("cargo::rerun-if-changed={}", base.display());
            let Ok(entries) = fs::read_dir(&base) else {
                continue;
            };
            let mut names: Vec<_> = entries
                .filter_map(|e| e.ok())
                .filter(|e| e.path().join("mod.rs").is_file() || laid.types.keys().any(|ty| dir == "nodes" && e.file_name() == ty.as_str()))
                .map(|e| {
                    e.file_name()
                        .into_string()
                        .expect("part directory names are UTF-8")
                })
                .collect();
            names.sort();
            for name in names {
                let ok = name.starts_with(|c: char| c.is_ascii_lowercase())
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                if !ok {
                    panic!(
                        "part directory `{dir}/{name}`: a name is lower snake case (it becomes a module)"
                    );
                }
                let path = base.join(&name).join("mod.rs");
                let tests = base.join(&name).join("linked.rs");
                if tests.is_file() {
                    writeln!(linked, "    #[path = {:?}]\n    mod {name};", tests.display().to_string())
                        .unwrap();
                }
                println!("cargo::rerun-if-changed={}", base.join(&name).display());
                let within = laid.types.contains_key(&name) && dir == "nodes";
                match within {
                    true => code.push_str(&nodes::module(&laid, &name, "crate")),
                    false => writeln!(code, "    #[path = {:?}]\n    pub mod {name};", path.display().to_string()).unwrap(),
                }
                if dir == "worlds" {
                    writeln!(worlds, "    all.push(({name:?}, worlds::{name}::world()));").unwrap();
                    continue;
                }
                let part = |name: &str, kind: &str| format!("    mr_core::Part {{ name: {name:?}, kind: mr_core::PartKind::{kind} }},\n");
                list.push((at, name.clone(), part(&name, kind)));
                if dir == "components" {
                    writeln!(components, "            ({name:?}, mr_core::component_of::<components::{name}::Is<'static>>(components::{name}::component)),").unwrap();
                    nodes.entry(stated(&path)).or_default().push(name);
                } else if dir == "nodes" {
                    writeln!(types, "            ({name:?}, nodes::{name}::node_type as fn() -> mr_core::NodeType),").unwrap();
                    let all = nodes.entry(name.clone()).or_default();
                    for f in laid.nodes(Some(&name)).filter(|_| within) {
                        let of = kinds.iter().position(|k| k.1 == "Component").unwrap();
                        list.push((of, f.name.clone(), part(&f.name, "Component")));
                        writeln!(components, "            ({:?}, mr_core::component_maker(nodes::{})),", f.name, nodes::declared(f)).unwrap();
                        all.push(f.name.clone());
                    }
                } else if dir == "apis" {
                    writeln!(apis, "            ({name:?}, apis::{name}::api()),").unwrap();
                    writeln!(paintings, "        ({name:?}, apis::{name}::painting()),").unwrap();
                } else {
                    writeln!(edges, "        ({name:?}, edges::{name}::edge_type()),").unwrap();
                    let supplied = base.join(&name).join("generators");
                    let mut own: Vec<String> = fs::read_dir(&supplied).map_or(vec![], |d| {
                        d.filter_map(|e| e.ok()).filter(|e| e.path().join("mod.rs").is_file()).map(|e| e.file_name().into_string().expect("generator directory names are UTF-8")).collect()
                    });
                    own.sort();
                    let mut modules = String::new();
                    for g in &own {
                        if !g.starts_with(|c: char| c.is_ascii_lowercase()) || !g.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                            panic!("generator directory `{dir}/{name}/generators/{g}`: a name is lower snake case (it becomes a module)");
                        }
                        let at = supplied.join(g).join("mod.rs").display().to_string();
                        writeln!(modules, "#[path = {at:?}]\npub mod {g};").unwrap();
                        writeln!(generators, "    all.push(({g:?}, mr_core::component_of::<edges::{name}::generators::{g}::Is<'static>>(edges::{name}::generators::{g}::component)));").unwrap();
                        nodes.entry(stated(&supplied.join(g).join("mod.rs"))).or_default().push(g.clone());
                    }
                    if !own.is_empty() {
                        println!("cargo::rerun-if-changed={}", supplied.display());
                        fs::write(Path::new(&out).join("generators").join(format!("{name}.rs")), modules).unwrap();
                    }
                }
            }
        }
        writeln!(code, "}}").unwrap();
        writeln!(linked, "}}").unwrap();
    }
    let mut values = String::from("nodes! {\n");
    for (ty, mut names) in nodes {
        names.sort();
        let names: String = names.iter().map(|n| format!(" {n} {}", camel(n))).collect();
        writeln!(values, "    {ty} {} {{{names} }}", camel(&ty)).unwrap();
    }
    values.push_str("}\n");
    fs::write(Path::new(&out).join("nodes.rs"), values).unwrap();
    let mut programs = String::new();
    let base = Path::new(&manifest).join("programs");
    println!("cargo::rerun-if-changed={}", base.display());
    let mut found: Vec<_> = fs::read_dir(&base).map_or(vec![], |d| d.flatten().map(|e| e.path()).collect());
    found.retain(|p| p.extension().is_some_and(|x| x == "rs"));
    found.sort();
    writeln!(code, "mod programs {{").unwrap();
    for path in &found {
        let name = path.file_stem().unwrap().to_str().expect("program names are UTF-8");
        let (module, path) = (name.replace('-', "_"), path.display().to_string());
        // A knob's value may lie near a constant of mathematics without being it.
        writeln!(code, "    #[allow(clippy::approx_constant)]\n    #[path = {path:?}]\n    pub mod {module};").unwrap();
        writeln!(programs, "        Written {{ name: {name:?}, text: include_str!({path:?}), program: mr_core::structure::build::<programs::{module}::Renderer> }},").unwrap();
    }
    writeln!(code, "}}").unwrap();
    writeln!(code, "/// Every renderer written as a Rust program (`programs/`), by name.\npub fn programs() -> Vec<Written> {{\n    vec![\n{programs}    ]\n}}").unwrap();
    let dirs = kinds.map(|k| k.0);
    list.sort();
    let list: String = list.into_iter().map(|l| l.2).collect();
    code_of(&manifest, &dirs);
    writeln!(code, "/// The directories whose subdirectories with a `mod.rs` are parts, one per kind of part.\npub const KINDS: &[&str] = &{dirs:?};").unwrap();
    writeln!(code, "/// Every part found, edge types, then components, then node types, then APIs, each kind sorted by name.\npub const PARTS: &[mr_core::Part] = &[\n{list}];").unwrap();
    writeln!(code, "/// Every procedure a node may name, by its path.\npub const PROCEDURES: &[Procedure] = &[\n{}];", laid.procedures()).unwrap();
    writeln!(
        code,
        "/// The library the system uses: every component (the edge types' generators among them, all by\n/// name), node type, edge type and API.\npub fn library() -> mr_core::Library {{\n    static CODE: std::sync::OnceLock<std::sync::Arc<mr_core::far::Code>> = std::sync::OnceLock::new();\n    let mut components = vec![\n{components}    ];\n    components.extend(generators());\n    components.sort_by_key(|(name, _)| *name);\n    mr_core::Library::new(\n        components,\n        vec![\n{types}        ],\n        vec![\n{apis}        ],\n    )\n    .with_edges(edge_types().iter().map(|(name, t)| (*name, t.ports.clone())).collect())\n    .with_code(CODE.get_or_init(|| std::sync::Arc::new(code())).clone())\n}}"
    )
    .unwrap();
    writeln!(code, "/// Every generator an edge type supplies (its `generators/`), by name.\n#[allow(clippy::vec_init_then_push)]\npub fn generators() -> Vec<(&'static str, mr_core::MakeComponent)> {{\n    let mut all = vec![];\n{generators}    all\n}}").unwrap();
    writeln!(code, "/// How each API that does makes pictures on a window's device, by name.\npub fn paintings() -> Vec<(&'static str, paint::Painting)> {{\n    let all = [\n{paintings}    ];\n    all.into_iter().filter_map(|(name, p)| Some((name, p?))).collect()\n}}").unwrap();
    writeln!(code, "/// Every edge type as its directory declares it, by name, made once.\npub fn edge_types() -> &'static [(&'static str, EdgeType)] {{\n    static ALL: std::sync::OnceLock<Vec<(&'static str, EdgeType)>> = std::sync::OnceLock::new();\n    ALL.get_or_init(|| vec![\n{edges}    ])\n}}").unwrap();
    writeln!(code, "/// Every world the program may feed input nodes with, by name.\n#[allow(clippy::vec_init_then_push)]\npub fn worlds() -> Vec<(&'static str, World)> {{\n    let mut all = vec![];\n{worlds}    all\n}}").unwrap();
    // The parts' tests linked against the library as other crates link it (`tests/linked.rs`).
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("linked.rs"), linked).unwrap();
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("parts.rs"),
        code,
    )
    .unwrap();
}

/// The node type the node declared in the file `path` states, by its module: the line `pub type Is`.
fn stated(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    let line = text.lines().find_map(|l| l.strip_prefix("pub type Is<'s> = ")?.strip_suffix("<'s>;"));
    let mut names = line.unwrap_or_default().rsplit("::");
    match (names.next(), names.next()) {
        (Some(ty), Some(module)) if ty == camel(module) => module.into(),
        _ => panic!("{}: a node states its type by a line `pub type Is<'s> = crate::nodes::TYPE::NAME<'s>;`, NAME the module's in camel case", path.display()),
    }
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

/// Writes `code.rs`: what the code of the library's parts is (`build/code.rs`), the parts of the
/// kinds `kinds`, the crate's own modules and renderers, and the core, and the features it is
/// built with ([`features`]).
fn code_of(manifest: &str, kinds: &[&str]) {
    let root = Path::new(manifest);
    let core = root.join("..").join("mr-core").join("src");
    for dir in [root.join("src"), root.join("programs"), core.clone()] {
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
