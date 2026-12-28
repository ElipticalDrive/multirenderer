//! What the known answers of queries and of their hits share: a query asked rays ([`answers`]), a walk
//! of cells in every mode of its cases ([`walks`]), and rays cast through an edge of cells ([`edge`]).
use super::*;
use crate::reach::Reach;
use mr_core::Ray;
use mr_core::known::{Expect, Known, KnownRun};

/// Rays asked within their reach (a number: up to it) and the hit expected of
/// each (`None`: none), its orientation too (known answers are run on whole values).
pub fn answers<R: Into<Reach> + Copy + Send + Sync + 'static>(asked: Vec<(Ray, R, Option<Hit<Full>>)>) -> Expect {
    Expect::asked(move |q: &Value| {
        asked
            .iter()
            .filter_map(|(ray, reach, want)| {
                let reach: Reach = (*reach).into();
                let got: Option<Hit<Full>> = q.cast(ray, reach);
                (got != *want).then(|| format!("{ray:?} within {reach:?}: {got:?}, expected {want:?}"))
            })
            .collect()
    })
}

/// The walk references' modes of their cases, worked by hand.
pub mod walks {
    use super::*;

    /// The cells of a world (at most one run of cells over any (x, z)) and the rays asked of it.
    type World = (Vec<Cell>, Vec<Asked>);

    /// A ray, the reach it is asked within and the hit expected.
    type Asked = (Ray, Reach, Option<Hit<Full>>);

    const X: usize = 0;
    const Y: usize = 1;
    const Z: usize = 2;

