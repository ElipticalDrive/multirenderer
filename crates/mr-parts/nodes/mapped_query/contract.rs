//! A mesh's ray query whose hits hold their place in the world's texture map (the hits' part
//! `mapped`): of a hit on a triangle the texture its corners name ([`triangles::Coordinates`]) and
//! their coordinates weighted by the hit's weights, and, asked for apart, how far they go per unit of
//! the world where the mesh's copy hit is placed, at most (the part `stretch`) or by the ray's way over
//! the triangle (`steps`); any other hit as it is. Placed between a query
//! over triangles and what reads it, so a reader of a texture knows neither the mesh nor what was
//! hit, and any technique meeting triangles goes with it. Without the feature `mesh_textures` the
//! query as it is.
//!
//! Its nodes share their ports ([`ports`], [`query`]), their function ([`function`]) and how a
//! hit names its triangle and its copy ([`Mesh::hit`]).
pub(crate) use crate::nodes::triangles_query::generators::mesh_query::mapped::{Mesh, asked};

use crate::edges::{camera_data, the_world::meshes::instances, ray_query, the_world::meshes::triangles};
use crate::featured::MESH_TEXTURES;
use mr_core::{Access, Domain, FnDecl, InputRole, Io, Knobs, MetaField, OutputRole, OwnFacts, Port};

mr_core::node_type! {
    MappedQuery: "A mesh's ray query whose hits hold their place in the texture map: of a hit on triangle (id - 1) mod n of the mesh of n, the texture its corners name and their coordinates weighted by the hit's weights; any other hit as it is.";
    takes { inner: ray_query::Value, view: camera_data::View }
    roles { triangles: triangles::Value, instances: instances::Value }
    gives { query: ray_query::Value }
    of { query: [inner] }
    fields: &[MetaField::IS_COMPARED],
}

/// What a node of this type states of the roles not every one has: the triangles are those the
/// query is over.
pub(crate) fn own() -> OwnFacts {
    OwnFacts::default().same([In::inner, In::triangles])
}

/// The inputs of a node of this type, in this order: the query, the triangles it is over
/// and the instances placing its copies (both only with textures on meshes, which needs the triangles;
/// a mesh standing once has no instances) and the view, read for
/// its request of the feature alone.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        ray_query::port(In::inner).reads_with(ray_query::WEIGHTS, MESH_TEXTURES),
        triangles::port(In::triangles).reads_with(triangles::COORDINATES, MESH_TEXTURES).only_with(MESH_TEXTURES).optional()
            .goes_on(triangles::CORNERED, "its material's plain colour"),
        instances::port(In::instances).only_with(MESH_TEXTURES).spare(),
        camera_data::port(In::view),
    ]
}

/// The output: the query, its hits holding their place in the texture map too, and how far its
/// coordinates go.
pub(crate) fn query() -> Port {
    ray_query::port(Out::query).carries(In::inner).gives(ray_query::MAPPED).gives(ray_query::STRETCH).gives(ray_query::STEPS)
}

/// The function giving the output, in `apis`.
pub(crate) fn function(apis: Vec<&'static str>) -> FnDecl {
    FnDecl {
        reads: vec![In::inner.read(Access::Calls), In::triangles.read(Access::AtAny), In::instances.read(Access::AtAny)],
        writes: vec![Out::query.write(mr_core::Out::Callable)],
        apis,
        ..FnDecl::new("cast", Domain::Open)
    }
}

/// Whether a node made as `k` says is given what the mesh's corners hold: where it is made with
/// textures on meshes. Asked as the node is made, so code built together is given it.
pub(crate) fn holds_corners(k: &Knobs) -> bool {
    k.holds(In::triangles, triangles::COORDINATES)
}

/// The triangles and the instances on the inputs [`ports`] of a node made with textures on meshes
/// where `textured`.
pub(crate) fn mesh<'a>(io: &'a Io, textured: bool) -> (Option<&'a triangles::Value>, Option<&'a instances::Value>) {
    if textured { (io.read_if(In::triangles), io.read_if(In::instances)) } else { (None, None) }
}
