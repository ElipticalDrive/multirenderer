//! Known answers, derived by hand at the default weight 1/4: last + (c - last) / 4 is 1/4 for
//! colour 1 over a black last image (the first run), 3/4 for colour 0 over a last 1, the
//! colour itself where both agree, 1.75 for colour 1 over a last 2, -0.25 for colour -1 over
//! black (negative colours blended as they are). Every one is exact in f32. So it is from the second run
//! on, where the camera stands or went on as told; in the first, or told nothing, or set elsewhere, it
//! is the colour.
use std::sync::Arc;

use crate::edges::camera_data::View;
use crate::edges::field::{self, Field};
use crate::image::Rgb;
use mr_core::known::{Expect, KnownRun, Known, given};

fn case(name: &'static str, w: u32, h: u32, colours: Vec<impl Into<Rgb>>, last: Vec<impl Into<Rgb>>, blended: Vec<impl Into<Rgb>>) -> Known {
    let colours: Vec<Rgb> = colours.into_iter().map(Into::into).collect();
    let last: Vec<Rgb> = last.into_iter().map(Into::into).collect();
    let blended: Vec<Rgb> = blended.into_iter().map(Into::into).collect();
    let colours: field::Value<Rgb> = Arc::new(Field { values: colours });
    let last: field::Value<Rgb> = Arc::new(Field { values: last });
    let want: field::Value<Rgb> = Arc::new(Field { values: blended });
    let view = View { w, h, ..View::EMPTY };
    let run = |want: &field::Value<Rgb>| KnownRun { inputs: vec![given(colours.clone()), given(last.clone()), given(view)], expect: vec![Some(Expect::stored(want.clone()))] };
    Known { name, at: vec![], runs: vec![run(&colours), run(&want)] }
}

/// Colour 1 over a last 0 in every run: the camera at `x`, told `speed` along x, at the moment given;
/// 1/4 where it is blended, 1 where the history starts over.
fn along(name: &'static str, runs: &[(f32, f32, u32, f32)]) -> Known {
    let one = |c: f32| -> field::Value<Rgb> { Arc::new(Field { values: vec![Rgb([c; 3])] }) };
    let run = |&(x, speed, moment, want): &(f32, f32, u32, f32)| {
        let mut view = View { eye: [x, 0.0, 0.0], target: [x, 0.0, 1.0], w: 1, h: 1, ..View::EMPTY };
        view.motion.moment = moment;
        view.motion.terms[0][0] = speed;
        KnownRun { inputs: vec![given(one(1.0)), given(one(0.0)), given(view)], expect: vec![Some(Expect::stored(one(want)))] }
    };
    Known { name, at: vec![], runs: runs.iter().map(run).collect() }
}

pub fn answers() -> Vec<Known> {
    vec![
        case(
            "black last image, equal, brighter and darker last, negative",
            2,
            2,
            vec![[1.0, 0.0, 0.5], [1.0, 2.0, -1.0], [0.0, 0.0, 0.0], [4.0, 1.0, 0.25]],
            vec![[0.0, 1.0, 0.5], [2.0, 2.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.25]],
            vec![[0.25, 0.75, 0.5], [1.75, 2.0, -0.25], [0.0, 0.0, 0.0], [1.0, 0.25, 0.25]],
        ),
        case("one pixel", 1, 1, vec![[1.0, 0.0, 3.0]], vec![[1.0, 1.0, 1.0]], vec![[1.0, 0.75, 1.5]]),
        // Half a second at 2 a second, one unit; a run left out, two; then at rest.
        along("a camera told its way", &[(0.0, 0.0, 0, 1.0), (1.0, 2.0, 500_000, 0.25), (3.0, 2.0, 1_500_000, 0.25), (3.0, 0.0, 1_500_000, 0.25)]),
        along("one told nothing, then at rest", &[(0.0, 0.0, 0, 1.0), (1.0, 0.0, 0, 1.0), (1.0, 0.0, 0, 0.25)]),
        along("one set elsewhere as it moves", &[(0.0, 2.0, 0, 1.0), (9.0, 2.0, 500_000, 1.0), (10.0, 2.0, 1_000_000, 0.25)]),
    ]
}
