//! Every scalar function of every node of the library takes its arguments in the order of
//! its reads, as the scalar API passes them (the order stands only in the Rust text of the
//! function, so no declaration says it): each node's instance `c` of the pipeline its check makes
//! (`mr_core::scoring::check_compiled`, unfused) has the source of its scalar functions' builds
//! written by the scalar API itself (`Backend::sources_of`, the code a fused build is made from), and
//! all of them are type checked by rustc as one crate (`Backend::type_checked`, nothing made or run); a
//! function that does not check is named with its node. A node or function with
//! no source is listed with why, never left out silently.
//!
//! The open functions too, which are built only inside a caller: the pipeline of each node's
//! check compiled fused as a run makes it (`mr_core::scoring::fused_check_plan`), every scalar
//! function of every node instance of it that is not among the unfused ones (the same text is
//! checked once) is type checked in the same way, an open function inside the build of its caller.
//! A failure names the node and the function whose build holds it (`instance.function`).
use mr_core::Domain;
use mr_core::scoring::{check_compiled, fused_check_plan};
use std::collections::HashSet;

#[test]
fn every_scalar_function_takes_its_arguments_in_the_order_of_its_reads() {
    let lib = mr_testing::library();
    let backend = mr_testing::fusing_backend(&lib).expect("a native API that fuses");
    let (mut units, mut listed, mut failed) = (vec![], vec![], vec![]);
    let (mut without, mut open_total) = (0, 0);
    for &(name, _) in lib.nodes() {
        let compiled = match check_compiled(&lib, name) {
            Ok(p) => p,
            Err(why) => {
                without += 1;
                listed.push(format!("{name}: no pipeline of its check: {why}"));
                continue;
            }
        };
        let (made, left) = backend.sources_of(compiled.plan(), "c");
        units.extend(made.into_iter().map(|(f, text)| (format!("{name} ({f})"), text)));
        open_total += left.iter().filter(|(_, why)| why.starts_with("open")).count();
        listed.extend(left.into_iter().map(|(f, why)| format!("{name} ({f}): {why}")));
    }
    let unfused = units.len();
    // The same pipelines fused: what is not yet checked, and the open functions of node instance
    // `c` built in.
    let mut seen: HashSet<String> = units.iter().map(|(_, text)| text.clone()).collect();
    let (mut fused_failed, mut opens, mut open_listed) = (0, 0, vec![]);
    for &(name, _) in lib.nodes() {
        let plan = match fused_check_plan(&lib, name) {
            Ok(p) => p,
            Err(why) => {
                fused_failed += 1;
                listed.push(format!("{name}: no fused pipeline of its check: {why}"));
                continue;
            }
        };
        for instance in plan.instances.iter().map(|n| n.id.clone()) {
            let (made, _) = backend.sources_of(&plan, &instance);
            for (f, text) in made {
                if seen.insert(text.clone()) {
                    units.push((format!("{name} ({f})"), text));
                }
            }
        }
        // The open functions of node instance `c` an inlined read of a fused function calls.
        let inlined: HashSet<(usize, usize)> = plan.inline.iter().filter_map(|&(n, _, input)| plan.writer.get(&plan.instances[n].bound[input]?).copied()).collect();
        let checked = plan.instances.iter().position(|n| n.id == "c").expect("the checked node instance");
        for (f, d) in plan.instances[checked].decl.functions.iter().enumerate() {
            if d.domain != Domain::Open {
                continue;
            }
            match inlined.contains(&(checked, f)) {
                true => opens += 1,
                false => open_listed.push(format!("{name} ({}): open, called by no fused function of its pipeline", plan.name(checked, f))),
            }
        }
    }
    failed.extend(backend.type_checked(&units));
    println!(
        "{unfused} functions type checked unfused, {} more as built fused; not covered: {without} nodes without a pipeline of their check, {fused_failed} without a fused one, {} open functions of {open_total} (covered through a fused caller: {opens}), the rest below:\n{}\n{}",
        units.len() - unfused,
        open_listed.len(),
        listed.join("\n"),
        open_listed.join("\n")
    );
    assert!(!units.is_empty());
    let report: Vec<String> = failed.iter().map(|(n, why)| format!("{n}:\n{why}")).collect();
    assert!(failed.is_empty(), "{} functions do not check:\n{}", failed.len(), report.join("\n"));
}
