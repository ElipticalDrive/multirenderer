//! Planted storages, one keeping the cells of a part of the world that left, one the materials of
//! a stand-in that was replaced, found by the generators the world lists.
use std::collections::BTreeMap;
use std::sync::Arc;

use mr_core::scoring::{Sampling, Score, check};
use mr_core::guard::key;
use mr_core::{Node, DynInstance, Io};

use crate::edges::the_world::volume::{self, Cells, Change};
use crate::edges::voxel_volume::{self, VoxelVolume};

mr_core::roles! { in { changes } out { volume } }

/// How far beyond the cells its newest changes set the storage [`Forgetful`] looks after its
/// cells: further than the runs of a world standing around the origin reach.
const LOOKS_AFTER: i32 = 32;

/// How a planted storage takes changes into its cells.
type Takes = fn(&mut BTreeMap<[i32; 3], u16>, &[Change]);

/// A storage of the cells its changes set, taking them in by a planted fault.
#[derive(Clone)]
struct Forgetful(BTreeMap<[i32; 3], u16>, Takes);

/// Forgets the cells that leave beyond [`LOOKS_AFTER`] of the newest set.
fn keeping_what_left(cells: &mut BTreeMap<[i32; 3], u16>, changes: &[Change]) {
    let (gone, come): (Vec<Change>, Vec<Change>) = changes.iter().partition(|c| c.material == 0);
    let near = |c: &Change| come.iter().any(|n| (0..3).all(|a| n.cell[a].abs_diff(c.cell[a]) <= LOOKS_AFTER as u32));
    let gone: Vec<Change> = gone.into_iter().filter(|c| come.is_empty() || near(c)).collect();
    cells.apply(&gone);
    cells.apply(&come);
}

/// Sets and clears cells, a full one set again keeping its first material.
fn keeping_the_first(cells: &mut BTreeMap<[i32; 3], u16>, changes: &[Change]) {
    let heard = |c: &&Change| c.material == 0 || !cells.contains_key(&c.cell);
    let heard: Vec<Change> = changes.iter().filter(heard).copied().collect();
    cells.apply(&heard);
}

impl VoxelVolume for Forgetful {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let cells = || self.0.keys().copied();
        let lo = cells().reduce(|a, b| [0, 1, 2].map(|i| a[i].min(b[i])));
        let hi = cells().reduce(|a, b| [0, 1, 2].map(|i| a[i].max(b[i])));
        (lo.unwrap_or([0; 3]), hi.map_or([0; 3], |c| c.map(|v| v + 1)))
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cell).copied().unwrap_or(0)
    }
}

impl DynInstance for Forgetful {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f != 0 {
            return voxel_volume::give(io, Out::volume, Arc::new(self.clone()));
        }
        let changes: &volume::Value = io.read(In::changes);
        (self.1)(&mut self.0, changes);
    }
}

/// A storage told nothing of which part of the world it holds is checked over parts arriving
/// and leaving: one planted that keeps the cells left far behind is exact over random changes
/// around the origin, every other cell right, and is found by the world held in part alone
/// (the same library without that generator does not see it); so is one that keeps the materials
/// of a part's stand-in when the part replaces it. The reference planted as a technique is exact
/// over both.
#[test]
fn a_storage_keeping_what_left_or_was_replaced_is_found() {
    const PLANTED: &str = "a_planted_storage";
    const PASSING: &str = "passing_cells";
    let with = |fault: Option<Takes>, passing: bool| {
        let mut lib = crate::checks::library();
        let judge = lib.made().of_type("changes_volume").find(|p| p.meaning == Some(mr_core::Meaning::Reference)).map(|p| p.name);
        let mut whole = Node { meta: &[], tested: judge, ..super::reference() };
        // Its volume alone, which the check asks around the origin.
        whole.inputs.truncate(1);
        whole.outputs.truncate(1);
        whole.functions.truncate(2);
        let planted = |takes: Takes| mr_core::instance_maker(move |_| Box::new(Forgetful(BTreeMap::new(), takes)));
        let c = match fault {
            Some(takes) => Node { new: planted(takes), code: vec![], ..whole },
            None => whole,
        };
        lib.nodes_mut().push((PLANTED, mr_core::node_of::<crate::nodes::changes_volume::ChangesVolume>(move || c.clone())));
        let all = lib.nodes().len();
        lib.nodes_mut().retain(|(n, _)| passing || *n != PASSING);
        assert_eq!(lib.nodes().len(), all - usize::from(!passing), "the generator is listed");
        check(&lib, PLANTED, &Sampling::default())
    };
    let exact = |scores: &[Score]| -> Vec<bool> {
        let ideal = |s: &Score| s.outcome.as_ref().unwrap_or_else(|e| panic!("{}: {}", key(s), e.why)).fraction() == 1.0;
        scores.iter().map(ideal).collect()
    };
    let left: (&str, Option<Takes>) = ("what left", Some(keeping_what_left));
    let first: (&str, Option<Takes>) = ("the first material", Some(keeping_the_first));
    for ((keeps, fault), passing) in [(left, false), (left, true), (first, false), (first, true), (("nothing", None), true)] {
        let scores = with(fault, passing);
        let fed = |s: &Score| s.outcome.as_ref().is_ok_and(|i| i.fed.iter().flatten().any(|p| p.starts_with(PASSING)));
        assert!(!scores.is_empty() && scores.iter().all(|s| fed(s) == passing), "{scores:?}");
        let exact = exact(&scores);
        assert!(exact.iter().all(|&e| e != (fault.is_some() && passing)), "keeps {keeps}, passing {passing}: {scores:?}");
    }
}
