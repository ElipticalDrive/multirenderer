//! The reference of faces seen through a camera: each pixel's camera ray met with every face
//! of the set from its front, up to the reach asked (`edges::view_reach`) along it; the nearest
//! kept; a miss where none is met. It covers its type's corner cases ([`face_hits::TIE`], [`EDGE`])
//! by knobs of their names; left free, those met at equal t by `rank` in the order of the set, and
//! at an edge first the side the ray falls on as it is cast.
mod known;

use crate::edges::{
    camera_data,
    camera::{self, Camera, Cast, EDGE},
    faces::{self, Face},
    field,
    ray_query::{self, Equal, Hit, Members, laid},
    view_reach::{self, ViewReach},
};
use crate::nodes::face_hits;
use crate::{sides::Turned, through::Through};
use mr_core::{Covers, InputRole, Node};

mr_core::roles! { in { camera: camera::Value, faces: faces::Value, view, view_reach: view_reach::Value } out { hits: laid::Value } }

pub struct NodeInstance {
    /// How a tie is decided.
    tie: Equal,
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// Whether a ray that is `through` without rounding passes `f` a cell or more beside it: it meets
/// it neither rounded nor on an edge, which is known of most faces at once.
#[inline]
fn passes(f: &Face, through: &Through) -> bool {
    let a = f.axis();
    let plane = f.cell[a] + i32::from(f.normal[a] > 0);
    [(a + 1) % 3, (a + 2) % 3].into_iter().any(|b| (through.about((a, plane), b) - f64::from(f.cell[b]) - 0.5).abs() > 1.5)
}

impl mr_core::HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The nearest face along each pixel's ray.
    #[function(gives = Out::hits)]
    #[inline]
    pub fn hits<O: Members>(&self, held: O, extent: [u32; 2], camera: impl Camera, view_reach: impl ViewReach, faces: &faces::Value) -> impl Fn([u32; 2]) -> Hit<O> {
        let far = view_reach.far();
        move |px| self.nearest(held, &camera.ray(px, extent), camera.exact(px, extent), faces, far)
    }

    /// The nearest of `faces` along `ray`, up to `far`, which is `exact` without rounding, its hit
    /// holding `held`.
    fn nearest<O: Members>(&self, held: O, ray: &Cast, exact: Option<Through>, faces: &[Face], far: f32) -> Hit<O> {
        let answers = |near: Vec<(f32, Face)>| {
            let near = self.tie.nearest(near.into_iter(), faces::tie_key).into_iter();
            ray_query::or_miss(near.map(|(t, f)| Hit::of(held, t, f.cell, f.material).orientation(|| f.normal.map(f32::from)).placed(ray)).collect())
        };
        let cast = |f: &Face| Some((faces::meet(f, ray.origin, ray.dir).filter(|&t| t <= far)?, *f));
        let through = exact.filter(|_| self.any_side);
        let all = match &through {
            None => ray_query::allowed(answers(faces.iter().filter_map(cast).collect()), std::iter::empty()),
            Some(through) => {
                let about: Vec<Face> = faces.iter().filter(|f| !passes(f, through)).copied().collect();
                let own = answers(about.iter().filter_map(cast).collect());
                let edge = through.meets_an_edge(far);
                ray_query::allowed(own, Turned::each(through).filter(|_| edge).map(|side| {
                    let met = about.iter().filter_map(|f| {
                        let e = side.crosses(f.cell, [1; 3], f.axis())?;
                        (e.normal == f.normal).then_some((*f, e.plane))
                    });
                    answers(side.nearest(met, ray, far))
                }))
            }
        };
        ray_query::ranked(&all, self.rank).flatten().unwrap_or(Hit::miss(held))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), faces::port(In::faces), camera_data::port(In::view), view_reach::port(In::view_reach)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).gives(ray_query::ORIENTATION)).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![
            face_hits::TIE.knob(0.0),
            EDGE.knob(0.0),
            ray_query::rank_knob(0.0),
        ],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases {
            covers: vec![Covers::of(face_hits::TIE), Covers::of(EDGE)],
            rank: Some(ray_query::RANK),
            ..Default::default()
        },
        ..Node::new(mr_core::instance_maker(|k| {
            let (tie, any_side) = (Equal::of(&face_hits::TIE, k.get("hits_at_one_distance")), k.get("ray_through_cell_edge") > 0.0);
            Box::new(NodeInstance { tie, any_side, rank: k.get("rank") as usize, held: ray_query::held_out(k, Out::hits) })
        }))
    })
}
