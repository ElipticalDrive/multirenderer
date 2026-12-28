use super::*;
use crate::edges::ray_query::{RayQuery, Set};
use crate::edges::camera::Pinhole;
use crate::edges::ray_query::Full;
use mr_core::Ray;

/// A query answering every ray with a hit naming its direction's bits.
struct Echo;

impl RayQuery<Full> for Echo {
    fn cast(&self, ray: &Ray, _: Reach) -> Option<Hit<Full>> {
        let c = ray.dir.map(|d| d.to_bits() as i32);
        Some(ray_query::axis_hit(1.0, c, [0, 0, 1], 1))
    }
}

#[test]
fn each_run_one_sub_pixel_for_every_pixel_and_grid_one_gives_the_centres() {
    let cam = Pinhole::looking([1.0, 2.0, 3.0], [4.0, 1.0, -2.0], 60.0, 0.25);
    let mut seen = std::collections::HashSet::new();
    for (seed, grid) in [(1, 4), (7, 3), (3, 1)] {
        let mut instance = NodeInstance { seed, grid, tmax: 1000.0, run: 0, held: 0 };
        for _ in 0..200 {
            advance(&mut instance);
            let j = instance.jitter();
            assert!(j[0] < grid && j[1] < grid);
            seen.insert((grid, j));
            for (px, screen) in [([0, 0], [7, 5]), ([6, 4], [7, 5]), ([3, 9], [16, 10])] {
                let got: Hit<Full> = hits(&instance, px, screen, &cam, &ray_query::Kept(Echo), (Full::NONE, Full::NONE));
                // The finer grid's ray, the footprint its pixel's.
                let fine = cam.ray([px[0] * grid + j[0], px[1] * grid + j[1]], [screen[0] * grid, screen[1] * grid]);
                let want = crate::cone::Cast { cone: cam.ray(px, screen).cone, ..fine };
                assert_eq!(got, Echo.cast(&want, Reach::to(1000.0)).expect("a hit").placed(&want));
                // The camera given is the one cast by: its ray that ray, and the place it
                // sees a point of it at that pixel.
                let given = camera(&instance, &cam);
                assert_eq!(given.ray(px, screen), want);
                let on = [0, 1, 2].map(|k| want.origin[k] + 3.0 * want.dir[k]);
                let at = given.pixel(on, screen).expect("in front");
                assert!((0..2).all(|a| (at[a] - px[a] as f32).abs() < 1e-3), "{at:?} for {px:?}");
                let [x0, y0, x1, y1] = given.bounds(&[on], screen);
                assert!((x0..x1).contains(&px[0]) && (y0..y1).contains(&px[1]));
                if grid == 1 {
                    let ray = cam.ray(px, screen);
                    assert_eq!(got, Echo.cast(&ray, Reach::to(1000.0)).expect("a hit").placed(&ray));
                }
            }
        }
    }
    // Every sub-pixel is drawn over 200 runs.
    assert_eq!(seen.len(), 16 + 9 + 1);
}
