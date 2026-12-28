use mr_seeded::unit;
use crate::image::Rgb;
use super::{bayer, level};

const TABLE: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// The bits give the table at every pixel of a 9x9 area; over a few thousand colours
/// (levels, halves between levels, out of range) at every entry the level is the f64
/// one's, or one apart where 255 c + t lies within 1e-4 of a whole number.
#[test]
fn levels_of_the_plain_table_in_f64() {
    for y in 0..9 {
        for x in 0..9 {
            assert_eq!(bayer([x, y]), TABLE[y as usize % 4][x as usize % 4], "at {x}, {y}");
        }
    }
    let mut s = 0x1234_5678_u64;
    let mut cs: Vec<f32> = vec![0.0, 1.0, -1.0, 2.0, 0.5, 127.5 / 255.0, 1.0 / 255.0];
    for k in 0..4000 {
        let r = unit(&mut s);
        cs.push(if k % 2 == 0 { r * 1.2 - 0.1 } else { (r * 255.0).floor() / 255.0 });
    }
    for &c in &cs {
        for (y, row) in TABLE.iter().enumerate() {
            for (x, &m) in row.iter().enumerate() {
                let v = (c as f64).clamp(0.0, 1.0) * 255.0 + (m as f64 + 0.5) / 16.0;
                let want = v.floor().min(255.0) as u8;
                let got = level([x as u32, y as u32], &Rgb([c, c, c])).levels()[0];
                let near = (v - v.round()).abs() < 1e-4;
                assert!(got == want || near && got.abs_diff(want) == 1, "c {c} M {m}: {got} against {want}");
            }
        }
    }
}
