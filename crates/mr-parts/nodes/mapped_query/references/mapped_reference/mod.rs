//! The reference of a mesh's query whose hits hold their place in the texture map: as its node type
//! states it exactly ([`Exact`]).
mod known;

use crate::edges::{
    the_world::meshes::instances,
    ray_query::{self, Finds, Members},
    the_world::meshes::triangles,
};
use crate::nodes::triangles_query::generators::mesh_query::mapped::Exact;
use crate::nodes::mapped_query;
use crate::nodes::mapped_query::{In, Out};
use mr_core::{Node, DynInstance, Io};

/// The node: the features it is made with, and whether it is given what the mesh's corners hold.
pub struct NodeInstance {
    features: mr_core::Chosen<holds::Features>,
    textured: bool,
}

/// Its query, for scalar code built together (`inner` compiled in where the build gives it as its
/// provider's own value) and its node's own `call` alike.
#[inline]
pub fn cast<Q: Finds, F: Members>(
    _: &NodeInstance, inner: Q, triangles: Option<&triangles::Value>, instances: Option<&instances::Value>, f: F,
) -> Exact<Q> {
    let triangles = if f.holds::<ray_query::MeshTextured>() { triangles } else { None };
    Exact::of(inner, triangles, instances)
}
crate::featured::featured!(cast<Q: Finds>(instance: &NodeInstance, inner: Q, triangles: Option<&triangles::Value>,
    instances: Option<&instances::Value>) -> Exact<Q>;
    [mesh_textures: ray_query::MeshTextured]; open);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (triangles, instances) = mapped_query::mesh(io, self.textured);
        let query = cast(self, ray_query::input(io, In::inner), triangles, instances, self.features);
        ray_query::put(io, Out::query, query);
    }
}

pub fn node() -> Node {
    crate::featured::by_view(Node {
        inputs: mapped_query::ports(),
        outputs: vec![mapped_query::query()],
        own: mapped_query::own(),
        functions: vec![mapped_query::function(vec!["scalar"])],
        code: vec![("scalar", crate::featured::featured_code!("cast"; [mesh_textures]))],
        known: mr_core::known_maker(known::answers),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { features: mr_core::made_with::<holds::Features>(k), textured: mapped_query::holds_corners(k) })),
        )
    })
}
