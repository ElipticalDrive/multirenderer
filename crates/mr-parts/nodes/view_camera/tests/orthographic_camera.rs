use super::*;

/// An orthographic camera's footprint stays as wide at every distance, as its rays stay apart.
#[test]
fn its_footprint_is_its_rays_width() {
    camera::footprint_holds(&Orthographic::looking([-30.0, 12.0, -40.0], [2.5, 0.5, 0.5], 20.0, 0.0), 1.0);
}

#[test]
fn a_point_of_a_pixel_s_ray_is_seen_at_that_pixel() {
    let cam = Orthographic::looking([-30.0, 12.0, -40.0], [2.5, 0.5, 0.5], 20.0, 0.25);
    camera::pixel_holds(&cam);
    assert_eq!(cam.pixel([-62.5, 23.5, -80.5], [33, 33]), None);
}

/// A column of pixels whose rays start exactly in the plane between two layers of cells starts
/// there, not a rounding step beside it, where its rays would meet the cells of one side alone.
#[test]
fn a_column_exactly_between_cells_stays_there() {
    for ([w, h], height) in [([9, 24], 12.0), ([9, 24], 24.0), ([33, 33], 33.0), ([7, 3], 3.0)] {
        let cam = Orthographic::looking([-6.0, 2.5, -9.0], [-6.0, 2.5, 4.0], height, 0.0);
        for x in 0..w {
            let across = (f64::from(x) * 2.0 + 1.0 - f64::from(w)) / f64::from(h) * f64::from(height) / 2.0;
            if across.fract() == 0.0 {
                assert_eq!(f64::from(cam.ray([x, 0], [w, h]).ray.origin[0]), -6.0 - across, "column {x} of {w}x{h}, {height} high");
            }
        }
    }
}

#[test]
fn rays_are_parallel_and_their_origins_span_the_height() {
    let view = View { eye: [1.0, 2.0, 3.0], target: [5.0, 2.0, 3.0], ..View::EMPTY };
    let cam = Orthographic::looking(view.eye, view.target, 10.0, 0.0);
    let screen = [21, 11];
    for y in 0..screen[1] {
        for x in 0..screen[0] {
            assert_eq!(cam.ray([x, y], screen).dir, [1.0, 0.0, 0.0]);
        }
    }
    // Pixel centres: the middle one at the eye, the top row's 5 cells less half a pixel
    // above it, the last column's half the width less half a pixel to the side.
    let mid = cam.ray([10, 5], screen).origin;
    assert!(math::sub(mid, view.eye).iter().all(|d| d.abs() < 1e-6), "{mid:?}");
    let top = cam.ray([10, 0], screen).origin;
    assert!((top[1] - (2.0 + 5.0 - 10.0 / 22.0)).abs() < 1e-5, "{top:?}");
    let side = cam.ray([20, 5], screen).origin;
    let dist = math::sub(side, view.eye).iter().map(|d| d * d).sum::<f32>().sqrt();
    assert!((dist - (10.0 * 21.0 / 11.0 / 2.0 - 10.0 / 22.0)).abs() < 1e-4, "{side:?}");
    assert_eq!(Orthographic::of_words(&cam.words()).words(), cam.words());
}
