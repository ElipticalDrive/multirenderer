//! Known answers, derived by hand from a look given here (not any world's): a query answering only
//! bounce rays (t up to 8) from points at x < 1, each with a hit at t = 0 on cell (0, 0, 3)'s +z, so
//! the bounce brings the same whatever direction is drawn, in every run, and its hit point is where
//! the bounce leaves; what the lights bring there told by the point.
//! Factors are powers of two and their sums, so every product is exact.
use std::sync::Arc;

use crate::edges::{
    arriving_light::Value,
    camera_data::View,
    direct_light::{self, Direct},
    light_reach,
    ray_query::{self, Exit, Full, Hit, RayQuery, Reach},
    side_light::{self, Side},
    surface_colour::{self, Surface},
    the_world::{
        lighting::sky::Lights,
        materials::{pictures::{self, Textures}, transmission::{self, Transmission}},
    },
};
use crate::spot::Spot;
use mr_core::Ray;
use mr_core::known::{Expect, KnownRun, Known, given};

/// Meets bounce rays from points at x < 1 at once, in cell (0, 0, 3); of a point before z = 4, off
/// a face looking to -z, only those heading to that side; or nothing.
struct Floor {
    /// Whether it is there at all.
    there: bool,
}

const FLOOR: Hit<Full> = ray_query::axis_hit(0.0, [0, 0, 3], [0, 0, 1], 1);

impl RayQuery<Full> for Floor {
    fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Full>> {
        let turned = ray.origin[2] >= 4.0 || ray.dir[2] <= 0.0;
        (self.there && ray.origin[0] < 1.0 && turned && reach == Reach::to(8.0)).then_some(FLOOR)
    }
}

/// The colour of each material: 1 letting no light through, 2 (water, white) half of it.
struct Coloured;

impl Surface for Coloured {
    fn colour(&self, at: &Spot) -> [f32; 3] {
        [[0.5, 0.25, 1.0], [1.0; 3]][usize::from(at.material) - 1]
    }
}

/// The light of the side looked to: [`SKY`]'s.
struct Falls;

impl Side for Falls {
    fn side(&self, _: [f32; 3], n: [f32; 3], _: [u32; 2]) -> [f32; 3] {
        [SKY.side(n); 3]
    }
}

/// What the lights bring to the points a bounce may meet something at: y tells them apart.
struct Told;

impl Direct for Told {
    fn direct(&self, p: [f32; 3], n: [f32; 3], _: [u32; 2]) -> [f32; 3] {
        let met = n == [0.0, 0.0, 1.0] && (p[2] == 4.0 || p[2] == 4.0 + 1.0 / 1024.0);
        if !met { [1024.0; 3] } else if p[1] == 0.5 { [0.0; 3] } else { [0.25, 0.0625, 0.75] }
    }
}

const SKY: Lights = Lights { sky: [0.5, 0.25, 0.125], sides: [0.5, 0.25, 1.0, 0.125, 0.75, 0.375] };

/// What is met by the rays asked for the truth: nothing; all heading to +x, a wall facing -x; all
/// heading up, a lid 100 away, past the reach of the one ray drawn, facing down.
enum Shape {
    Open,
    Side,
    Lid,
    /// A lid 4 above the origin, facing down, met by rays reaching 8 where at most 60 degrees from
    /// straight up.
    Low,
    /// Water 1 deep over the origin, a ray starting within it, and above it nothing or, 2 above the
    /// origin, a lid facing down.
    Water { lid: bool },
}

