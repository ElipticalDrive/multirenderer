use super::*;
use crate::edges::the_world::volume::Cells;
use mr_core::scoring::Sampling;

/// A check meets every run, each run of it a whole script from its start; every run keeps
/// the contract of changes and lies near the origin; the scripts empty the world and have a
/// change that changes nothing.
#[test]
fn a_check_meets_every_script_from_its_start() {
    let all = changes();
    picked::holds(&all);
    let length = Sampling::default().runs;
    assert_eq!(all.len() % length, 0);
    for seed in Sampling::default().seeds {
        assert_eq!(picked::which(seed, 0, all.len()) % length, 0, "seed {seed} starts within a script");
    }
    for near in [volume::NEAR_2_20, volume::NEAR_2_29] {
        assert_eq!(picked::inside(all.clone(), &near).len(), all.len(), "{}", near.name);
    }
    for (why, c) in &all {
        assert!(!volume::breaches(c).contains(&1), "{why}");
        assert!(c.iter().flat_map(|c| c.cell).all(|x| (-16..16).contains(&x)), "{why}");
    }
    let (mut emptied, mut idle) = (false, false);
    for script in all.chunks(length) {
        let mut world = BTreeMap::new();
        for (_, c) in script {
            let (before, all) = (world.clone(), c.len());
            Cells::apply(&mut world, c);
            emptied |= world.is_empty() && !before.is_empty();
            idle |= all > 0 && c.iter().any(|c| before.get(&c.cell) == Some(&c.material));
            assert!(world.len() < 1000, "{} cells", world.len());
        }
    }
    assert!(emptied && idle);
}

/// Known answers: a later box stands over an earlier one, a cell is set once.
#[test]
fn a_later_box_stands_over_an_earlier_one() {
    let got = set(&[([0; 3], [2, 1, 1], All(1)), ([1, 0, 0], [3, 1, 1], Checker(2)), ([0; 3], [1; 3], All(0))]);
    let want = [([0, 0, 0], 0), ([1, 0, 0], 1), ([2, 0, 0], 2)].map(Change::from);
    assert_eq!(got, want);
}
