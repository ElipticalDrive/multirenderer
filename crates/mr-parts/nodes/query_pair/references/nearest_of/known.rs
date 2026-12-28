//! Known answers, derived by hand: two planted queries, each answering one fixed hit (or none)
//! for every ray whose reach holds it; the join answers the smaller t.
use std::sync::Arc;

use crate::edges::ray_query::{self, Hit, Full, RayQuery, Reach};
use mr_core::Ray;
use mr_core::known::{KnownRun, Known, by_member, given};

/// Answers its hit to every ray whose reach holds it.
struct Fixed(Option<Hit<Full>>);

impl RayQuery<Full> for Fixed {
    fn cast(&self, _: &Ray, reach: Reach) -> Option<Hit<Full>> {
        self.0.filter(|h| reach.holds(h.t))
    }
}

/// Farther than every hit.
const FAR: Reach = Reach::to(100.0);

fn at(t: f32, material: u16) -> Option<Hit<Full>> {
    Some(ray_query::axis_hit(t, [material as i32, 0, 0], [0, 1, 0], material))
}

fn case(first: Option<Hit<Full>>, second: Option<Hit<Full>>, reach: Reach, want: Option<Hit<Full>>) -> KnownRun {
    let q = |h| -> ray_query::Value { Arc::new(ray_query::Kept(Fixed(h))) };
    let ray = Ray {
        origin: [0.0; 3],
        dir: [0.0, 0.0, 1.0],
    };
    KnownRun {
        inputs: vec![by_member(vec![("0", given(q(first))), ("1", given(q(second)))])],
        expect: vec![Some(ray_query::known::answers(vec![(ray, reach, want)]))],
    }
}

pub fn answers() -> Vec<Known> {
    vec![
        Known {
            name: "the nearer; the first of equal ones",
            at: vec![],
            runs: vec![
                // 3 before 5, either way round.
                case(at(3.0, 1), at(5.0, 2), FAR, at(3.0, 1)),
                case(at(5.0, 1), at(3.0, 2), FAR, at(3.0, 2)),
                // Equal: the first.
                case(at(4.0, 1), at(4.0, 2), FAR, at(4.0, 1)),
            ],
        },
        Known {
            name: "a miss gives the other; the reach",
            at: vec![],
            runs: vec![
                // One misses: the other; both: none.
                case(None, at(5.0, 2), FAR, at(5.0, 2)),
                case(at(5.0, 1), None, FAR, at(5.0, 1)),
                case(None, None, FAR, None),
                // Up to 4 is only the hit at 3, from 4 on only the one at 5.
                case(at(5.0, 1), at(3.0, 2), Reach::to(4.0), at(3.0, 2)),
                case(at(5.0, 1), at(3.0, 2), Reach { from: 4.0, to: 100.0 }, at(5.0, 1)),
            ],
        },
        joined("hit_of_first", 1),
        joined("hit_of_last", 2),
    ]
}

/// What mode `mode` of the case `queries_at_one_distance` decides: of hits at the same t the one it
/// names (`kept`: material 1 the first's, 2 the last's) is kept; where t differs, or one query
/// misses (or lies past the reach), the mode decides nothing.
fn joined(mode: &'static str, kept: u16) -> Known {
    Known {
        name: "of equal t the one the mode names",
        at: vec![("queries_at_one_distance", mode)],
        runs: vec![
            // 4 = 4, also at t = 0 and at the end itself: the mode's.
            case(at(4.0, 1), at(4.0, 2), FAR, at(4.0, kept)),
            case(at(0.0, 1), at(0.0, 2), FAR, at(0.0, kept)),
            case(at(4.0, 1), at(4.0, 2), Reach::to(4.0), at(4.0, kept)),
            // Apart by one: the nearer, either way round.
            case(at(3.0, 1), at(4.0, 2), FAR, at(3.0, 1)),
            case(at(4.0, 1), at(3.0, 2), FAR, at(3.0, 2)),
            // Only one hit, or neither (both past the end): the mode has nothing to decide.
            case(at(4.0, 1), None, FAR, at(4.0, 1)),
            case(None, at(4.0, 2), FAR, at(4.0, 2)),
            case(at(4.0, 1), at(4.0, 2), Reach::to(3.5), None),
        ],
    }
}
