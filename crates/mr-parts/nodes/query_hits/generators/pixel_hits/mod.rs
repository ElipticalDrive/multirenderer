//! The reference of primary rays: each pixel's camera ray asked of the query, up to the
//! view's `view_reach` along it; a miss where nothing is met. Its hits give the place on the face
//! themselves, as primary rays' do. A ray meeting an edge of cells exactly (the corner case
//! [`EDGE`]) falls on the side it is cast, or is answered on any.
mod known;

use crate::edges::{
    camera_data,
    camera::{self, Camera, EDGE},
    field,
    ray_query::{self, Finds, Hit, Members, Reach, beside},
};
use crate::nodes::query_hits::{In, Out};
use mr_core::{InputRole, Node};

pub struct NodeInstance {
    tmax: f32,
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

impl mr_core::HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The query's answer along each pixel's ray.
    #[function(gives = Out::hits)]
    #[inline]
    pub fn hits<O: Members>(&self, held: O, extent: [u32; 2], camera: impl Camera, query: impl Finds) -> impl Fn([u32; 2]) -> Hit<O> {
        move |px| {
            let ray = camera.ray(px, extent);
            let free = if self.any_side { camera.exact(px, extent) } else { None };
            beside::on_each_side(&query, self.tmax, free, self.rank, |q| ray_query::cast_placed(q, &ray, Reach::to(self.tmax), held))
        }
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), ray_query::port(In::query), camera_data::port(In::view)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query)).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { tmax: camera_data::far(k), any_side: k.get("ray_through_cell_edge") > 0.0, rank: k.get("rank") as usize, held: ray_query::held_out(k, Out::hits) })),
        )
    })
}

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
