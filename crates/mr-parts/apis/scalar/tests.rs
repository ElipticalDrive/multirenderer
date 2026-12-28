//! Checks of the library that only this API's code calls for.

use std::collections::BTreeSet;

/// This API's code chosen by what its ports hold is chosen by every port holding parts: built
/// together, it names its types, so a port of a type stating parts that no `$holds` line asks
/// about is taken as holding what another holds, and fails only where the two differ (a
/// natively built reader of a called query holding fewer parts than its hits). Of every
/// node whose code of this API has a `$holds` line: each part of each such input and output is
/// asked about, but one whose holding changes nothing the build names (the type's Rust type and
/// its code of this API the same with the part as without) and one its port neither reads nor
/// gives (a port holds only parts its node instance reads or gives, or carries on).
#[test]
fn code_chosen_by_holdings_asks_every_port_holding_parts() {
    let lib = crate::library();
    let mut found = vec![];
    for &(name, _) in lib.nodes() {
        let c = lib.node(name).unwrap();
        for (_, code) in c.code.iter().filter(|(api, _)| *api == "scalar") {
            let asked: BTreeSet<(&str, &str)> =
                code.lines().filter_map(|l| l.trim().strip_prefix("$holds ")).filter_map(|t| t.trim().rsplit_once('.')).collect();
            if asked.is_empty() {
                continue;
            }
            let mut ports = vec![];
            c.inputs.iter().chain(&c.outputs).for_each(|p| held(p, &mut ports));
            for p in &ports {
                // A part its input nodes state (a feature requested) chooses no code by `$holds`.
                let stated = p.parts.as_ref().map_or(&[][..], |ps| ps.stated);
                let named = |held: mr_core::PartBits| {
                    let v = p.holding(held);
                    (v.ty, v.code.into_iter().find(|(api, _)| *api == "scalar"))
                };
                // A port holds only the parts its node reads or gives (or, carrying, what comes in).
                let held = |t: &str| {
                    !p.carries.is_empty() || p.gives.contains(&t) || p.reads.iter().any(|r| r.0 == t)
                };
                let parts = p.parts.iter().flat_map(|ps| ps.parts.iter().enumerate());
                let changing = parts.filter(|&(i, _)| named(1 << i) != named(0)).map(|(_, t)| t);
                for part in changing.filter(|t| !stated.contains(&t.name) && held(t.name)) {
                    if !asked.contains(&(p.name, part.name)) {
                        found.push(format!("{name}: no `$holds {}.{}` in its scalar code", p.name, part.name));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} parts of ports not asked about:\n{}", found.len(), found.join("\n"));
}

/// `port` as the build has it, into `out`: a port of a type of members as each member its node
/// reads or gives (`PORT.PART`, to any depth), each a port of its own; any other as it is.
fn held(port: &mr_core::Port, out: &mut Vec<mr_core::Port>) {
    let Some(parts) = port.parts.as_ref().filter(|p| p.members) else {
        return out.push(port.clone());
    };
    let paths = port.reads.iter().map(|r| r.0).chain(port.gives.iter().copied());
    let named: BTreeSet<&str> = paths.filter_map(|p| p.split('.').next()).collect();
    for (k, part) in parts.parts.iter().enumerate() {
        if named.contains(part.name) {
            held(&port.member(k), out);
        }
    }
}

/// The pipeline at `script`, which stands in for the compiler: a shell script, `text`.
#[cfg(unix)]
fn stand_in(script: &std::path::Path, text: &str) -> &'static std::path::Path {
    // Written by a process of its own: a file this one has open for writing, which another
    // thread's child may hold on to, cannot be run.
    let write = "printf %s \"$1\" > \"$2\" && chmod +x \"$2\"";
    let wrote = std::process::Command::new("sh").args(["-c", write, "sh", text]).arg(script).status().unwrap();
    assert!(wrote.success());
    Box::leak(script.to_path_buf().into_boxed_path())
}

/// A build where no compiler is at its path says in one line what is missing and what installs it.
#[test]
fn a_build_without_a_toolchain_says_what_installs_it() {
    use super::{Running, Toolchain, compile};
    let dir = mr_seeded::Scratch::new("toolless");
    let [core, rustc, lib] = ["core", "no/rustc", "lib.built"].map(|n| dir.join(n));
    std::fs::write(&core, b"core").unwrap();
    let rustc: &'static std::path::Path = Box::leak(rustc.into_boxed_path());
    let t = Toolchain { rustc, core: Running::of(&core), parts: Running::of(&core), deps: vec![], key: 0 };
    let said = compile(&t, &[], "", false, &lib, 1).expect_err("no compiler");
    assert_eq!(said, format!("the Rust toolchain is not found: `{}` is missing; `install.py` installs it", rustc.display()));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A library this process runs replaced on disk while the compiler runs, after it was found
/// unchanged: what was compiled may be linked against the other, so it is refused as replaced and
/// removed. A script stands in for the compiler, writing what it is asked for and, where it is told
/// to, putting a copy in the place of a library first.
#[cfg(unix)]
#[test]
fn a_library_replaced_while_the_compiler_runs_is_told() {
    use super::{Running, Toolchain, compile};
    let dir = mr_seeded::Scratch::new("replaced");
    let [core, parts, script, lib] = ["core", "parts", "compiler", "lib.built"].map(|n| dir.join(n));
    for (replaced, fails) in [(None, false), (Some(&core), false), (Some(&parts), false), (Some(&core), true)] {
        std::fs::write(&core, b"core").unwrap();
        std::fs::write(&parts, b"parts").unwrap();
        let replace = replaced.map_or(String::new(), |l| format!("cp '{0}' '{0}.new'; mv '{0}.new' '{0}'; ", l.display()));
        let text = format!("#!/bin/sh\n{replace}while [ \"$1\" != -o ]; do shift; done; echo built > \"$2\"; exit {}\n", u8::from(fails));
        let t = Toolchain { rustc: stand_in(&script, &text), core: Running::of(&core), parts: Running::of(&parts), deps: vec![], key: 0 };
        let made = compile(&t, &[], "", false, &lib, 1);
        match (replaced, made) {
            (None, made) => std::fs::remove_file(made.unwrap()).unwrap(),
            (Some(l), made) => {
                let said = made.expect_err("built against a replaced library");
                assert!(said.contains("replaced on disk") && said.contains(&*l.to_string_lossy()), "{said}");
            }
        }
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["compiler", "core", "parts"]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A build that failed says what the compiler and the linker said is wrong, from its first line on:
/// no warning, not the linker's command line; and one that says more than is told is cut, naming the
/// file that holds all of it. What says nothing known as an error is told as it stands. A script
/// stands in for the compiler, saying what `rustc` does.
#[cfg(unix)]
#[test]
fn a_failed_build_says_what_the_compiler_and_the_linker_said() {
    use super::{Running, SAID, Toolchain, compile};
    let dir = mr_seeded::Scratch::new("said");
    let [core, script, words, lib] = ["core", "compiler", "words", "lib.built"].map(|n| dir.join(n));
    std::fs::write(&core, b"core").unwrap();
    let text = format!("#!/bin/sh\ncat '{}' >&2\nexit 1\n", words.display());
    let rustc = stand_in(&script, &text);
    let running = || Running::of(&core);
    let t = Toolchain { rustc, core: running(), parts: running(), deps: vec![], key: 0 };
    let told = |said: &str| {
        std::fs::write(&words, said).unwrap();
        let why = compile(&t, &[], "the source", false, &lib, 1).expect_err("the compiler failed");
        why.strip_suffix("\n--- source ---\nthe source").unwrap_or_else(|| panic!("{why}")).to_string()
    };
    let warning = "warning: unused variable: `x`\n --> a.rs:2:49\n  |\n2 | let x = 3;\n  |     ^ help: prefix it\n\n".repeat(20);
    let end = "error: aborting due to 1 previous error; 20 warnings emitted\n\nFor more information about this error, try `rustc --explain E0308`.\n";
    let undefined = "rust-lld: error: undefined symbol: nowhere\n          >>> referenced by c.0\n\n          collect2: error: ld returned 1 exit status";
    let linking = "error: linking with `cc` failed: exit status: 1\n  |\n";
    let command = "  = note:  \"cc\" \"-m64\" \"/tmp/symbols.o\"\n  = note: some arguments are omitted. use `--verbose` to show all linker arguments\n";
    assert_eq!(
        told(&format!("{warning}{linking}{command}  = note: {undefined}\n          \n\n{end}")),
        format!("rustc failed on the build: {linking}  = note: {undefined}")
    );
    let mismatched = "error[E0308]: mismatched types\n --> b.rs:1:27\n  |\n1 | \"a\"\n  | ^^^ expected `u32`";
    assert_eq!(told(&format!("{mismatched}\n\n{warning}{mismatched}\n\n{end}")), format!("rustc failed on the build: {mismatched}\n\n{mismatched}"));
    assert_eq!(told("killed\n"), "rustc failed on the build: killed");
    assert_eq!(told(""), "rustc failed on the build: it said nothing (exit status: 1)");
    // More than is told.
    let long = format!("{linking}{command}  = note: {}", "undefined symbol: é\n          ".repeat(1000));
    let why = told(&long);
    let (cut, place) = why.rsplit_once("\n… cut here, all of it: ").unwrap_or_else(|| panic!("{why}"));
    assert_eq!(cut.strip_prefix("rustc failed on the build: ").unwrap().chars().count(), SAID);
    assert!(cut.contains("undefined symbol: é"), "{cut}");
    assert_eq!(std::fs::read_to_string(place).unwrap(), long);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The crates a source names are what its paths begin with, a `::` before them or none; never what
/// stands within a path.
#[test]
fn the_crates_a_source_names_begin_its_paths() {
    let text = "use a::b;\nlet x = f(::c::d::e, <T as ::g::H>::i(1), y::<::j::K>::l(), a::m);";
    assert_eq!(super::crates_named(text), ["a", "c", "g", "y", "j"]);
}
