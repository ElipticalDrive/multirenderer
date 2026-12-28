//! A node against its reference ([`mr_core::scoring`]), at every placement its code offers, on
//! sampled inputs, once the reference passed its known answers.
//!
//! It is scored at one placement at least, and at every other unless what it needs cannot be
//! reached here (a device that cannot be opened or lacks a capability the code declares: a refusal or
//! a failed run of any other kind fails). Scores are printed, not graded, and guarded: one worse than
//! the last recorded for its key (`records/node-scores/`) is said, out of the test
//! ([`mr_core::guard::tell_worse`]), and fails nothing; one comparing less fails, as does a key
//! recorded and given no more; keys without a record are listed. [`its_rules`] hold beside.
//!
//! A reference is compared with itself, 100 % wherever it runs. A probe, having no reference of its
//! type, is checked through a technique it is drawn on by ([`through_a_technique`]). A node naming no
//! reference states itself unchecked, and a generator whose type declares no reference checking it
//! has none: both are said.
//!
//! Each that got a score is said (`scored: NAME`; `scripts/check.py changed` holds these lines
//! against what it asked for). With `MR_CHECK_RECORD` set the scores are then its record
//! ([`mr_core::guard::Records::record`], refusing them where one failed; one the checks of the whole
//! library do not list gets none, said why), each below 100 % of a node stating no loss said
//! (`unstated loss: `; `scripts/check.py node` reads these lines).
use mr_core::meta::meaning;
use mr_core::scoring::{Score, checked, not_fully_tested, probe_of, unchecked, untested};
use mr_core::{Library, Meaning, Node, guard};
use mr_testing::{compiled, pipeline};

use crate::nodes::Tested;

/// What the compiler says of a pipeline no check may make: a node placed where one of its functions
/// (an open one that runs where its callers do, say) has no code, and a generator within it.
pub const MADE_WRONG: [&str; 2] = ["has no `", "belongs outside the pipeline"];

