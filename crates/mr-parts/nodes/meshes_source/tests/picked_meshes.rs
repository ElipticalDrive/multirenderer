use super::*;
use mr_core::scoring::Sampling;

/// A check meets every run, each run of it a whole script from its start, and no run names a piece
/// twice.
#[test]
fn a_check_meets_every_script_from_its_start() {
    let all = changes(0);
    picked::holds(&all);
    let length = Sampling::default().runs;
    assert_eq!(all.len() % length, 0);
    for seed in Sampling::default().seeds {
        assert_eq!(picked::which(seed, 0, all.len()) % length, 0, "seed {seed} starts within a script");
    }
    for (why, changes) in &all {
        let pieces: std::collections::BTreeSet<_> = changes.iter().map(Change::id).collect();
        assert_eq!(pieces.len(), changes.len(), "{why}");
    }
}
