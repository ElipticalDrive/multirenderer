use super::*;

/// A stretch does the less the shorter it is, as every medium's: no more than a quarter of its
/// length, to the light kept and added alike, so one too short for an `f32` sum of distances
/// to hold changes a colour by no more than the rounding of that sum.
#[test]
fn a_stretch_does_no_more_than_its_length_allows() {
    let ray = Ray { origin: [0.1, 5.9, -3.0], dir: [0.6, -0.64, 0.48] };
    for length in [1.0, 0.25, 1.0 / 1024.0, 2.0f32.powi(-20), 2.0f32.powi(-40)] {
        for which in 0..8 {
            for from in [0.0, 11.910_309, 300.0] {
                let Seen { kept, added } = Told.seen(&ray, from, length, which, [3, 0]);
                let most = kept.iter().map(|k| 1.0 - k).chain(added).fold(0.0, f32::max);
                // What 1 - k is rounded by.
                assert!(most <= length / 4.0 + f32::EPSILON, "medium {which} over {length} from {from}: {most}");
            }
        }
    }
}
