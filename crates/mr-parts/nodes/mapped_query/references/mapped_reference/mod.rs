//! The reference of a mesh's query whose hits hold their place in the texture map: as its node type
//! states it exactly ([`Exact`]).
mod known;

use crate::edges::{
    the_world::meshes::instances,
    ray_query::Finds,
    the_world::meshes::triangles,
};
use crate::nodes::triangles_query::generators::mesh_query::mapped::Exact;
use crate::nodes::mapped_query;
use crate::nodes::mapped_query::{In, Out};
use mr_core::Node;

/// The node: whether it is given what the mesh's corners hold.
pub struct NodeInstance {
    textured: bool,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its query: the mesh's triangles and the instances placing its copies are given only with
    /// textures on meshes.
    #[function(gives = Out::query)]
    #[inline]
    pub fn cast<Q: Finds>(&self, inner: Q, triangles: Option<&triangles::Value>, instances: Option<&instances::Value>) -> Exact<Q> {
        Exact::of(inner, triangles.filter(|_| self.textured), instances)
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: mapped_query::ports(),
        outputs: vec![mapped_query::query()],
        own: mapped_query::own(),
        known: mr_core::known_maker(known::answers),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { textured: mapped_query::holds_corners(k) })),
        )
    }))
}