    /// What mode `mode` of case `case` decides where the rays meet cells as `ray_touches_cell`
    /// says, every other knob at its default.
    fn decided(case: &str, mode: &str, contact: &str) -> Vec<World> {
        let ray = |origin, dir| Ray { origin, dir };
        let hit = |t, cell, normal| Some(axis_hit(t, cell, normal, 1));
        let step = match contact {
            "touched_is_hit" => false,
            "entered_is_hit" => true,
            _ => panic!("no answers for contact {contact}"),
        };
        let one = |cell: [i32; 3], asked| (vec![(cell, 1)], asked);
        let far = Reach::to(100.0);
        match (case, mode) {
            ("ray_touches_cell", "touched_is_hit" | "entered_is_hit") => {
                // From (1, 0.5, 0.5), on the face x = 1 of the cell at 0: closed, the cell holds the
                // point, hit at 0 whichever way. Half-open, the point is in (1, 0, 0): +x leaves the
                // cell behind, -x enters it at once by the face x = 1. From x = -2 its face x = 0 is
                // met at t = 2, nothing touched.
                let on = [1.0, 0.5, 0.5];
                let inside = hit(0.0, [0; 3], [0; 3]);
                let (ahead, back) = if step { (None, hit(0.0, [0; 3], [1, 0, 0])) } else { (inside, inside) };
                let start = one(
                    [0; 3],
                    vec![
                        (ray(on, [1.0, 0.0, 0.0]), far, ahead),
                        (ray(on, [-1.0, 0.0, 0.0]), far, back),
                        (ray([-2.0, 0.5, 0.5], [1.0, 0.0, 0.0]), far, hit(2.0, [0; 3], [-1, 0, 0])),
                    ],
                );
                // The cell at 0 along x from -2 and back from 3, its faces at t = 2 and 3 both
                // ways, asked from before it, from its near face, from within, from its far face
                // and from past it. On a face each answers as from the origin there: closed, the
                // ray is within; half-open, going up it is past the face, going down not yet.
                let (up, down) = (ray([-2.0, 0.5, 0.5], [1.0, 0.0, 0.0]), ray([3.0, 0.5, 0.5], [-1.0, 0.0, 0.0]));
                let within = |t| hit(t, [0; 3], [0; 3]);
                let asked = |ray: Ray, from, want| (ray, Reach { from, ..far }, want);
                let begun = one(
                    [0; 3],
                    vec![
                        asked(up, 1.5, hit(2.0, [0; 3], [-1, 0, 0])),
                        asked(up, 2.0, within(2.0)),
                        asked(up, 2.5, within(2.5)),
                        asked(up, 3.0, if step { None } else { within(3.0) }),
                        asked(up, 3.5, None),
                        asked(down, 1.5, hit(2.0, [0; 3], [1, 0, 0])),
                        asked(down, 2.0, if step { hit(2.0, [0; 3], [1, 0, 0]) } else { within(2.0) }),
                        asked(down, 2.5, within(2.5)),
                        asked(down, 3.0, within(3.0)),
                        asked(down, 3.5, None),
                    ],
                );
                // Asked from t = 2 + 6/4096, where x is 1 - 1/4096 and y 1 - 2^-26, which no f32
                // holds: the point there rounds to y = 1, in the cell above. The ray itself crosses
                // x = 1 at t = 2 + 7/4096 and y = 1 only at 2 + 8/4096, so it never touches that
                // cell.
                let aslant = ray([-1.0 - 7.0 / 4096.0, 1.0 - 1025.0 / 16777216.0, -1.0 - 2.0 / 4096.0], [1.0, 1.0 / 32768.0, 1.0]);
                let past_an_edge = asked(aslant, 2.0 + 6.0 / 4096.0, hit(2.0 + 7.0 / 4096.0, [1, 0, 1], [-1, 0, 0]));
                // From the middle of (0, 0, 0) along (1, 1, 0), through the edge x = y = 1 at t = 0.5,
                // x before y. Closed, the cells across x, across y and across both are each touched
                // there (the last by the axis crossed first, x). Stepping goes across x, then across
                // y: the cell across y alone is never in, the one across both entered by y.
                let edge = |want| vec![(ray([0.5; 3], [1.0, 1.0, 0.0]), far, want)];
                vec![
                    start,
                    begun,
                    (vec![([1, 0, 1], 1), ([0, 1, 1], 1)], vec![past_an_edge]),
                    one([1, 0, 0], edge(hit(0.5, [1, 0, 0], [-1, 0, 0]))),
                    one([0, 1, 0], edge(if step { None } else { hit(0.5, [0, 1, 0], [0, -1, 0]) })),
                    one([1, 1, 0], edge(hit(0.5, [1, 1, 0], if step { [0, -1, 0] } else { [-1, 0, 0] }))),
                    // Too far up to 0.25, met up to 0.5 itself.
                    one([1, 0, 0], vec![(ray([0.5; 3], [1.0, 1.0, 0.0]), Reach::to(0.25), None), (ray([0.5; 3], [1.0, 1.0, 0.0]), Reach::to(0.5), hit(0.5, [1, 0, 0], [-1, 0, 0]))]),
                ]
            }
            ("faces_met_at_once", _) => {
                // The ways asked, up or down along each axis, and the order the axes are crossed in,
                // as the mode's name says it; by the ray's way, going up along all, down along all, down
                // along y alone.
                let up = |order: [usize; 3]| vec![([1i32; 3], order)];
                let ways = match mode {
                    "crossed_xyz" => up([X, Y, Z]),
                    "crossed_xzy" => up([X, Z, Y]),
                    "crossed_yxz" => up([Y, X, Z]),
                    "crossed_yzx" => up([Y, Z, X]),
                    "crossed_zxy" => up([Z, X, Y]),
                    "crossed_zyx" => up([Z, Y, X]),
                    "crossed_by_ray_way" => vec![([1; 3], [Z, Y, X]), ([-1; 3], [X, Y, Z]), ([1, -1, 1], [Y, Z, X])],
                    _ => panic!("no answers for {case} {mode}"),
                };
                // From the middle of (0, 0, 0) along (1, 1, 1), through the corner (1, 1, 1) at
                // t = 0.5: three faces at once. Stepping is in the cell across the first axis, then
                // the one across the first two, then the one across all three, each entered by the
                // axis just crossed, and in no other cell of the corner. Closed, all seven are
                // touched, each entered by the first of the axes it lies across. Going down along an
                // axis is the same from the cell's other side.
                let across = |axes: &[usize]| [X, Y, Z].map(|a| axes.contains(&a) as i32);
                let mut worlds = vec![];
                for axes in [&[X][..], &[Y], &[Z], &[X, Y], &[X, Z], &[Y, Z], &[X, Y, Z]] {
                    let cell = across(axes);
                    let asked = ways.iter().map(|&(way, order)| {
                        let by = |a: usize| [X, Y, Z].map(|b| if a == b { -way[a] as i8 } else { 0 });
                        let first = *order.iter().find(|a| axes.contains(a)).expect("one");
                        let visited = cell == across(&order[..axes.len()]);
                        let want = match step {
                            true => visited.then(|| axis_hit(0.5, cell, by(order[axes.len() - 1]), 1)),
                            false => hit(0.5, cell, by(first)),
                        };
                        let from = [X, Y, Z].map(|a| (cell[a] - if axes.contains(&a) { way[a] } else { 0 }) as f32 + 0.5);
                        (ray(from, way.map(|w| w as f32)), far, want)
                    });
                    worlds.push(one(cell, asked.collect()));
                }
                // One face alone: nothing is met at once.
                worlds.push(one([2, 0, 0], vec![(ray([0.5; 3], [1.0, 0.0, 0.0]), far, hit(1.5, [2, 0, 0], [-1, 0, 0]))]));
                worlds
            }
            ("hits_at_one_distance", "first_listed" | "first_by_position") => {
                // Down the plane x = 1 from (1, 3, 1), on the plane z = 1 too, onto tops at y = 1
                // (t = 2). Half-open the line is in the cell (1, 0, 1) alone. Closed it is in (0, 0, 1)
                // and (1, 0, 1), (1, 0, 0) as well: of equal t the lowest (x, y, z). A walk stepping is
                // half-open in either mode.
                let down = ray([1.0, 3.0, 1.0], [0.0, -1.0, 0.0]);
                let up = |cell, material| Some(axis_hit(2.0, cell, [0, 1, 0], material));
                let first = mode == "first_by_position" && !step;
                vec![
                    (vec![([0, 0, 1], 1), ([1, 0, 1], 2)], vec![(down, far, if first { up([0, 0, 1], 1) } else { up([1, 0, 1], 2) })]),
                    (vec![([1, 0, 0], 2), ([0, 0, 1], 1)], vec![(down, far, if first { up([0, 0, 1], 1) } else { None })]),
                    // Off the planes one cell is met alone.
                    (vec![([0, 0, 1], 1), ([1, 0, 1], 2)], vec![(ray([0.5, 3.0, 1.5], [0.0, -1.0, 0.0]), far, up([0, 0, 1], 1))]),
                ]
            }
            _ => panic!("no answers for {case} {mode}"),
        }
    }

