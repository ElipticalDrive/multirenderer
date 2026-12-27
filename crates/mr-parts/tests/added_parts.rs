//! Adding a component, or a new edge type with a node type and a component using it, is adding
//! their directories: a copy of the tree with only those added builds, lists them and refuses
//! none (the new node type's metadata form, with a field and values no other type has, is
//! touched by nothing else; the component's value fits it), as are nodes laid out in their node
//! type's directory, their facts in JSON. Kept apart from `binding.rs`, whose
//! tests only read files, since this one builds the copy.
use std::process::Command;

use crate::binding::{tree_copy, types_with};
use crate::naming::{PARTS, parts, root, violations_typed};

#[test]
fn adding_parts_touches_only_their_files() {
    let tree = tree_copy("add");
    let fixtures = root().join(PARTS).join("tests/fixtures");
    let added = parts(&tree)
        .into_iter()
        .filter(|(k, n, _)| fixtures.join(k).join(n).is_dir())
        .collect::<Vec<_>>();
    assert!(added.iter().any(|p| p.0 == "components") && added.iter().any(|p| p.0 == "nodes") && added.iter().any(|p| p.0 == "edges"));

    // The core optimised: unoptimised, its checks of every part's code took 110 s of CPU (12 s so),
    // more than building it does. On Windows the profile that links there: a library may export
    // 65535 names, and unoptimised the parts' exports more.
    let built = match cfg!(windows) {
        true => ["--profile", "verify"],
        false => ["--config", "profile.dev.package.mr-core.opt-level=2"],
    };
    let out = Command::new(env!("CARGO"))
        .args(["run", "-q"])
        .args(built)
        .args(["--", "parts"])
        .current_dir(&tree)
        .env("CARGO_TARGET_DIR", root().join("target/binding/build"))
        .env_remove("RUSTFLAGS")
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the copy did not build:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (kind, name, _) in &added {
        let line = match *kind {
            "edges" => format!("EdgeType {name}"),
            "apis" => format!("Api {name}"),
            "nodes" => format!("NodeType {name}"),
            _ => format!("Component {name}"),
        };
        assert!(
            // A component's line goes on with its metadata.
            listed.lines().any(|l| l == line || l.strip_prefix(&line).is_some_and(|rest| rest.starts_with(' '))),
            "`{line}` not listed:\n{listed}"
        );
    }
    // Those laid out in their node type's directory: each JSON but a procedure's names one.
    let laid = fixtures.join("nodes/probe_laid");
    let mut nodes = vec![];
    for dir in ["", "references", "generators"] {
        let of = std::fs::read_dir(laid.join(dir)).unwrap().flatten().map(|e| e.path());
        nodes.extend(of.filter(|p| p.extension().is_some_and(|x| x == "json")).map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()));
    }
    assert_eq!(nodes.len(), 4, "{nodes:?}");
    for line in nodes.iter().map(|n| format!("Component {n}")).chain(["NodeType probe_laid".to_string()]) {
        assert!(listed.lines().any(|l| l == line || l.strip_prefix(&line).is_some_and(|rest| rest.starts_with(' '))), "`{line}` not listed:\n{listed}");
    }
    let v = violations_typed(&tree, None, &types_with(&added));
    assert!(v.is_empty(), "{}", v.join("\n"));
}
