//! The world's meshes, a part of the world ([`super`]) whose own parts are members: `triangles` (one
//! mesh, [`triangles`]) and `instances` (the placements of its copies, [`instances`]). A world
//! holding none states neither, each its type's empty value: no triangle, placed nowhere.
pub mod copies;
pub mod instances;
pub mod triangles;

use instances::Instance;
use mr_core::Element;

/// The meshes as a whole; never a value of its own (its members are).
pub struct Meshes;

super::of_members! {
    Meshes: "world meshes", "A mesh and the placements of its copies.";
    "triangles": "the mesh, a list of triangles" = || triangles::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, W::TRIANGLES?);
    "instances": "the placements of the mesh's copies" = || instances::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, W::TRIANGLES.map(|_| W::INSTANCES)?);
    gives triangles::Value, instances::Value
}

/// One copy of the mesh, where it is, each value.
pub fn in_place(_: &[f64]) -> crate::Feed {
    let mut words = vec![];
    Instance::IDENTITY.write(&mut words);
    Box::new(move || words.clone())
}
