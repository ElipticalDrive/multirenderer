use super::*;

/// Over many pixels, in runs and seeds and about orientations along the axes and between them, the
/// directions drawn are unit vectors into the side looked to, a quarter of them within 30 degrees of
/// the surface and their height 2/3 in the mean, as the cosine has them, turned evenly about the
/// orientation; with none, even over the sphere: each within four deviations of so many draws.
#[test]
fn directions_are_drawn_as_densely_as_the_cosine() {
    let (side, draws) = (128u32, 128.0 * 128.0);
    let near = |what: &str, got: f64, want: f64, deviation: f64| {
        assert!((got - want).abs() <= 4.0 * deviation / f64::sqrt(draws), "{what}: {got}, by the cosine {want}");
    };
    for (n, across) in [([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), ([0.6, 0.0, -0.8], [0.8, 0.0, 0.6]), ([0.0; 3], [0.0, 1.0, 0.0])] {
        for (seed, one_run) in [(1, 0), (1, 7), (3, 1)] {
            let along = |d: [f32; 3], a: [f32; 3]| (0..3).map(|k| f64::from(d[k]) * f64::from(a[k])).sum::<f64>();
            let all: Vec<_> = (0..side * side).map(|i| drawn(seed, [i % side, i / side], one_run, n)).collect();
            assert!(all.iter().all(|&d| (along(d, d) - 1.0).abs() < 1e-4 && along(d, n) >= -1e-3), "{n:?}");
            let mean = |f: &dyn Fn([f32; 3]) -> f64| all.iter().map(|&d| f(d)).sum::<f64>() / draws;
            near("sideways", mean(&|d| along(d, across)), 0.0, 0.58);
            if n == [0.0; 3] {
                near("one way's square", mean(&|d| along(d, across).powi(2)), 1.0 / 3.0, 0.3);
            } else {
                near("within 30 degrees of the surface", mean(&|d| f64::from(u8::from(along(d, n) < 0.5))), 0.25, 0.433);
                near("height", mean(&|d| along(d, n)), 2.0 / 3.0, 0.236);
            }
        }
    }
}
