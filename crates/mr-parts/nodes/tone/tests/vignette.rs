use super::scale;

/// Over every pixel of images from 1x1 to 33x20 at three strengths, within 4 rounding steps
/// of the f64 scale (or 1e-6 of it near 0).
#[test]
fn within_rounding_of_the_plain_scale() {
    for (w, h) in [(1, 1), (2, 2), (4, 1), (33, 20), (7, 13)] {
        for s in [0.5_f32, 1.0, 0.0] {
            for y in 0..h {
                for x in 0..w {
                    let at = |p: u32, n: u32| (p as f64 + 0.5) / n as f64 * 2.0 - 1.0;
                    let (u, v) = (at(x, w), at(y, h));
                    let b = (1.0 - s as f64 * (u * u + v * v) / 2.0).max(0.0) as f32;
                    let a = scale([x, y], [w, h], s);
                    let steps = (a.to_bits() as i64 - b.to_bits() as i64).abs();
                    assert!(steps <= 4 || (a - b).abs() < 1e-6, "{x}, {y} of {w}x{h} at {s}: {a} against {b}");
                }
            }
        }
    }
    assert_eq!(scale([0, 0], [1, 1], 0.5), 1.0);
    assert_eq!(scale([0, 0], [2, 2], 0.5), 0.875);
}
