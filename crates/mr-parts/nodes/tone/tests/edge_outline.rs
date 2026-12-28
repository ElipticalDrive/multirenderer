use crate::image::Rgb;
use super::{field, outline};

/// `strength` 0 the input bit for bit; a flat image untouched at any strength; a vertical
/// step from 0 to 1 at full strength: the two columns at it black, the others kept.
#[test]
fn a_step_is_outlined_and_0_gives_the_input() {
    let size = [4, 3];
    let colour = |i: u32| [i as f32 / 7.0, -0.0, 1.0 / (i as f32 + 1.0)];
    let colours: Vec<Rgb> = (0..12).map(colour).map(Rgb).collect();
    let flat = vec![Rgb([0.5f32; 3]); 12];
    let step: Vec<Rgb> = (0..12).map(|i| [(i % 4 / 2) as f32; 3]).map(Rgb).collect();
    for i in 0..12u32 {
        let px = [i % 4, i / 4];
        let same = outline(&colours, px, size, 0.0).map(f32::to_bits);
        assert_eq!(same, field::clamped_at(&colours, px, [0, 0], size).map(f32::to_bits));
        assert_eq!(outline(&flat, px, size, 1.0), Rgb([0.5; 3]));
        let want = if px[0] == 2 { Rgb([0.0; 3]) } else { step[i as usize] };
        assert_eq!(outline(&step, px, size, 1.0), want, "{px:?}");
    }
}
