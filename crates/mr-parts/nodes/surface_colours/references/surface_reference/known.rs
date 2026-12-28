//! Known answers, worked by hand: a texture of two by two texels, red, green, blue and white, mapped
//! whole on every side of material 2 alone; its one level past the picture their mean, a half of every
//! colour.
use std::sync::Arc;

use crate::cone::Cone;
use crate::edges::{
    camera_data::View,
    surface_colour::Value,
    the_world::materials::{self, Material, levels, pictures::{self, Picture, Textures}},
};
use crate::spot::{InPicture, Spot};
use mr_core::known::{Expect, Known, KnownRun, given};

const RED: [f32; 3] = [1.0, 0.0, 0.0];
const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
const BLUE: [f32; 3] = [0.0, 0.0, 1.0];
const WHITE: [f32; 3] = [1.0; 3];
/// The materials' own colours.
const FLAT: [[f32; 3]; 3] = [[0.5, 0.25, 1.0], [0.25, 0.75, 0.125], [0.375, 0.5, 0.625]];

fn case(name: &'static str, pictures: bool, levels: bool, wants: Vec<(Spot, [f32; 3])>) -> Known {
    let asked = move |v: &Value| {
        let wrong = |(at, want): &(Spot, [f32; 3])| {
            let got = v.colour(at);
            (got != *want).then(|| format!("at {at:?}: {got:?}, expected {want:?}"))
        };
        wants.iter().filter_map(wrong).collect()
    };
    let texture = Textures::packed(&[Picture { size: [2, 2], texels: vec![RED, GREEN, BLUE, WHITE] }], &[[None; 6], [Some(0); 6], [None; 6]]);
    let inputs = vec![
        given(View::EMPTY),
        given(Arc::new(FLAT.map(|colour| Material { colour }).to_vec()) as materials::Value),
        pictures.then(|| given(Arc::new(texture.clone()) as pictures::Value)).flatten(),
        levels.then(|| given(Arc::new(levels::made(&texture)) as levels::Value)).flatten(),
    ];
    Known { name, at: vec![], runs: vec![KnownRun { inputs, expect: vec![Some(Expect::asked(asked))] }] }
}

/// Where a ray straight along -z met the side looking to +z of a cell of `material`, 4 away, at the
/// place `[u, v]` on it, as wide as `width` there.
fn met(material: u16, place: [f32; 2], width: f32) -> Spot {
    let cone = Cone { width, spread: 0.0 };
    Spot { material, side: 4, place, t: 4.0, dir: [0.0, 0.0, -1.0], n: [0.0, 0.0, 1.0], cone, ..Spot::default() }
}

/// The same, stating its own place in the map.
fn stated(material: u16, picture: u32, at: [f32; 2], width: f32) -> Spot {
    Spot { mapped: InPicture { picture, at }, stretch: [1.0; 2], steps: crate::spot::Strides { along: [1.0, 0.0], across: [0.0, 1.0] }, ..met(material, [0.25; 2], width) }
}

pub fn answers() -> Vec<Known> {
    let mean = [0.5; 3];
    vec![
        case("each material its own colour, past the list the last", false, false, vec![
            (met(1, [0.25; 2], 0.0), FLAT[0]), (met(2, [0.25; 2], 0.0), FLAT[1]), (met(9, [0.25; 2], 0.0), FLAT[2]), (stated(1, 2, [0.75; 2], 0.0), FLAT[0]),
        ]),
        case("a picture's texels on a side, a material without one", true, false, vec![
            (met(2, [0.25, 0.25], 0.0), RED), (met(2, [0.75, 0.25], 0.0), GREEN), (met(2, [0.25, 0.75], 8.0), BLUE), (met(1, [0.25, 0.25], 0.0), FLAT[0]),
        ]),
        // 1: a place showing no picture; 2: texture 0; 3: one there is not.
        case("places in the map the hits state", true, false, vec![
            (stated(2, 1, [0.25; 2], 0.0), FLAT[1]), (stated(1, 2, [0.75, 0.75], 0.0), WHITE), (stated(1, 2, [0.25, 0.75], 0.0), BLUE), (stated(1, 3, [0.25; 2], 0.0), FLAT[0]),
        ]),
        // Half a face wide the ray covers one texel, a whole face wide two: the level of their mean.
        case("the level the ray's footprint chooses", true, true, vec![
            (met(2, [0.75, 0.25], 0.0), GREEN), (met(2, [0.75, 0.25], 0.5), GREEN), (met(2, [0.75, 0.25], 1.0), mean), (stated(1, 2, [0.75, 0.75], 0.5), WHITE), (stated(1, 2, [0.75, 0.75], 1.0), mean),
        ]),
    ]
}
