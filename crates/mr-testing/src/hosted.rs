//! The checks of what a renderer's source defines: they are made by a program of its own, built of the
//! source as its host is and linked with this crate ([`check`]), or in this process ([`checks`]);
//! the host itself holds nothing of them. The nodes laid out beside the source are checked by what
//! lies beside them, as the library's are (`build/nodes.rs`).
use std::path::Path;

use mr_core::known::StateReads;
use mr_core::model::unstated;
use mr_core::pipeline::{Assembled, Build, Settings};
use mr_core::scoring::{self, Bench, Sampling};
use mr_core::guard;
use mr_parts::host::{self, Diagnostic, Own, Program};

/// What the checks of what a program defines say ([`checks`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// What each check gave: a score, or a check not made and why.
    pub lines: Vec<String>,
    /// Each failure, in words.
    pub failures: Vec<String>,
}

/// The line of a checking program saying a failure ([`main`]).
const FAILED: &str = "failed: ";

/// The checks of what `a`'s program defines. Its nodes, each as a node of the library is
/// checked: the library takes it ([`Bench::refusal`]), every feature it declares can be on
/// ([`scoring::never_on`]), what is warned of its knobs is said ([`unstated`]), it declares the
/// state it reads ([`scoring::state_reads`]), it answers alike given back what it kept on disk
/// ([`scoring::given_back`]), and, where it names its reference, or some judge the source it is,
/// its check against that one at every placement its code offers ([`scoring::check`], over
/// `sampling`), each score judged by the loss the node states alone ([`guard::beyond_loss`]:
/// one not reachable on this machine is no failure). One no reference judges meets the first four.
/// Each way it gives a node of its own is held to what it says it loses, as a type's is
/// ([`scoring::own_way_round_trips`]), and so is each way of an edge type that only its own
/// nodes state ([`scoring::own_type_round_trips`]). The library's own nodes are not
/// checked again, nor scores held against the records (the library's). `with` puts on the library what
/// checks the nodes laid out beside the source.
pub fn checks_with(a: &Assembled, with: fn(Bench) -> Bench, sampling: &Sampling) -> Checked {
    let (lib, mut out) = (&with(crate::checked(a.library.clone().into())), Checked::default());
    for name in &a.own {
        let c = lib.node(name).expect("assembled with the library");
        if let Some(why) = lib.refusal(name, &c).or_else(|| scoring::never_on(name, &c).err()) {
            out.failures.push(why);
            continue;
        }
        out.lines.extend(unstated(&format!("node `{name}`"), &c.knobs).into_iter().map(|w| format!("warning: {w}")));
        match scoring::state_reads(lib, name, &c) {
            Err(why) => {
                out.failures.push(format!("{name}: reads its state without declaring it: {why}"));
                continue;
            }
            Ok(StateReads::NotCovered(why)) => out.lines.push(format!("{name}: state reads not covered: {why}")),
            Ok(_) => {}
        }
        if let Err(why) = scoring::given_back(lib, name, &c) {
            out.failures.push(why);
            continue;
        }
        if !scoring::has_reference(lib, &c) {
            out.lines.push(format!("{name}: no reference judges it: checked by its declaration alone"));
            continue;
        }
        for s in scoring::check(lib, name, sampling) {
            match guard::beyond_loss(lib, &s) {
                Some(why) => out.failures.push(format!("{s}: {why}")),
                None => out.lines.push(s.to_string()),
            }
        }
    }
    for (ty, way, tried) in scoring::own_type_round_trips(lib, &a.own) {
        match tried {
            Ok(n) => out.lines.push(format!("`{ty}`: way `{way}` gives back every value of {n} tried")),
            Err(why) => out.failures.push(format!("`{ty}`: way `{way}`: {why}")),
        }
    }
    for (name, tried) in scoring::own_way_round_trips(&a.pipeline, lib) {
        match tried {
            Ok((ty, of)) => out.lines.push(format!("`{name}`: gives back every value of `{ty}` tried, of {of} ways of providing one")),
            Err(why) => out.failures.push(format!("`{name}`: {why}")),
        }
    }
    out
}

/// [`checks_with`] of a source beside which nothing lies.
pub fn checks(a: &Assembled, sampling: &Sampling) -> Checked {
    checks_with(a, |on| on, sampling)
}

/// What the checking program of the renderer `R` runs: the checks of what `R` defines, its nodes
/// running `own`, those laid out beside it checked by what `with` puts on the library, at the
/// default sampling; each line said on its own (a failure's led by `failed: `), an error where one
/// fails.
pub fn main<R: Build>(own: Own, with: fn(Bench) -> Bench) -> Result<(), String> {
    let checked = checks_with(&host::made::<R>(&own, &Settings::default())?, with, &Sampling::default());
    checked.lines.iter().for_each(|l| println!("{}", l.replace('\n', " ")));
    checked.failures.iter().for_each(|f| println!("{FAILED}{}", f.replace('\n', " ")));
    match checked.failures.len() {
        0 => Ok(()),
        n => Err(format!("{n} checks of what it defines failed")),
    }
}

/// The checks of what the renderer source `source` defines ([`checks`]), as its checking program,
/// built, makes them; the build's diagnostics where it fails. A program that ends otherwise than its
/// checks say is a failure.
pub fn check(source: &Path) -> Result<Checked, Vec<Diagnostic>> {
    let program = Program {
        lead: "check",
        dependencies: &format!("mr-testing = {{ path = {:?} }}\n", env!("CARGO_MANIFEST_DIR")),
        script: "    nodes::beside_checked(&sources[0], parts, Path::new(&out));\n",
        main: "mod checks {\n    include!(concat!(env!(\"OUT_DIR\"), \"/checks.rs\"));\n}\n\n\
               fn main() -> Result<(), String> {\n    mr_testing::hosted::main::<renderer0::Renderer>(own(0), checks::checked)\n}\n",
    };
    let host = host::build_with(source, program)?;
    let failed = |message: String| vec![Diagnostic { error: true, file: None, line: 0, column: 0, message }];
    let ran = host.started().output().map_err(|e| failed(format!("{}: {e}", host.program.display())))?;
    let mut checked = Checked::default();
    for line in String::from_utf8_lossy(&ran.stdout).lines() {
        match line.strip_prefix(FAILED) {
            Some(f) => checked.failures.push(f.into()),
            None => checked.lines.push(line.into()),
        }
    }
    if ran.status.success() != checked.failures.is_empty() {
        let stderr = String::from_utf8_lossy(&ran.stderr);
        checked.failures.push(format!("its checks ended so ({}): {}", ran.status, stderr.trim()));
    }
    Ok(checked)
}