    /// The known answers of a walk reference in every mode of every case it decides
    /// ([`Rules::cases`]), where rays meet cells in either way: one for each world above, given by
    /// `given`.
    pub fn answers(given: fn(&[Cell]) -> Option<mr_core::Value>) -> Vec<Known> {
        const WORLDS: [&str; 8] = ["world 1", "world 2", "world 3", "world 4", "world 5", "world 6", "world 7", "world 8"];
        let mut all = vec![];
        for way in CONTACT.answers {
            for (case, modes) in [("ray_touches_cell", std::slice::from_ref(way)), ("faces_met_at_once", CROSSING.answers), ("hits_at_one_distance", TIE.answers)] {
                for m in modes {
                    let mut at = vec![("ray_touches_cell", way.name)];
                    if case != "ray_touches_cell" {
                        at.push((case, m.name));
                    }
                    all.extend(decided(case, m.name, way.name).into_iter().enumerate().map(|(k, (cells, asked))| {
                        let runs = vec![KnownRun { inputs: vec![given(&cells)], expect: vec![Some(super::answers(asked))] }];
                        Known { name: WORLDS[k], at: at.clone(), runs }
                    }));
                }
            }
        }
        all
    }
}

/// Known answers of the case [`sides::EDGE`] of a caster of rays into a query, by hand.
pub mod edge {
    use super::super::{self as ray_query, Full, RayQuery, axis_hit, nearest_cell, placed_along};
    use super::*;

    /// Some cells, each met as a walk of the references by default meets it.
    struct Cells(Vec<ray_query::Cell>);

    impl RayQuery<Full> for Cells {
        fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Full>> {
            use mr_core::Set;
            nearest_cell(&self.0, ray, reach, Full::NONE)
        }
    }

    /// A ray along +z from z = -1, y = 0.5, cast into a query, and the hit, by the setting of the
    /// knobs `ray_through_cell_edge` and `rank` it is given at.
    pub struct Asked {
        pub name: &'static str,
        pub at: Vec<(&'static str, &'static str)>,
        pub ray: Ray,
        pub query: ray_query::Value,
        pub hit: Hit<Full>,
    }

    /// The rays at x = 1, an edge of cells, and beside it.
    pub fn edges() -> Vec<Asked> {
        // As cast the ray at x = 1 runs in the cells x 1..2, each cell holding its lower sides.
        // Those met first there and at x 0..1, by hand: the plane z = c is met at t = c + 1.
        let of = |name, x: f32, cells: &[[i32; 3]], kept: [Option<usize>; 3]| {
            let asked = move |((mode, rank), kept): ((&'static str, &'static str), Option<usize>)| {
                let ray = Ray { origin: [x, 0.5, -1.0], dir: [0.0, 0.0, 1.0] };
                let query = std::sync::Arc::new(ray_query::Kept(Cells(cells.iter().copied().zip(1..).collect())));
                let hit = kept.map_or(Hit::MISS, |k| axis_hit((cells[k][2] + 1) as f32, cells[k], [0, 0, -1], k as u16 + 1));
                Asked { name, at: vec![("ray_through_cell_edge", mode), ("rank", rank)], ray, query, hit: placed_along(vec![hit], &[ray])[0] }
            };
            [("side_as_rounded", "0"), ("either_side", "0"), ("either_side", "1")].into_iter().zip(kept).map(asked).collect::<Vec<_>>()
        };
        let step = [[0, 0, 2], [1, 0, 5]];
        [
            of("an edge before a farther cell", 1.0, &step, [Some(1), Some(1), Some(0)]),
            of("an edge before nothing", 1.0, &step[..1], [None, None, Some(0)]),
            // No side sees the wall behind.
            of("an edge two faces of a plane share", 1.0, &[[0, 0, 2], [1, 0, 2], [0, 0, 5], [1, 0, 5]], [Some(1), Some(1), Some(0)]),
            // The least step of f32 beside it, within the near cell.
            of("a rounding step beside an edge", 1.0f32.next_down(), &step, [Some(0); 3]),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
