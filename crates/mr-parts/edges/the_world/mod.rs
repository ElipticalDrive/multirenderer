//! The world, as the pipeline's code around a pipeline feeds it: one value in four parts, each a
//! member of an edge type of its own, held as a value of its own ([`mr_core::Parts::members`]) and
//! given only where a node reads it: `volume` (this run's changes to the cells, [`volume`]),
//! `meshes` (this run's changes to a mesh and the placements of its copies, [`meshes`]), `materials` (the colours of the
//! materials, their pictures where textures are read, the light they let through where transparency
//! is and the media inside them where media are: [`materials`]) and `lighting` (the sky and its
//! light, and its lights: [`lighting`]). A node reads a part as `PART`, a part of a part as
//! `PART.SUB` ([`Port::reads`]).
#[cfg(test)]
mod back_tests;
pub mod in_pieces;
pub mod lighting;
pub mod materials;
pub mod meshes;
pub mod parted;
#[cfg(test)]
mod parted_tests;
pub mod strategy;
pub mod volume;
pub mod world_state;

use mr_core::{Element, Meets, Parts, Port, Role, Stored};

/// The world as a whole; never a value of its own (its members are).
pub struct World;

/// The modes of a world's types: asynchronous, and nothing else.
pub const MODES: mr_core::asking::Modes = mr_core::asking::Modes::ASYNCHRONOUS;

/// `port`, of a type a world's edge carries, stating what is so of its values once for every such
/// type: where `changes` joins them they are changes, asked for box by box ([`world_state`]) by any
/// strategy ([`strategy`]) and joined where several wait; else each is all there is, taking the
/// place of the one before, given whole and nothing said back.
pub(crate) fn stated(port: Port, changes: Option<mr_core::ChangesJoin>) -> Port {
    match changes {
        Some(join) => port.changes(join).back(world_state::port).asked_by(strategy::asked_by),
        None => port.nothing_back(),
    }
    .modes(MODES)
}

/// A type of the world whose parts are members, each stated once, a line: its name, what it is, its
/// edge type and what a world stating `W` of its own gives of it (a feed by path). Gives the type's
/// port ([`members`]) and its value of such a world (`member`), and says that the type gives the
/// values its members are.
macro_rules! of_members {
    ($whole:ident: $called:literal, $what:literal; $($part:literal: $doc:literal = $port:expr, $given:expr;)* gives $($value:ty),*) => {
        $(impl mr_core::pipeline::Holds<$value> for $whole {})*

        const PARTS: &[mr_core::TypePart] = &[$(mr_core::TypePart { name: $part, doc: $doc, needs: &[] }),*];

        fn variant(held: mr_core::PartBits) -> mr_core::Port {
            let members: &[fn() -> mr_core::Port] = &[$($port),*];
            match members.iter().enumerate().find(|(k, _)| held == 1 << k) {
                Some((_, member)) => member(),
                None => mr_core::Port::of::<$whole>("").modes($crate::edges::the_world::MODES).category(mr_core::Category::new($called, $what)),
            }
        }

        /// The type, one of members.
        pub fn members() -> mr_core::Port {
            variant(0).parts(mr_core::Parts { parts: PARTS, variant: mr_core::variant(variant), stated: &[], members: true, input_knobs: &[] })
        }

        /// Its value of a world stating `W` of its own, as its members' values: none of one the world
        /// states none of, which is its type's empty value.
        pub fn member<W: $crate::edges::the_world::Own>(path: &str) -> Option<$crate::NewFeed> {
            crate::feed::member(path, PARTS, &[$($given),*])
        }
    };
}
pub(crate) use of_members;

of_members! {
    World: "world", "The world: its volume, its meshes, its materials and its lighting, each part given where it is read.";
    "volume": "this run's changes to the cells, what is held first" = || volume::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, W::VOLUME?);
    "meshes": "this run's changes to a mesh and the placements of its copies" = || meshes::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, W::TRIANGLES.map(|_| meshes::feed::<W> as crate::NewFeed)?);
    "materials": "the materials' colours, their pictures, the light they let through and the media inside them" = materials::members, materials::member::<W>;
    "lighting": "the sky and its light, and the lights" = lighting::members, lighting::member::<W>;
    gives volume::Value, meshes::Value, materials::Value, materials::pictures::Value,
        materials::transmission::Value, lighting::sky::Lights, lighting::lights::Value, materials::media::Value,
        materials::Materials, lighting::Lighting
}

/// A port carrying the world, holding the parts its node reads ([`Port::reads`]) or gives
/// ([`Port::gives`]); a pipeline has one input node of it, whose knobs are the day it is shown at
/// ([`lighting::lights::day::INPUT_KNOBS`]). Each part is of an edge type of its own, so what gives
/// one alone feeds a reader of that part of a world.
pub fn port(role: impl Role) -> Port {
    let whole = members();
    let parts = whole.parts.clone().expect("a type of members");
    Port { name: role.name(), ..whole }.parts(Parts { input_knobs: lighting::lights::day::INPUT_KNOBS, ..parts }).one_input().meets(MEETS).generators(GENERATORS)
}

/// The checks that the materials hold what the triangles of a mesh name, the world's or an input
/// node's own: the textures (where both are read: textures on meshes are) and the colours (a list of
/// none is its reader's to say).
const MEETS: &[Meets] = &[
    Meets::of::<meshes::Value, materials::pictures::Value>(textures_there, PLAIN),
    Meets::of::<meshes::triangles::Value, materials::pictures::Value>(textures_there, PLAIN),
    Meets::of::<meshes::Value, materials::Value>(colours_there, OF_LAST),
    Meets::of::<meshes::triangles::Value, materials::Value>(colours_there, OF_LAST),
];