impl RayQuery<Full> for Shape {
    fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Full>> {
        let (y, up) = (ray.origin[1], ray.dir[1]);
        let (met, hit) = match self {
            Shape::Water { .. } if up <= 0.0 => (false, FLOOR),
            Shape::Water { .. } if y + up * reach.from < 1.0 => {
                let within = Hit { material: 2, ..ray_query::axis_hit(reach.from, [0; 3], [0; 3], 1) };
                (true, within.with::<Exit>(|| (1.0 - y) / up))
            }
            Shape::Water { lid } => (*lid, ray_query::axis_hit((2.0 - y) / up, [0, 2, 0], [0, -1, 0], 1)),
            Shape::Open => (false, FLOOR),
            Shape::Side => (ray.dir[0] > 0.0, ray_query::axis_hit(0.0, [0; 3], [-1, 0, 0], 1)),
            Shape::Lid => (up > 0.0, ray_query::axis_hit(100.0, [0, 100, 0], [0, -1, 0], 1)),
            Shape::Low => (up > 0.0, ray_query::axis_hit(4.0 / up.max(1e-6), [0, 4, 0], [0, -1, 0], 1)),
        };
        (met && reach.holds(hit.t)).then_some(hit)
    }
}

/// Half of a light shining straight up of strength (0.5, 0.25, 1), wherever asked: what looks down
/// takes it.
struct FromBelow;

impl Direct for FromBelow {
    fn direct(&self, _: [f32; 3], n: [f32; 3], _: [u32; 2]) -> [f32; 3] {
        [0.25, 0.125, 0.5].map(|c| c * (-n[1]).max(0.0))
    }
}

/// The inputs: what the lights bring and what a ray meets, the same in every case beside them.
fn inputs(direct: direct_light::Value, query: ray_query::Value) -> Vec<Option<mr_core::Value>> {
    vec![
        given(View::EMPTY),
        given(SKY),
        given(Arc::new(Coloured) as surface_colour::Value),
        given(direct),
        given(Arc::new(Falls) as side_light::Value),
        given(query),
        given(Arc::new(Textures::default()) as pictures::Value),
        given(Arc::new([0.0, 0.5].map(|share| Transmission { share }).to_vec()) as transmission::Value),
        given(light_reach::held(1000.0)),
    ]
}

/// The one direction's light under the low lid: its mean over 4096 pixels is, within four
/// deviations of so many draws, 3/4 of the lid's light and 1/4 of the sky's, the light of all
/// directions reaching so far. Of directions drawn otherwise dense it is another.
fn low(up: [f32; 3], [lid, sky]: [[f32; 3]; 2]) -> Known {
    let mut known = truly("many bounces under a low lid", || Shape::Low, vec![]);
    for run in &mut known.runs {
        run.expect = vec![Some(Expect::asked(move |v: &Value| {
            let sum = (0..4096).map(|i| v.arriving([0.0; 3], up, [i % 64, i / 64])).fold([0.0f64; 3], |s, c| [0, 1, 2].map(|k| s[k] + f64::from(c[k])));
            let wrong = |k: usize| {
                let (a, b) = (f64::from(lid[k]), f64::from(sky[k]));
                let (got, want) = (sum[k] / 4096.0, 0.75 * a + 0.25 * b);
                ((got - want).abs() > 4.0 * 0.433 / 64.0 * (a - b).abs()).then(|| format!("colour {k}: {got} in the mean, expected {want}"))
            };
            (0..3).filter_map(wrong).collect()
        })), None];
    }
    known
}

/// The truth among `shape`, of a surface at the origin facing so, to within 1/128, the same
/// whatever the pixel and in each of three runs.
fn truly(name: &'static str, shape: fn() -> Shape, asked: Vec<([f32; 3], [f32; 3])>) -> Known {
    let run = |asked: Vec<([f32; 3], [f32; 3])>| KnownRun {
        inputs: inputs(Arc::new(FromBelow), Arc::new(ray_query::Kept(shape()))),
        expect: vec![None, Some(Expect::asked(move |v: &Value| {
            let wrong = |&(n, want): &([f32; 3], [f32; 3])| {
                let got = v.arriving([0.0; 3], n, [3, 5]);
                let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 1.0 / 128.0) && got == v.arriving([0.0; 3], n, [8, 1]);
                (!near).then(|| format!("facing {n:?}: truly {got:?}, expected {want:?}"))
            };
            asked.iter().filter_map(wrong).collect()
        }))],
    };
    Known { name, at: vec![], runs: (0..3).map(|_| run(asked.clone())).collect() }
}

