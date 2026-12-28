use super::*;

/// Known answers: the cubes of the first six runs by where they lie, each value taking
/// what was held to what is, no cell given twice, and some cells staying as it steps on, those
/// of the first cube replaced: a stand-in, each cell full.
#[test]
fn a_cube_steps_on_goes_far_and_comes_back() {
    for seed in 1..4 {
        let instance = NodeInstance { seed, size: 8, step: 3, far: 100, run: 0, held: Held::new(), given: mr_core::GivenSoFar::new(volume::port(Out::changes)) };
        let mut held = Held::new();
        for (run, along) in [0, 3, 103, 3, 3, 6].into_iter().enumerate() {
            let next = instance.at(run as i32);
            assert!(!next.is_empty());
            for a in 0..3 {
                let lo = -4 + if hash(seed) >> a & 1 == 0 { along } else { -along };
                assert!(next.keys().all(|c| (lo..lo + 8).contains(&c[a])), "seed {seed}, run {run}, axis {a}");
            }
            let changes = between(&held, &next);
            assert_eq!(volume::breaches(&changes), vec![0; changes.len()]);
            let stay = held.keys().filter(|c| next.contains_key(*c)).count();
            let replaced = held.iter().filter(|(c, m)| next.get(*c).is_some_and(|n| n != *m)).count();
            assert_eq!(replaced, if run == 1 { stay } else { 0 });
            assert_eq!(next.len() == 512 && next.values().all(|&m| m == STAND_IN), run == 0);
            assert_eq!(changes.len(), held.len() + next.len() - 2 * stay + replaced);
            assert_eq!(stay > 0, [false, true, false, false, true, true][run], "seed {seed}, run {run}");
            volume::Cells::apply(&mut held, &changes);
            assert_eq!(held, next);
        }
    }
}
