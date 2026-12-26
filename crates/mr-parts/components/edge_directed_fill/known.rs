//! Known answers, derived by hand, on a 4 x 3 frame: the only pixel not cast with all four
//! neighbours inside it is (2, 1), filled along a vertical depth edge (the pair above and
//! below); the others, at the border, take their nearest neighbour. Stated by the pixel, row by row,
//! whose hit and ray a pixel is given.
use crate::edges::ray_query::{Full, Hit};
use crate::nodes::hits_filled::known;
use mr_core::known::Known;

fn hit(t: f32) -> Hit<Full> {
    Hit::new(t, [t as i32, 0, 0], 1).orientation(|| [0.0, 0.0, 1.0])
}

pub fn answers() -> Vec<Known> {
    let (n, f, junk) = (hit(1.0), hit(9.0), hit(0.25));
    // n - f -        n n f f
    // - n - f   ->   n n f f     ((2, 1): left n, right f, above and below f)
    // n - f -        n n f f
    let hits = [n, junk, f, junk, junk, n, junk, f, n, junk, f, junk];
    vec![known("a vertical depth edge", [4, 3], hits.to_vec(), vec![0, 0, 2, 2, 0, 5, 2, 7, 8, 8, 10, 10])]
}
