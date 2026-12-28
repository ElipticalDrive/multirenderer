//! Known answers, by hand: halves of small whole numbers, each exact in f32.
use mr_core::known::Known;
use mr_parts::{edges::camera_data::View, image::Rgb};
use mr_testing::edges::field;

pub fn answers() -> Vec<Known> {
    let view = |w| View { eye: [0.0; 3], target: [0.0, 0.0, 1.0], w, h: 1, fov: 60.0, shift: 0.0, height: 32.0, number: 0, motion: Default::default() };
    let case = |name, w, colours: Vec<[f32; 3]>, halves: Vec<[f32; 3]>| field::known::case::<Rgb, Rgb, _>(name, view(w), colours, halves);
    vec![
        case("two pixels, a negative channel", 2, vec![[0.0, 1.0, 2.0], [3.0, -1.0, 0.5]], vec![[0.0, 0.5, 1.0], [1.5, -0.5, 0.25]]),
        case("one pixel", 1, vec![[4.0, 6.0, 8.0]], vec![[2.0, 3.0, 4.0]]),
    ]
}
