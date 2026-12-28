use super::{covered, mean, span};
use crate::image::Rgb;

/// Whatever the two sizes, the pixels a new one meets are covered by as much as it is long, and
/// all new ones together cover each pixel whole.
#[test]
fn the_new_pixels_cover_the_picture_once() {
    for from in 1..14u32 {
        for to in 1..14u32 {
            let mut whole = vec![0; from as usize];
            for x in 0..to {
                let s = span(x, from, to);
                let met: Vec<u32> = (s[0] / s[2]..s[1].div_ceil(s[2])).collect();
                met.iter().for_each(|&i| whole[i as usize] += covered(i, s));
                assert_eq!(met.iter().map(|&i| covered(i, s)).sum::<u32>(), s[1] - s[0], "{x} of {to} in {from}");
            }
            assert!(whole.iter().all(|&w| w == span(0, from, to)[2]), "{from} to {to}: {whole:?}");
        }
    }
}

/// At equal sizes every colour is itself, bit for bit.
#[test]
fn at_its_own_size_a_picture_is_itself() {
    let colours: Vec<Rgb> = (0..35).map(|i| Rgb([i as f32 * 0.1, 1.0 / (i + 1) as f32, 1.0e-30])).collect();
    for i in 0..35u32 {
        let c = mean(&colours, [7, 5], [i % 7, i / 7], [7, 5]);
        assert_eq!(c.map(f32::to_bits), colours[i as usize].map(f32::to_bits));
    }
}
