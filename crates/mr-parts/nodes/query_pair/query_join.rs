//! Several ray queries as one: each ray asked of all, the nearest hit kept (so a world of voxels
//! and a mesh, or any others, are asked as one world by every place that casts rays).

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach};
use crate::nodes::query_pair::{In, Out};
use mr_core::{Node, Ray};

/// The queries joined.
pub struct Join<Q>(Vec<Q>);

impl<Q: Finds> Finds for Join<Q> {
    #[inline]
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let mut near: Option<Hit<O>> = None;
        for h in self.0.iter().filter_map(|q| q.find(ray, reach, none)) {
            if near.is_none_or(|n| h.t < n.t) {
                near = Some(h);
            }
        }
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

/// The join's node.
pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Its query.
    #[function(gives = Out::query)]
    #[inline]
    pub fn cast<Q: Finds>(&self, query: impl IntoIterator<Item = Q>) -> Join<Q> {
        Join(query.into_iter().collect())
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![ray_query::port(In::query).list()],
        outputs: vec![ray_query::port(Out::query).carries(In::query)],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: vec![mr_core::Keeps { case: "queries_at_one_distance", mode: "hit_of_first", ..Default::default() }], ..Default::default() },
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
