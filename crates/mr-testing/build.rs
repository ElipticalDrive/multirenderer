//! Finds what checks the library's parts, as the library's build finds the parts
//! (`../mr-parts/build/nodes.rs`): the known answers, own cases and probes of its nodes, what feeds
//! each edge type and what is planted beside it, each a file beside what it checks, by its name. A
//! node added is checked with no line of its own anywhere.
use std::{env, fmt::Write as _, fs, path::Path};

// Shared with the library's build script; this one uses a part of each.
#[allow(dead_code)]
#[path = "../mr-parts/build/code.rs"]
mod code;
#[allow(dead_code)]
#[path = "../mr-parts/build/nodes.rs"]
mod nodes;

fn main() {
    let crates = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let (root, core) = (crates.join("mr-parts"), crates.join("mr-core/src"));
    for dir in ["nodes", "edges", "apis", "worlds", "src", "pipelines", "build"].map(|d| root.join(d)).iter().chain([&core]) {
        println!("cargo::rerun-if-changed={}", dir.display());
    }
    let laid = nodes::Read::of(&root, None);
    nodes::held(&laid);
    let mut text = nodes::checking(&laid, &root, "mr_parts");
    writeln!(text, "/// Every procedure a node may name, by its path.\npub const PROCEDURES: &[Procedure] = &[\n{}];", laid.procedures()).unwrap();
    let parts = code::Parts::with_probes(&root, &["edges", "nodes", "apis", "worlds"], &core);
    text += &code::written_nodes(&parts, &[]);
    let out = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("checking.rs"), text).unwrap();
    // Every node as a Rust value, the probes too (`parts`).
    fs::write(Path::new(&out).join("nodes.rs"), laid.values(|_| true)).unwrap();
}