/// The lid's light: its colour (0.5, 0.25, 1) times its side's 0.125, plus half the light straight
/// on it, (0.125, 0.03125, 0.5).
const LID: [f32; 3] = [0.1875, 0.0625, 0.625];

/// The truth of a floor under the lid 100 away: the lid's light where it is `met`, else the sky's.
pub fn lid(met: bool) -> Known {
    let above = if met { LID } else { SKY.sky };
    truly("a floor under a lid, truly", || Shape::Lid, vec![([0.0, 1.0, 0.0], above), ([0.0, -1.0, 0.0], SKY.sky)])
}

/// The truth of a bed under water open to the sky, and with a lid above: of the water, of no
/// orientation there, half its colour's light, `half`, and half of what lies behind it.
fn beds() -> [Known; 2] {
    let water = SKY.side([0.0; 3]);
    let through = |behind: [f32; 3]| behind.map(|c| 0.5 * water + 0.5 * c);
    [
        truly("a bed under water open to the sky, truly", || Shape::Water { lid: false }, vec![([0.0, 1.0, 0.0], through(SKY.sky))]),
        truly("a bed under water and a lid, truly", || Shape::Water { lid: true }, vec![([0.0, 1.0, 0.0], through(LID))]),
    ]
}

pub fn answers() -> Vec<Known> {
    let before = 4.0 - 1.0 / 1024.0;
    // The bounce leaves from z 4 - 1/1024 and meets cell (0, 0, 3) there, oriented +z: its side's
    // 0.75, so its colour (0.5, 0.25, 1) times that; of the lights nothing at y 0.5; at y 0.25
    // its colour times (0.25, 0.0625, 0.75), (0.125, 0.015625, 0.75).
    let dark = [0.375, 0.1875, 0.75];
    let lit = [0.5, 0.203125, 1.5];
    // Of no orientation the direction is not turned: the bounce leaves from z 4 itself, what
    // it meets oriented +z again.
    let asked = move |v: &Value, [first, second]: [[f32; 3]; 2]| {
        let back = [0.0, 0.0, -1.0];
        let asked = [
            ([0.5, 0.5, before], back, first), ([0.5, 0.25, before], back, second), ([1.5, 0.5, before], back, SKY.sky),
            ([0.5, 0.5, 4.0], [0.0; 3], first), ([0.5, 0.25, 4.0], [0.0; 3], second),
        ];
        let wrong = |&(p, n, want): &([f32; 3], [f32; 3], [f32; 3])| {
            let got = v.arriving(p, n, [3, 5]);
            (got != want).then(|| format!("at {p:?} facing {n:?}: {got:?}, expected {want:?}"))
        };
        asked.iter().filter_map(wrong).collect()
    };
    let run = |there: bool, wants: [[f32; 3]; 2]| KnownRun {
        inputs: inputs(Arc::new(Told), Arc::new(ray_query::Kept(Floor { there }))),
        expect: vec![Some(Expect::asked(move |v| asked(v, wants)))],
    };
    let (up, none) = ([0.0, 1.0, 0.0], [0.0; 3]);
    // The wall gives its colour (0.5, 0.25, 1) times its side's 0.25, the light along it nothing:
    // (0.125, 0.0625, 0.25), and over half the hemisphere the sky.
    let half = [0.3125, 0.15625, 0.1875];
    let three = |there, wants| [0; 3].map(|_| run(there, wants)).into();
    let [open, lidded] = beds();
    vec![
        open,
        lidded,
        Known { name: "a bounce meeting a face out of the light and in it, one meeting nothing", at: vec![], runs: three(true, [dark, lit]) },
        Known { name: "every bounce meeting nothing", at: vec![], runs: three(false, [SKY.sky; 2]) },
        truly("an open plane, truly", || Shape::Open, vec![(up, SKY.sky), (none, SKY.sky)]),
        truly("a wall over half the hemisphere and half the sphere, truly", || Shape::Side, vec![(up, half), (none, half)]),
        self::lid(true),
        low(up, [LID, SKY.sky]),
    ]
}
