//! Known answers, worked by hand: lights whose strengths are powers of two and their sums, their shares told by
//! the light, the point and the pixel, so that every product and sum is exact; where no share may be
//! asked, one of 1024, so any answer using it is wrong.
use std::sync::Arc;

use crate::edges::{
    camera_data::View,
    direct_light::Value,
    faintest_light,
    light_share::{self, Shares},
    the_world::{lighting::lights::{self, Light}, materials::pictures::{self, Picture, Textures}},
};
use mr_core::known::{Expect, Known, KnownRun, given};

/// The shares, by the point, the light and the pixel.
struct Told(fn([f32; 3], usize, [u32; 2]) -> [f32; 3]);

impl Shares for Told {
    fn share<const N: usize>(&self, p: [f32; 3], which: usize, px: [u32; 2]) -> [f32; N] {
        light_share::numbers((self.0)(p, which, px))
    }
}

const NEVER: [f32; 3] = [1024.0; 3];
const UP: [f32; 3] = [0.0, 1.0, 0.0];
const BACK: [f32; 3] = [0.0, 0.0, -1.0];

/// Where a surface is asked: the point, its orientation, the pixel and the light there.
type Asked = ([f32; 3], [f32; 3], [u32; 2], [f32; 3]);

fn case(name: &'static str, lights: Vec<Light>, told: fn([f32; 3], usize, [u32; 2]) -> [f32; 3], wants: Vec<Asked>) -> Known {
    let asked = move |v: &Value| {
        let wrong = |&(p, n, px, want): &Asked| {
            let got = v.direct(p, n, px);
            (got != want).then(|| format!("at {p:?} facing {n:?} for pixel {px:?}: {got:?}, expected {want:?}"))
        };
        wants.iter().filter_map(wrong).collect()
    };
    // The texture 0, (0.5, 0.25, 0.75) every way.
    let texture = Textures::packed(&[Picture { size: [1, 1], texels: vec![[0.5, 0.25, 0.75]] }], &[[None; 6]]);
    let inputs = vec![
        given(View::EMPTY),
        given(Arc::new(lights) as lights::Value),
        given(Arc::new(texture) as pictures::Value),
        given(Arc::new(Told(told)) as light_share::Value),
        given(faintest_light::held(24.0)),
    ];
    Known { name, at: vec![], runs: vec![KnownRun { inputs, expect: vec![Some(Expect::asked(asked))] }] }
}

/// The answers, a light's share seen per colour where `coloured`.
fn answers_of(coloured: bool) -> Vec<Known> {
    let o = [0.0; 3];
    let near = |k: f32| Light::direction(BACK, [0.5, 0.25, 1.0], k, 0.0);
    // The first light whole at pixel 0; at pixel 1 (0.5, 0.25, 0.75) of it, or its one number 0.5,
    // and half of the second, (1, 1, 0.5).
    let two = case(
        "two lights straight on, each by its share",
        vec![near(1.0), Light::direction(BACK, [1.0, 1.0, 0.5], 1.0, 0.0)],
        |_, which, px| match (px[0], which) {
            (0, 0) => [1.0; 3],
            (1, 0) => [0.5, 0.25, 0.75],
            (1, 1) => [0.5; 3],
            _ => [0.0; 3],
        },
        vec![
            (o, BACK, [0, 3], [0.5, 0.25, 1.0]),
            (o, BACK, [1, 3], if coloured { [0.75, 0.5625, 1.0] } else { [0.75, 0.625, 0.75] }),
            (o, BACK, [2, 3], o),
        ],
    );
    // Beside the light, away from it or looking nowhere, nothing, and no share asked; an ambient
    // light is no light of a place.
    let away = case(
        "surfaces turned from the light, an ambient light",
        vec![near(1.0), Light::ambient([1.0; 3], 1.0)],
        |_, _, _| NEVER,
        vec![(o, UP, [0, 0], o), (o, [0.0, 0.0, 1.0], [0, 0], o), (o, o, [0, 0], o)],
    );
    // A point light 2 above: its strength over the square of the distance, 1/4 of it; 4 above,
    // 1/16, and half of that seen; none beside it.
    let point = case(
        "a point light, nearer and farther",
        vec![Light::point([0.0, 2.0, 0.0], [1.0, 0.5, 2.0], 4.0)],
        |p, _, _| if p[1] == 0.0 { [1.0; 3] } else { [0.5; 3] },
        vec![(o, UP, [0, 0], [1.0, 0.5, 2.0]), ([0.0, -2.0, 0.0], UP, [0, 0], [0.125, 0.0625, 0.25]), (o, BACK, [0, 0], o)],
    );
    let textured = case(
        "a light through its texture",
        vec![near(1.0).textured(0, [0.0, 0.0, 1.0])],
        |_, _, _| [1.0; 3],
        vec![(o, BACK, [0, 0], [0.25, 0.0625, 0.75])],
    );
    // Of lights counting down to 2^-24, 2^-25 is too faint, its share not asked, and
    // 1/8 is not.
    let faint = case(
        "a light too faint to count, one strong enough",
        vec![near(f32::powi(2.0, -25)), near(0.125)],
        |_, which, _| if which == 1 { [1.0; 3] } else { [f32::powi(2.0, 25); 3] },
        vec![(o, BACK, [0, 0], [0.0625, 0.03125, 0.125])],
    );
    vec![two, away, point, textured, faint]
}

/// The answers of a node made with every feature.
pub fn answers() -> Vec<Known> {
    answers_of(true)
}

/// Those of a node made without coloured shadows: a share is one number.
#[cfg(test)]
pub fn grey() -> Vec<Known> {
    answers_of(false)
}
