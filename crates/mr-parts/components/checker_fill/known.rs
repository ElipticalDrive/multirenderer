//! Known answers, derived by hand: in a 3 x 3 frame the cast pixels (even x + y) hold hits at
//! t 1 to 5 (corners and centre, one a miss), the others junk that must not show; each of those
//! takes its nearest neighbour; a row with a tie (the left one wins) and a column; one pixel. Each
//! stated by the pixel, row by row, whose hit and ray a pixel is given.
use crate::edges::ray_query::{Full, Hit};
use crate::nodes::hits_filled::known;
use mr_core::known::Known;

fn hit(t: f32, x: i32) -> Hit<Full> {
    Hit::new(t, [x, 0, 0], 1).orientation(|| [0.0, 0.0, 1.0])
}

pub fn answers() -> Vec<Known> {
    let junk = hit(0.25, 9);
    let (a, b, c, d, e) = (hit(1.0, 1), hit(2.0, 2), Hit::MISS, hit(4.0, 4), hit(5.0, 5));
    vec![
        // a - b        a a b
        // - c -   ->   a c b     (c a miss: its neighbours take a hit beside it)
        // d - e        d d e
        known("3 x 3", [3, 3], vec![a, junk, b, junk, c, junk, d, junk, e], vec![0, 0, 2, 0, 4, 2, 6, 6, 8]),
        known("a tie in a row", [3, 1], vec![hit(2.0, 1), junk, hit(2.0, 2)], vec![0, 0, 2]),
        known("a column, a miss above", [1, 3], vec![Hit::MISS, junk, b], vec![0, 2, 2]),
        known("one pixel", [1, 1], vec![junk], vec![0]),
    ]
}
