//! The unit-test binary of mr-parts holds one copy of the library: no source compiled into the
//! library (its `src/` and parts, unit tests included) names mr-testing. mr-testing links the
//! library as a dylib, so a unit test reaching it would hold a second copy beside the binary's
//! own: every static twice (two devices, two registries), a lock or cache of one not holding for
//! the other. Cargo gives dev-dependencies to every test target alike, so this test keeps it:
//! a part's test needing mr-testing lives in its `linked.rs`, a node type's in a file of its `tests/`
//! that no module of it takes for its own tests (`linked.rs` and `nodes.rs` here gather them), linked
//! only against the dylib.
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::naming;
use naming::{PARTS, files, root};

/// What the library's code may not name.
const TESTING: &str = "mr_testing";

/// The places in the Rust files under `dir` naming [`TESTING`], those linked with the library
/// aside ([`linked`]): file and line.
fn naming_testing(dir: &Path) -> Vec<String> {
    let mut all = vec![];
    files(dir, false, &mut all);
    let mut out = vec![];
    for file in all.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        if linked(file, &all) {
            continue;
        }
        for (n, line) in fs::read_to_string(file).unwrap_or_default().lines().enumerate() {
            if line.contains(TESTING) {
                out.push(format!("{}:{}", file.display(), n + 1));
            }
        }
    }
    out
}

/// Whether `file`, one of `all`, is linked with the library, no part of it: a part's `linked.rs`, a
/// procedure any node's may call, a file of a node type's `tests/` that no module names as its own.
fn linked(file: &Path, all: &[PathBuf]) -> bool {
    let named = |p: Option<&Path>, name: &str| p.and_then(Path::file_name).is_some_and(|n| n == name);
    let of = file.parent();
    if named(Some(file), "linked.rs") || named(of, "nodes") {
        return true;
    }
    let own = format!("tests/{}\"]", file.file_name().unwrap_or_default().to_string_lossy());
    let ty = of.and_then(Path::parent);
    let mut code = all.iter().filter(|f| ty.is_some_and(|t| f.starts_with(t)) && f.extension().is_some_and(|e| e == "rs"));
    named(of, "tests") && !code.any(|f| fs::read_to_string(f).unwrap_or_default().contains(&own))
}

#[test]
fn no_unit_test_reaches_mr_testing() {
    let crate_dir = root().join(PARTS);
    let mut found = vec![];
    for &dir in ["src"].iter().chain(mr_parts::KINDS) {
        if crate_dir.join(dir).is_dir() {
            found.extend(naming_testing(&crate_dir.join(dir)));
        }
    }
    let said = found.join("\n");
    assert!(found.is_empty(), "the library's code names {TESTING} (move the test to a file linked with the library):\n{said}");
    // Caught when named.
    let planted = mr_testing::Scratch::new("one-library");
    fs::write(planted.join("planted.rs"), format!("use {TESTING}::pipeline;\n")).unwrap();
    fs::write(planted.join("linked.rs"), format!("use {TESTING}::pipeline;\n")).unwrap();
    // In a type's `tests/`: a module's own tests are caught, a test of the type is not.
    let tests = planted.join("tests");
    fs::create_dir(&tests).unwrap();
    fs::write(tests.join("own.rs"), format!("use {TESTING}::pipeline;\n")).unwrap();
    fs::write(tests.join("of_the_type.rs"), format!("use {TESTING}::pipeline;\n")).unwrap();
    fs::write(planted.join("node.rs"), "#[cfg(test)]\n#[path = \"tests/own.rs\"]\nmod tests;\n").unwrap();
    assert_eq!(naming_testing(&planted).len(), 2);
}
