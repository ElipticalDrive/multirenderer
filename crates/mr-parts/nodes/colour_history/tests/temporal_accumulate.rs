use crate::image::Rgb;
use super::NodeInstance;
use crate::edges::field::own;
use crate::edges::field::mean::rounded_sum;
use crate::same_bits::{Made, same_bits};

/// Per pixel, each channel is `last + w c - w last` (each product exact in f64) rounded
/// once, as the reference gives it; a black last image gives `w` times the colour.
#[test]
fn each_channel_the_exact_blend() {
    let make = |m: &mut Made, _: usize| {
        let c = [m.tie(-1.0, 2.0), m.tie(-1.0, 2.0), m.tie(-1.0, 2.0)];
        let last = if m.chance(1, 4) { c } else { [m.tie(-1.0, 2.0), m.tie(0.0, 2.0), 0.0] };
        (c, last, [0.25_f32, 0.1, 1.0, 0.0][m.below(4) as usize])
    };
    let ours = |(c, l, w): &([f32; 3], [f32; 3], f32)| NodeInstance { w: *w }.blended(own(&Rgb(*c)), own(&Rgb(*l)))([0; 2]).map(f32::to_bits);
    let reference = |(c, l, w): &([f32; 3], [f32; 3], f32)| {
        [0, 1, 2].map(|k| {
            let (c, l, w) = (f64::from(c[k]), f64::from(l[k]), f64::from(*w));
            rounded_sum(&[l, w * c, -w * l]).to_bits()
        })
    };
    same_bits(3000, 11, make, ours, reference);
    assert_eq!(NodeInstance { w: 0.25 }.blended(own(&Rgb([1.0, 2.0, -1.0])), own(&Rgb([0.0; 3])))([0; 2]), Rgb([0.25, 0.5, -0.25]));
}
