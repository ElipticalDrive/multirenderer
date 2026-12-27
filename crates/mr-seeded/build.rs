//! Says where the tests' scratch directories lie: `tmp` in the target directory, beside the
//! profile this is built in, as cargo gives it an integration test (`CARGO_TARGET_TMPDIR`, which
//! a unit test is not given).
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let out = std::env::var("OUT_DIR").expect("cargo says it");
    let built = Path::new(&out).ancestors().find(|p| p.file_name().is_some_and(|n| n == "build"));
    let target = built.and_then(Path::parent).and_then(Path::parent);
    let target = target.expect("OUT_DIR lies in <target>/<profile>/build");
    println!("cargo::rustc-env=MR_SCRATCH={}", target.join("tmp").display());
}
