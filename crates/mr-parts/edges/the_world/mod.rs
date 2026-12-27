//! The world, as the program around a structure feeds it: one value in three parts, each a member
//! held as a value of its own ([`mr_core::Parts::members`]) and given only where a node reads
//! it: `geometry` (this frame's changes to the cells, [`geometry`]), `materials` (the colours
//! of the materials, their pictures where textures are read, and the light they let through where
//! transparency is: [`materials`]) and `lighting` (the sky and its light, and its lights:
//! [`lighting`]). A node reads a part as `PART`, a part of
//! a part as `PART.SUB` ([`Port::reads`]).
#[cfg(test)]
mod back_tests;
pub mod geometry;
pub mod lighting;
pub mod materials;
pub mod parted;
#[cfg(test)]
mod parted_tests;
pub mod strategy;
pub mod world_state;

use mr_core::{Category, Parts, Port, Role, TypePart};

/// The world as a whole; never a value of its own (its members are).
pub struct World;

impl mr_core::structure::Holds<geometry::Value> for World {}
impl mr_core::structure::Holds<materials::Value> for World {}
impl mr_core::structure::Holds<materials::pictures::Value> for World {}
impl mr_core::structure::Holds<materials::transmission::Value> for World {}
impl mr_core::structure::Holds<lighting::sky::Lights> for World {}
impl mr_core::structure::Holds<lighting::lights::Value> for World {}
impl mr_core::structure::Holds<lighting::media::Value> for World {}

const PARTS: &[TypePart] = &[
    TypePart { name: "geometry", doc: "this frame's changes to the cells, what is held first", needs: &[] },
    TypePart { name: "materials", doc: "the materials' colours, their pictures and the light they let through", needs: &[] },
    TypePart { name: "lighting", doc: "the sky and its light, and the lights", needs: &[] },
];

/// The modes of a world's types: asynchronous where a program says nothing. A world is
/// asynchronous only; the synchronous mode stands beside it for as long as a node reads what a
/// storage holds together with that storage's state of the same run (`held_walk`), and goes with
/// that node.
pub const MODES: mr_core::asking::Modes = mr_core::asking::Modes::ASYNCHRONOUS.or_other();

fn variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => geometry::port(mr_core::PortRole::UNNAMED),
        2 => materials::members(),
        4 => lighting::members(),
        _ => Port::of::<World>("").modes(MODES).category(Category::new(
            "world",
            "The world: its geometry, its materials and its lighting, each part given where it is read.",
        )),
    }
}

/// A port carrying the world, holding the parts its node reads ([`Port::reads`]) or gives
/// ([`Port::gives`]); a structure has one input node of it, whose knobs are the day it is shown at
/// ([`lighting::lights::day::INPUT_KNOBS`]).
pub fn port(role: impl Role) -> Port {
    Port { name: role.name(), ..variant(0) }.parts(Parts { parts: PARTS, variant: mr_core::variant(variant), stated: &[], members: true, input_knobs: lighting::lights::day::INPUT_KNOBS }).one_input().generators(GENERATORS)
}

/// The world's generators ([`generators`]), each giving one member part; per part, its cases
/// picked by hand first: the geometry (picked scripts, random cells growing and shrinking, a
/// world held in part, its parts arriving and leaving), the colours, the pictures, the light let
/// through, the sky (picked, random, a day's), the lights (a day's sun with a direction and a
/// point light, before the sun alone and a random direction light) and the media (of every
/// shape, before one filling all of space).
const GENERATORS: &[&str] = &[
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
];

/// What a world states of its own: its geometry, its colours ([`materials::Coloured`]), its
/// lights ([`lighting::sky::Lighting`]) and, where they are not made from its colours, its
/// pictures. The rest of its value every world shares ([`world`]).
pub trait Own: materials::Coloured + lighting::sky::Lighting + Sized + 'static {
    /// Its geometry value by value: [`geometry::feed`] of its shape, mostly.
    const GEOMETRY: crate::NewFeed;
    /// Its sun's angular size by default, radians ([`lighting::lights::day::size_knob`]).
    const SUN_SIZE: f64;
    /// Its pictures: by default none of its own, each material's made from its colour
    /// ([`materials::patterned`]), given where a view asks for them and used by no feature.
    const PICTURES: Option<crate::NewFeed> = None;
    /// The share of light materials 1, 2, ... let through ([`materials::transmission`]): by
    /// default none, every material opaque.
    const TRANSMISSION: &'static [f32] = &[];
    /// Its media ([`lighting::media`]): by default none.
    const MEDIA: &'static [lighting::media::Medium] = &[];
    /// Its settings for a test running it whole at a small size ([`crate::World::small`]): by
    /// default none, its defaults small already.
    const SMALL: &'static [(&'static str, f64)] = &[];

    /// The lights it states beside the day's sun and its ambient light at its value number `value`
    /// (0 the first value it is fed): by default none.
    fn beside(_value: u32) -> Vec<lighting::lights::Light> {
        vec![]
    }

    /// The textures its lights name, in the world's map after those made from its colours (one a
    /// colour), so numbered from `COLOURS.len()` on: by default none.
    fn cast() -> Vec<materials::pictures::Picture> {
        vec![]
    }
}

/// The value of a world stating `W` of its own, as its members' values ([`crate::World::feed`]).
pub fn feed<W: Own>(path: &str) -> Option<crate::NewFeed> {
    let geometry = |p: &str| crate::feed::leaf(p, W::GEOMETRY);
    crate::feed::member(path, PARTS, &[geometry, materials::member::<W>, lighting::member::<W>])
}

/// The world stating `W` of its own, the settings `settings` and the doc `doc`: its settings
/// followed by its sun's size ([`lighting::lights::day::size_knob`]), its value of this type.
pub fn world<W: Own>(doc: &'static str, settings: &'static [mr_core::KnobDecl]) -> crate::World {
    let repeats: &[&str] = if W::PICTURES.is_none() { &["materials.pictures"] } else { &[] };
    crate::World { doc, settings: lighting::lights::day::with_day(settings, W::SUN_SIZE), port, feed: feed::<W>, repeats, small: W::SMALL }
}

/// Beside the world, its textures' levels, which a node makes of its pictures, and what the sides of
/// its edge say to each other ([`world_state`]). What its members'
/// values use: the sky lighting, lights of a size their extent, lights naming a
/// texture light textures, pictures textures (fractional coordinates where a face's corners do not
/// cover its picture once, and transparency where one refines the light let through), a material
/// letting light through transparency, media media. What lies between two values is said of its
/// changes to the cells, and how they are given in parts ([`parted`]). Textures are shown as a sheet of the materials' faces
/// ([`materials::sheet`]).
pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType {
        uses: vec![lighting::sky::uses(), lighting::lights::uses(), materials::pictures::uses(), materials::transmission::uses(), lighting::media::uses()],
        between: vec![geometry::between()],
        parting: vec![parted::parting()],
        observers: vec![materials::observer()],
        ..crate::EdgeType::of(port).and(materials::levels::output(mr_core::PortRole::UNNAMED)).and(world_state::port(mr_core::PortRole::UNNAMED)).grid_of::<world_state::Sample>()
    }
}

/// The generators this type supplies: components making its values for the checks of its
/// readers (and for tests stating structures), one directory each under `generators/`, found and
/// listed in the library by the build as the components are.
pub mod generators {
    include!(concat!(env!("OUT_DIR"), "/generators/the_world.rs"));
}

