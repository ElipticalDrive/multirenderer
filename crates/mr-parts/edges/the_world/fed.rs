//! What feeds the world and the types beside it where a check reads them.
use mr_core::{Port, PortRole};

use super::{materials::levels, meshes::{self, instances, triangles}, world_state};

/// The world's generators, each giving one member part; per part, its cases
/// picked by hand first: the volume (picked scripts, random cells growing and shrinking, a
/// world held in part, its parts arriving and leaving), the colours, the pictures, the light let
/// through, the sky (picked, random, a day's), the lights (a day's sun with a direction and a
/// point light, before the sun alone and a random direction light) and the media (of every
/// shape, before one filling all of space), then the mesh and the placements of its copies, as
/// changes (picked scripts, then random).
const WORLD: &[&str] = &[
    "picked_changes",
    "random_changes",
    "passing_cells",
    "picked_materials",
    "random_materials",
    "picked_pictures",
    "random_pictures",
    "picked_transmission",
    "random_transmission",
    "picked_sky",
    "random_lights",
    "day_lights",
    "light_mix",
    "day_light",
    "random_direction_light",
    "varied_media",
    "one_medium",
    "picked_meshes",
    "random_meshes",
];

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    let unnamed = PortRole::UNNAMED;
    vec![
        (super::port(unnamed), WORLD),
        (meshes::port(unnamed), &["picked_meshes", "random_meshes"]),
        (triangles::port(unnamed), &["picked_triangles", "random_triangles"]),
        (instances::port(unnamed), &["picked_instances", "random_instances"]),
        (levels::output(unnamed), &["texture_levels"]),
        (world_state::port(unnamed), &["picked_states", "random_state"]),
    ]
}
