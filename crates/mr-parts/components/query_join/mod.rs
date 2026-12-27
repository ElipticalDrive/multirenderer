//! Two ray queries as one: each ray asked of both, the nearer hit kept, of equally near ones the
//! first query's (so a world of voxels and a mesh, or any two, are asked as one world by every
//! place that casts rays).

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach};
use crate::nodes::query_pair::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole, Ray};

pub struct Join<A, B>(A, B);

impl<A: Finds, B: Finds> Finds for Join<A, B> {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let a = self.0.find(ray, reach, none);
        match self.1.find(ray, reach, none) {
            Some(b) if a.is_none_or(|a| b.t < a.t) => Some(b),
            _ => a,
        }
    }
}

const WGSL: &str = "
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    let a = $first.cast(ray, tmin, tmax);
    let b = $second.cast(ray, tmin, tmax);
    if (b.material != 0u && (a.material == 0u || b.t < a.t)) { return $as.query.second(b); }
    return $as.query.first(a);
}
";

/// The join's node.
pub struct Node;

/// Its query, for scalar code built together (each query compiled in where the build gives it
/// as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn cast<A, B>(_: &Node, first: A, second: B) -> Join<A, B> {
    Join(first, second)
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (first, second) = (ray_query::input(io, In::first), ray_query::input(io, In::second));
        ray_query::put(io, Out::query, cast(self, first, second));
    }
}

pub type Is<'s> = crate::nodes::query_pair::QueryPair<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![ray_query::port(In::first), ray_query::port(In::second)],
        outputs: vec![ray_query::port(Out::query).carries(In::first).carries(In::second)],
        functions: vec![FnDecl {
            reads: vec![In::first.read(Access::Calls), In::second.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{cast}"))],
        tested: mr_core::tested_by(crate::parts::QueryPair::NearestOf),
        cases: mr_core::Cases { keeps: vec![mr_core::Keeps { case: "join", mode: "first", ..Default::default() }], ..Default::default() },
        // The queries it asks round on a GPU, itself nothing: over cells by 2 steps, over
        // triangles the distance by 2931 where the ray grazes one, seen on NVIDIA.
        loss: mr_core::Loss::Rounding(&[("gpu", 2931)]),
        ..Component::new(
            "Two ray queries asked as one: the nearer hit, the first's of equally near ones.",
            mr_core::node_maker(|_| Box::new(Node)),
        )
    }
}