pub fn test(of: &Tested, name: &str) {
    let lib = &of.lib;
    if meaning(lib, &of.node(name)) == Some(Meaning::Generator) && !checked(lib).contains(&name) {
        return println!("{name}: a generator no reference of its type checks: not scored");
    }
    if unchecked(lib).contains(&name) {
        return println!("{name}: stated unchecked: its metadata carries no meaning to the checks");
    }
    // The node whose check checks it: itself, or a probe's technique.
    let by = through_a_technique(lib, name).unwrap_or(name);
    if by != name {
        println!("{name}: a probe, checked through `{by}`, whose output it probes");
    }
    let scores = of.scores(by);
    for s in scores.iter() {
        println!("{s}");
    }
    if let Some(mark) = not_fully_tested(&untested(lib, by, &of.node(by))) {
        println!("{by}: {mark}");
    }
    if scores.iter().any(|s| s.outcome.is_ok()) {
        println!("scored: {name}");
    }
    let mut records = of.records.of(by);
    let judged = records.judge_of(lib, &scores, &[by]);
    for j in &judged {
        println!("guard: {j}");
    }
    // Once for its scores: a probe's are its technique's, which says them.
    if by == name || recording() {
        guard::tell_worse(&judged);
    }
    let failed: Vec<String> = scores.iter().filter(|s| s.outcome.as_ref().is_err_and(|e| !e.unreachable)).map(ToString::to_string).collect();
    assert!(failed.is_empty(), "checks refused or failed for more than what cannot be reached here:\n{}", failed.join("\n"));
    let failed = guard::failures(&judged);
    assert!(failed.is_empty(), "scores failed, gone or comparing less than recorded:\n{}", failed.join("\n"));
    // Told by a pipeline whose nodes run on one.
    let gpu = || compiled(&pipeline("plain walk.place=gpu prim.place=gpu shade.place=gpu"), lib, Default::default()).is_some();
    match held(lib, by, &scores, gpu) {
        None => println!("SKIPPED: {name}: not reachable here"),
        Some(broken) => assert!(broken.is_empty(), "{}", broken.join("\n")),
    }
    if recording() {
        let (kept, not) = guard::recordable(lib, &[name]);
        not.iter().for_each(|n| println!("{n}"));
        if !kept.is_empty() {
            guard::unstated(lib, &judged).iter().for_each(|u| println!("{u}"));
            records.record(&judged, &Tested::recorded(), Some(&kept)).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

/// Whether the scores made are to be their nodes' records.
fn recording() -> bool {
    std::env::var_os("MR_CHECK_RECORD").is_some()
}

/// Where `name` is a probe: the library's first technique with an output its check probes by
/// `name` (the probe stating an input of the output's type, as the check picks it:
/// [`mr_core::scoring::probe_of`]). None for any other part; a probe no technique's check draws on
/// panics.
fn through_a_technique(lib: &Library, name: &str) -> Option<&'static str> {
    let made = lib.made();
    made.parts.iter().find(|p| p.name == name && p.meaning == Some(Meaning::Probe))?;
    let picked = |ty| probe_of(&made, ty).map(|(p, _)| p.name);
    let t = made.parts.iter().filter(|p| p.meaning == Some(Meaning::Compared)).find(|p| p.node.outputs.iter().any(|o| picked(o.typed()) == Some(name)));
    Some(t.unwrap_or_else(|| panic!("{name}: a probe no technique's check draws on: nothing checks it")).name)
}

/// What breaks a rule ([`its_rules`]) of the `scores` of node `name`; `None` where it is left out:
/// it has scores, none can be reached here, and no GPU `adapter` is found.
pub fn held(lib: &Library, name: &str, scores: &[Score], adapter: impl FnOnce() -> bool) -> Option<Vec<String>> {
    let unreachable = |s: &Score| s.outcome.as_ref().is_err_and(|e| e.unreachable);
    let left = !scores.is_empty() && scores.iter().all(unreachable) && !adapter();
    (!left).then(|| its_rules(lib, name, scores))
}

/// The knobs of `c` whose every mode its check tries: not a corner case it covers (never swept, its
/// modes its known answers'), nor one of its strategies' (it changes what is said back over an
/// edge, which none compares).
pub fn swept(c: &Node) -> impl Iterator<Item = &mr_core::KnobDecl> {
    let decided = |knob: &str| c.cases.covers.iter().any(|d| d.knob == knob) || mr_core::strategy::is_of(c, knob);
    c.knobs.iter().filter(move |k| !decided(k.name))
}

/// What breaks a rule the `scores` of node `name` are held to: one that says something to the checks
/// is scored somewhere, not only refused; every declared mode of every knob of it is tried, and the
/// score names it ([`swept`]); a reference against itself is 100 % wherever it runs; on values made
/// inside the regions a reference states for a corner case, a technique compared with that
/// reference is scored (what it answers there otherwise than it states is measured and said,
/// [`Score::otherwise`], and breaks no rule), and where it states an answer to that case some
/// score there holds it to one. (That the values made meet the case:
/// values_made_for_a_case_meet_it.) No pipeline the check made is one no check may make
/// ([`MADE_WRONG`]), though its refusal count as not checked.
pub fn its_rules(lib: &Library, name: &str, scores: &[Score]) -> Vec<String> {
    let c = lib.node(name).unwrap();
    let of: Vec<&Score> = scores.iter().filter(|s| s.node == name).collect();
    let mut broken = vec![];
    if !of.iter().any(|s| s.outcome.is_ok()) {
        broken.push(format!("{name} was not scored anywhere: {:?}", of.iter().map(ToString::to_string).collect::<Vec<_>>()));
    }
    let wrong = |s: &&&Score| s.outcome.as_ref().is_err_and(|e| MADE_WRONG.iter().any(|w| e.why.contains(w)));
    broken.extend(of.iter().filter(wrong).map(|s| format!("{name}: its check made a pipeline none may: {s}")));
    for k in swept(&c) {
        for m in k.modes {
            if !of.iter().any(|s| s.modes.contains(&(k.name, m.name)) && s.to_string().contains(&format!("{} {}", k.name, m.name))) {
                broken.push(format!("{name}: knob {} mode {} was not tried", k.name, m.name));
            }
        }
    }
    match meaning(lib, &c) {
        Some(Meaning::Reference) => broken.extend(of.iter().filter(|s| s.reference == name).filter_map(|s| matches_itself(s).err())),
        Some(Meaning::Compared) => {
            let mut against: Vec<&str> = of.iter().map(|s| s.reference.as_str()).collect();
            against.dedup();
            for r in against.into_iter().filter_map(|r| lib.node(r)) {
                for case in r.cases.covers.iter().map(|d| d.case).filter(|case| !case.made.is_empty()) {
                    let on_made: Vec<&&Score> = of.iter().filter(|s| s.made == Some(case.name) && s.outcome.is_ok()).collect();
                    if on_made.is_empty() {
                        broken.push(format!("{name}: not scored on made {}", case.name));
                    } else if states(&c, case.name) && !on_made.iter().any(|s| s.cases.iter().any(|(c, _)| *c == case.name)) {
                        broken.push(format!("{name}: no score on made {} holds it to the answer it states", case.name));
                    }
                }
            }
        }
        _ => {}
    }
    broken
}

/// Whether `c` states, wherever it runs, how it answers the corner case `case`.
pub fn states(c: &Node, case: &str) -> bool {
    c.cases.keeps.iter().any(|k| k.case == case && k.apis.is_empty())
}

/// Whether score `s` of a reference against itself is 100 %, having compared something.
fn matches_itself(s: &Score) -> Result<(), String> {
    let ideal = s.outcome.as_ref().map_err(|e| format!("{}: {e}", s.node))?;
    if ideal.total > 0 && ideal.equal == ideal.total { Ok(()) } else { Err(format!("{s}")) }
}
