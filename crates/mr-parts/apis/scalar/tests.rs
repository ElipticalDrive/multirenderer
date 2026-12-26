//! Checks of the library that only this API's code calls for.

use std::collections::BTreeSet;

/// This API's code chosen by what its ports hold is chosen by every port holding parts: built
/// together, it names its types, so a port of a type stating parts that no `$holds` line asks
/// about is taken as holding what another holds, and fails only where the two differ (a
/// natively built reader of a called query holding fewer parts than its hits). Of every
/// component whose code of this API has a `$holds` line: each part of each such input and output is
/// asked about, but one whose holding changes nothing the build names (the type's Rust type and
/// its code of this API the same with the part as without) and one its port neither reads nor
/// gives (a port holds only parts its node reads or gives, or carries on).
#[test]
fn code_chosen_by_holdings_asks_every_port_holding_parts() {
    let lib = crate::library();
    let mut found = vec![];
    for &(name, _) in lib.components() {
        let c = lib.component(name).unwrap();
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

/// A library this process runs replaced on disk while the compiler runs, after it was found
/// unchanged: what was compiled may be linked against the other, so it is refused as replaced and
/// removed. A script stands in for the compiler, writing what it is asked for and, where it is told
/// to, putting a copy in the place of a library first.
#[cfg(unix)]
#[test]
fn a_library_replaced_while_the_compiler_runs_is_told() {
    use super::{Running, Toolchain, compile};
    let dir = std::env::temp_dir().join(format!("mr_replaced_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let [core, parts, script, lib] = ["core", "parts", "compiler", "lib.built"].map(|n| dir.join(n));
    for (replaced, fails) in [(None, false), (Some(&core), false), (Some(&parts), false), (Some(&core), true)] {
        std::fs::write(&core, b"core").unwrap();
        std::fs::write(&parts, b"parts").unwrap();
        let replace = replaced.map_or(String::new(), |l| format!("cp '{0}' '{0}.new'; mv '{0}.new' '{0}'; ", l.display()));
        let text = format!("#!/bin/sh\n{replace}while [ \"$1\" != -o ]; do shift; done; echo built > \"$2\"; exit {}\n", u8::from(fails));
        // Written by a process of its own: a file this one has open for writing, which another
        // thread's child may hold on to, cannot be run.
        let write = "printf %s \"$1\" > \"$2\" && chmod +x \"$2\"";
        let wrote = std::process::Command::new("sh").args(["-c", write, "sh", &text]).arg(&script).status().unwrap();
        assert!(wrote.success());
        let rustc = Box::leak(script.clone().into_boxed_path());
        let t = Toolchain { rustc, core: Running::of(&core), parts: Running::of(&parts), deps: vec![], key: 0 };
        let made = compile(&t, "", false, &lib, 1);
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
