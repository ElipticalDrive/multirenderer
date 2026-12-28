//! Known answers, by the solar-position rule on day 80, the declination 0: at noon on the equator the
//! sun stands overhead; at latitude 60 it stands 30 degrees over the southern horizon, its direction
//! (0, 1/2, sqrt(3) / 2). Both are high enough that it is white and of strength 1. Every number is the
//! same but the sun's direction, which is within 1e-6: the rule rounds its angles.
use std::sync::Arc;

use crate::edges::the_world::lighting::lights::{self, Light};
use mr_core::known::{Expect, Known, KnownRun, given};

fn case(name: &'static str, latitude: &'static str, lights: Vec<Light>, want: Vec<Light>) -> Known {
    let same = move |got: &lights::Value| {
        let but_its_place = |l: &Light| Light { at: [0.0; 3], ..*l };
        let near = |a: &Light, b: &Light| but_its_place(a) == but_its_place(b) && (0..3).all(|k| (a.at[k] - b.at[k]).abs() < 1e-6);
        let all = got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| near(a, b));
        if all { vec![] } else { vec![format!("{got:?}, not {want:?}")] }
    };
    Known { name, at: vec![("latitude", latitude)], runs: vec![KnownRun { inputs: vec![given::<lights::Value>(Arc::new(lights))], expect: vec![Some(Expect::asked(same))] }] }
}

pub fn answers() -> Vec<Known> {
    let sun = |toward| Light::direction(toward, [1.0; 3], 1.0, 0.25);
    let low = Light::direction([1.0, 0.0, 0.0], [0.5, 0.25, 0.125], 0.5, 0.25);
    let ambient = Light::ambient([1.0; 3], 0.35);
    vec![
        case("overhead", "0", vec![low, ambient], vec![sun([0.0, 1.0, 0.0]), ambient]),
        case("over the southern horizon", "60", vec![low], vec![sun([0.0, 0.5, 0.866_025_4])]),
        case("no sun first", "60", vec![ambient, low], vec![ambient, low]),
        case("no light", "60", vec![], vec![]),
    ]
}
