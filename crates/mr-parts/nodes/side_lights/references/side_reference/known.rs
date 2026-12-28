//! Known answers, worked by hand: a sky of another light on each side, lights whose strengths are sums
//! of a few powers of two, so that every sum is exact; of lights counting down to 2^-24, 2^-25 is
//! too faint and 1/8 is not.
use std::sync::Arc;

use crate::edges::{
    camera_data::View,
    faintest_light,
    side_light::Value,
    the_world::lighting::{lights::{self, Light}, sky::Lights},
};
use mr_core::known::{Expect, Known, KnownRun, given};

const SKY: Lights = Lights { sky: [0.5, 0.25, 0.125], sides: [0.5, 0.25, 1.0, 0.125, 0.75, 0.375] };

/// The light of surfaces oriented so under `sky` among `lights`, at a point and pixel that change nothing.
fn case(name: &'static str, sky: Lights, lights: Vec<Light>, wants: Vec<([f32; 3], [f32; 3])>) -> Known {
    let asked = move |v: &Value| {
        let wrong = |&(n, want): &([f32; 3], [f32; 3])| {
            let got = [v.side([0.5, 7.25, -3.0], n, [0, 0]), v.side([-2.0, 0.0, 9.5], n, [3, 5])];
            (got != [want; 2]).then(|| format!("facing {n:?}: {got:?}, expected {want:?}"))
        };
        wants.iter().filter_map(wrong).collect()
    };
    let inputs = vec![given(View::EMPTY), given(sky), given(Arc::new(lights) as lights::Value), given(faintest_light::held(24.0))];
    Known { name, at: vec![], runs: vec![KnownRun { inputs, expect: vec![Some(Expect::asked(asked))] }] }
}

pub fn answers() -> Vec<Known> {
    let (x, z) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let falls = Light::ambient([1.0, 0.5, 0.25], 0.5);
    // A light with a direction or a place is no light of a side.
    let placed = [Light::direction([0.0, 0.0, 1.0], [1.0; 3], 1.0, 0.0), Light::point([0.5, 8.0, -3.0], [1.0; 3], 4.0)];
    vec![
        case("the sky alone, each side its own light", SKY, vec![], vec![
            (x, [0.5; 3]), ([-1.0, 0.0, 0.0], [0.25; 3]), ([0.0, 1.0, 0.0], [1.0; 3]), ([0.0, -1.0, 0.0], [0.125; 3]), (z, [0.75; 3]), ([0.0, 0.0, -1.0], [0.375; 3]),
            // Between two sides, the one looked most to; none, as facing up.
            ([0.6, 0.0, -0.8], [0.375; 3]), ([0.0; 3], [1.0; 3]),
        ]),
        case("two ambient lights among others", SKY, vec![placed[0], falls, placed[1], Light::ambient([0.25, 0.0, 1.0], 1.0)], vec![(x, [1.25, 0.75, 1.625]), (z, [1.5, 1.0, 1.875])]),
        // Under a sky of no light: of a sum with more, what is so faint rounds away.
        case("ambient lights too faint to count, one strong enough by one colour", Lights { sides: [0.0; 6], ..SKY }, vec![Light::ambient([1.0; 3], f32::powi(2.0, -25)), Light::ambient([1.0, 0.5, 0.0], 0.125)], vec![(x, [0.125, 0.0625, 0.0])]),
    ]
}
