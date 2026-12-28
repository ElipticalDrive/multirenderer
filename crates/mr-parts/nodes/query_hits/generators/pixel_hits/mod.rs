//! The reference of primary rays: each pixel's camera ray asked of the query, up to the
//! view's `view_reach` along it; a miss where nothing is met. Its hits give the place on the face
//! themselves, as primary rays' do. A ray meeting an edge of cells exactly (the corner case
//! [`EDGE`]) falls on the side it is cast, or is answered on any.
mod known;

use crate::edges::{
    camera_data,
    camera::{self, Camera, EDGE},
    field,
    ray_query::{self, Finds, Hit, Members, Reach, beside, laid},
};
use crate::nodes::query_hits::{In, Out};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

pub struct NodeInstance {
    tmax: f32,
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// The query's answer along pixel `px`'s ray, for scalar code built together (camera and query
/// compiled in where the build gives them as their providers' own values) and its node's own
/// `call` alike.
#[inline]
pub fn hits<I: Members, O: Members, C: Camera + ?Sized, Q: Finds + ?Sized>(
    instance: &NodeInstance,
    px: [u32; 2],
    extent: [u32; 2],
    cam: &C,
    query: &Q,
    (asks, gives): (I, O),
) -> Hit<O> {
    let ray = cam.ray(px, extent);
    let free = if instance.any_side { cam.exact(px, extent) } else { None };
    beside::on_each_side(query, instance.tmax, free, instance.rank, |q| ray_query::cast_placed(q, &ray, Reach::to(instance.tmax), (asks, gives)))
}
ray_query::holdings!(hits<C: Camera, Q: Finds>(
    instance: &NodeInstance, px: [u32; 2], extent: [u32; 2], cam: &C, query: &Q) -> Hit<O>; sets);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let cam = io.read::<camera::Value>(In::camera).clone();
        let query = ray_query::input(io, In::query);
        laid::run(io, Out::hits, self.held, |px, screen, held| {
            hits(self, px, screen, &*cam, &query, (held, held))
        });
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    Node {
        inputs: vec![camera::port(In::camera), ray_query::port(In::query), camera_data::port(In::view)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query))],
        knobs: vec![EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        functions: vec![FnDecl {
            reads: vec![In::camera.read(Access::Calls), In::query.read(Access::Calls)],
            writes: vec![Out::hits.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("hits", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![("scalar", ray_query::holdings_code!("hits", "hits", "query"))],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { tmax: camera_data::far(k), any_side: k.get("ray_through_cell_edge") > 0.0, rank: k.get("rank") as usize, held: ray_query::held_out(k, Out::hits) })),
        )
    }
}

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
