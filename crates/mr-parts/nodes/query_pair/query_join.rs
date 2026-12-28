//! Several ray queries as one: each ray asked of all, the nearest hit kept (so a world of voxels
//! and a mesh, or any others, are asked as one world by every place that casts rays).

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach, listed::Queries};
use crate::nodes::query_pair::{In, Out};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, PortRole, Ray};

pub struct Join<L>(L);

impl<L: Queries> Finds for Join<L> {
    #[inline]
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let mut near: Option<Hit<O>> = None;
        self.0.each(ray, reach, none, &mut |h| {
            if near.is_none_or(|n| h.t < n.t) {
                near = Some(h);
            }
        });
        near
    }
}

const WGSL: &str = "
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    var near: $type.query;
$each query
    let h# = $query.#.cast(ray, tmin, tmax);
    if (h#.material != 0u && (near.material == 0u || h#.t < near.t)) { near = $as.query.query.#(h#); }
$end
    return near;
}
";

/// The join's node: the queries it reads.
pub struct NodeInstance(Vec<PortRole>);

/// Its query, for scalar code built together (each query compiled in where the build gives it
/// as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn cast<L>(_: &NodeInstance, queries: L) -> Join<L> {
    Join(queries)
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let queries: Vec<_> = self.0.iter().map(|q| ray_query::input(io, *q)).collect();
        ray_query::put(io, Out::query, cast(self, queries));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![ray_query::port(In::query).list()],
        outputs: vec![ray_query::port(Out::query).carries(In::query)],
        functions: vec![FnDecl {
            reads: vec![In::query.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{cast}"))],
        cases: mr_core::Cases { keeps: vec![mr_core::Keeps { case: "queries_at_one_distance", mode: "hit_of_first", ..Default::default() }], ..Default::default() },
        // The queries it asks round on a GPU, itself nothing: over cells by 2 steps, over
        // triangles the distance by 2931 where the ray grazes one, seen on NVIDIA.
        loss: mr_core::Loss::Rounding(&[("gpu", 2931)]),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(k.members_read(In::query)))))
    }
}
