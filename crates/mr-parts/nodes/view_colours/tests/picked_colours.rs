use super::*;

/// A run of the size the generators of views give holds every pattern whole, whatever the
/// seed; every channel lies in [0, 4).
#[test]
fn one_run_holds_every_pattern_whole() {
    let all = patterns();
    picked::holds(&all);
    for seed in 1..=12 {
        let mut pixels = vec![0; all.len()];
        for y in 0..31 / SIDE * SIDE {
            for x in 0..33 / SIDE * SIDE {
                pixels[place([x, y], 33, seed, all.len()).0] += 1;
            }
        }
        assert!(pixels.iter().all(|&n| n >= SIDE * SIDE), "seed {seed}: {pixels:?}");
    }
    for (why, pattern) in &all {
        let channels = (0..SIDE * SIDE).flat_map(|i| pattern(i % SIDE, i / SIDE));
        assert!(channels.into_iter().all(|c| (0.0..4.0).contains(&c)), "{why}");
    }
}