/// What a triangle is drawn in without its texture, and without its material's colour.
const PLAIN: &str = "its material's plain colour";
const OF_LAST: &str = "the last material's colour";

fn textures_there(mesh: (&Stored, &[u32]), (_, pictures): (&Stored, &[u32])) -> Option<String> {
    let there = materials::pictures::count(pictures) as u32;
    let (k, n) = named(mesh, meshes::triangles::TEXTURE, there)?;
    Some(format!("its triangle {k} names texture {} of {there}", n - 1))
}

fn colours_there(mesh: (&Stored, &[u32]), (_, colours): (&Stored, &[u32])) -> Option<String> {
    let there = (colours.len() / materials::Material::WORDS) as u32;
    let (k, n) = named(mesh, "material", there).filter(|_| there > 0)?;
    Some(format!("its triangle {k} is of material {n} of {there}"))
}

/// The first triangle of a mesh whose field `field` is a number past `there`, by its own number
/// where its form states one, and that number of the field; none where its form holds no such field.
fn named((form, words): (&Stored, &[u32]), field: &str, there: u32) -> Option<(usize, u32)> {
    let word = |name: &str| form.fields.iter().find(|f| f.name == name).map(|f| f.word);
    let (at, number) = (word(field)?, word("number"));
    let (k, t) = words.chunks_exact(form.words).enumerate().find(|(_, t)| t[at] > there)?;
    Some((number.map_or(k, |n| t[n] as usize), t[at]))
}

/// The world's generators, each giving one member part; per part, its cases
/// picked by hand first: the volume (picked scripts, random cells growing and shrinking, a
/// world held in part, its parts arriving and leaving), the colours, the pictures, the light let
/// through, the sky (picked, random, a day's), the lights (a day's sun with a direction and a
/// point light, before the sun alone and a random direction light) and the media (of every
/// shape, before one filling all of space), then the mesh and the placements of its copies, as
/// changes (picked scripts, then random).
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
    "picked_meshes",
    "random_meshes",
];

/// What a world states of its own: its volume, its mesh or both, its colours
/// ([`materials::Coloured`]), its lights ([`lighting::sky::Lighting`]) and, where they are not made
/// from its colours, its pictures. The rest of its value every world shares ([`world`]).
pub trait Own: materials::Coloured + lighting::sky::Lighting + Sized + 'static {
    /// Its volume value by value, [`volume::feed`] of its shape, mostly: by default none, its volume
    /// empty.
    const VOLUME: Option<crate::NewFeed> = None;
    /// Its mesh, as triangles ([`meshes::triangles`]) value by value: by default none, its
    /// meshes empty.
    const TRIANGLES: Option<crate::NewFeed> = None;
    /// The placements of its mesh's copies ([`meshes::instances`]): by default one, in place.
    const INSTANCES: crate::NewFeed = meshes::in_place;
    /// Its sun's angular size by default, radians ([`lighting::lights::day::size_knob`]).
    const SUN_SIZE: f64;
    /// Its pictures: by default none of its own, each material's made from its colour
    /// ([`materials::patterned`]), given where a view asks for them and used by no feature.
    const PICTURES: Option<crate::NewFeed> = None;
    /// The share of light materials 1, 2, ... let through ([`materials::transmission`]): by
    /// default none, every material opaque.
    const TRANSMISSION: &'static [f32] = &[];
    /// Its media ([`materials::media`]): by default none.
    const MEDIA: &'static [materials::media::Medium] = &[];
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

/// The world stating `W` of its own, the settings `settings` and the doc `doc`: its settings
/// followed by its sun's size ([`lighting::lights::day::size_knob`]), its value of this type.
pub fn world<W: Own>(doc: &'static str, settings: &'static [mr_core::KnobDecl]) -> crate::World {
    let repeats: &[&str] = if W::PICTURES.is_none() { &["materials.pictures"] } else { &[] };
    crate::World { doc, settings: lighting::lights::day::with_day(settings, W::SUN_SIZE), port, feed: member::<W>, repeats, small: W::SMALL }
}

/// Beside the world, its textures' levels, which a node makes of its pictures, the whole lists a
/// storage of its meshes gives, and what the sides of its edge say to each other ([`world_state`]). What its members'
/// values use: the sky lighting, lights of a size their extent, lights naming a
/// texture light textures, pictures textures (fractional coordinates where a face's corners do not
/// cover its picture once, and transparency where one refines the light let through), a material
/// letting light through transparency, media media. What lies between two values is said of its
/// changes to the cells and to the meshes, and how they are given in parts ([`parted`]). Textures are shown as a sheet of the materials' faces
/// ([`materials::sheet`]).
pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType {
        uses: vec![lighting::sky::uses(), lighting::lights::uses(), materials::pictures::uses(), materials::transmission::uses(), materials::media::uses()],
        between: vec![volume::between(), meshes::between()],
        parting: vec![parted::parting::<volume::Change, volume::Value>(), parted::parting::<meshes::pieces::Lying, meshes::Value>()],
        observers: vec![materials::observer()],
        ..crate::EdgeType::of(port).and(materials::levels::output(mr_core::PortRole::UNNAMED))
            .and(meshes::triangles::port(mr_core::PortRole::UNNAMED)).and(meshes::instances::port(mr_core::PortRole::UNNAMED))
            .and(world_state::port(mr_core::PortRole::UNNAMED)).grid_of::<world_state::Sample>()
    }
}
