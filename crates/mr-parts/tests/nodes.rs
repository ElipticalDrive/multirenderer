//! Every node of the library held by the one test procedure its JSON names: a test per node, named
//! after it (`nodes::NAME`), which the build writes from the JSONs beside the procedures' modules
//! (`build/nodes.rs`). A procedure is a program testing any node given to it: those of a node type lie
//! in its `tests/`, those any may call at the root of `nodes/`. So a node failing is red under its own
//! test's name, and `scripts/check.py node NAME` runs its test alone.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use mr_core::guard::{NODE_SCORES, Records};
use mr_core::meta::{MadeNode, meaning};
use mr_core::scoring::{Bench, Sampling, Score, check, checked, each_at_once};
use mr_core::{Meaning, Node};
use mr_testing::around::around;

include!(concat!(env!("OUT_DIR"), "/tested.rs"));

/// The scores made of a node, by whoever asked first.
type Scores = Arc<OnceLock<Arc<Vec<Score>>>>;

/// The library whose nodes are tested, their records, and the scores made of them so far.
pub struct Tested {
    pub lib: Bench,
    pub records: Records,
    scores: Mutex<BTreeMap<String, Scores>>,
}

impl Tested {
    /// Those of the nodes of `lib`.
    fn new(lib: Bench) -> Tested {
        Tested { lib, records: Records::load(&Tested::recorded()).unwrap(), scores: Mutex::default() }
    }

    /// Where the records lie.
    pub fn recorded() -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(NODE_SCORES)
    }

    /// The declaration of the node `name`.
    pub fn node(&self, name: &str) -> Node {
        self.lib.node(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// The scores of the check of node `name`, made once however many tests ask (a probe's asks for
    /// its technique's), holding one of the machine's cores as every check does ([`each_at_once`]).
    pub fn scores(&self, name: &str) -> Arc<Vec<Score>> {
        let of = self.scores.lock().unwrap().entry(name.into()).or_default().clone();
        let made = of.get_or_init(|| each_at_once(&[name], |n| check(&self.lib, n, &Sampling::default())).remove(0).into());
        made.clone()
    }
}

/// Names a node whose every call is to fail, for the run of this binary
/// [`a_failing_node_is_red_under_its_own_name`] starts.
const PLANTED: &str = "MR_CHECK_PLANTED";

/// The library's nodes, one of them failing where [`PLANTED`] names it.
static TESTED: LazyLock<Tested> = LazyLock::new(|| {
    let mut lib = mr_testing::library();
    if let Ok(name) = std::env::var(PLANTED) {
        let c = lib.node(&name).expect("a node of the library");
        let new = c.new.clone();
        let failing = Node { new: mr_core::instance_maker(move |k| around(new(k), |_, _, _| panic!("planted"))), ..c };
        mr_testing::remade(&mut lib, name.leak(), mr_core::node_maker(move || failing.clone()));
    }
    Tested::new(lib)
});

/// Every node of the library has its test, and what the procedures ask of nodes by what they
/// declare some node declares: a knob with modes, functions differing in the APIs they have code
/// for, an answer to a corner case with made values, known answers, a truth.
#[test]
fn every_node_has_its_test() {
    let tested: Vec<&str> = NODES.to_vec();
    let lib = &TESTED.lib;
    let mut all: Vec<&str> = lib.nodes().iter().map(|(n, _)| *n).collect();
    all.sort_unstable();
    assert_eq!(tested, all);
    let named: usize = mr_testing::PROCEDURES.iter().map(|p| p.of.len()).sum();
    assert_eq!(named, all.len(), "each names one procedure");
    let made = lib.made();
    let scored: Vec<&MadeNode> = made.parts.iter().filter(|p| checked(lib).contains(&p.name)).collect();
    let mixed = |c: &Node| c.functions.iter().any(|f| c.functions.iter().any(|g| f.apis.iter().any(|a| !g.apis.contains(a))));
    let answers = |c: &Node| {
        let r = c.tested.and_then(|r| lib.node(r));
        r.is_some_and(|r| r.cases.covers.iter().any(|d| !d.case.made.is_empty() && against_reference::states(c, d.case.name)))
    };
    assert!(scored.iter().any(|p| against_reference::swept(&p.node).any(|k| !k.modes.is_empty())), "no knob with modes");
    assert!(scored.iter().any(|p| mixed(&p.node)), "no node whose functions differ in APIs");
    assert!(scored.iter().any(|p| answers(&p.node)), "no technique stating a case it can be scored on");
    let known = |reference| made.parts.iter().any(|p| (p.meaning == Some(Meaning::Reference)) == reference && !lib.known(p.name)().is_empty());
    assert!(known(true) && known(false), "no known answers");
    assert!(made.parts.iter().any(|p| p.node.outputs.iter().any(|o| o.truth_of.is_some())), "no node gives a truth");
}

/// Each node recorded is one the checks score: the record of one renamed or removed is found.
#[test]
fn every_record_is_of_a_node_scored() {
    let files = mr_core::guard::files(&Tested::recorded()).unwrap();
    let of: Vec<String> = files.iter().map(|f| f.file_stem().unwrap().to_string_lossy().into()).collect();
    let checked = checked(&TESTED.lib);
    let astray: Vec<&String> = of.iter().filter(|n| !checked.contains(&n.as_str())).collect();
    assert!(!of.is_empty() && astray.is_empty(), "recorded, and no node the checks score: {astray:?}");
}

/// Planted: a technique whose every call fails, in a run of this binary of its test, its
/// reference's and another's. Its own is red, naming it, and no other.
#[test]
fn a_failing_node_is_red_under_its_own_name() {
    let made = TESTED.lib.made();
    let failing = made.parts.iter().find(|p| p.meaning == Some(Meaning::Compared) && TESTED.lib.known(p.name)().is_empty() && p.node.functions.len() == 1);
    let failing = failing.expect("a technique of one function");
    let reference = failing.node.tested.expect("compared with one");
    let generator = made.parts.iter().find(|p| p.meaning == Some(Meaning::Generator) && p.node.inputs.is_empty()).expect("a generator").name;
    let test = |name: &str| mr_testing::test_name(module_path!(), name);
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &test(failing.name), &test(reference), &test(generator)])
        .env(PLANTED, failing.name)
        .env_remove("MR_CHECK_RECORD")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let ended = |name: &str, how: &str| said.lines().any(|l| l.starts_with(&format!("test {} ", test(name))) && l.ends_with(how));
    assert!(!ran.status.success() && ended(failing.name, "FAILED") && ended(reference, "ok") && ended(generator, "ok"), "{said}");
    assert!(said.contains("1 failed") && said.contains("planted"), "{said}");
    assert_eq!(meaning(&TESTED.lib, &TESTED.node(failing.name)), Some(Meaning::Compared));
}
