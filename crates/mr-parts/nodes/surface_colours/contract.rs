//! The colour of a surface itself, whatever light falls on it, where a ray met it: its material's, or
//! where its material has a picture at the place met, the picture's there, read as the features and
//! the ray's footprint say (`materials::Seen::surface`, the one statement of the read).
use crate::edges::{
    camera_data, surface_colour,
    the_world::{self, materials::{self, Kept, levels, pictures}},
};
use crate::list;
use mr_core::{Knobs, MetaField, Port};

mr_core::node_type! {
    SurfaceColours: "The colour of a surface itself where a ray met it: its material's, or the picture's on it there.";
    takes { view: camera_data::View, materials: materials::Value }
    roles { pictures: pictures::Value, levels: levels::Value }
    gives { surface: surface_colour::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of this type: the view, the materials' colours and the pictures'
/// (`materials::seen_ports`).
pub(crate) fn ports() -> Vec<Port> {
    let mine = [camera_data::port(In::view), the_world::port(In::materials).reads("materials.colours").goes_on(list::any::<materials::Material>(), "black surfaces")];
    mine.into_iter().chain(materials::seen_ports()).collect()
}

/// How a node of this type reads pictures, by its view: whether at the coordinates stated, and the
/// most samples a read takes.
#[derive(Clone, Copy)]
pub(crate) struct Reading {
    fractional: bool,
    most: i64,
}

impl Reading {
    /// Of a node made with `k`.
    pub fn of(k: &Knobs) -> Reading {
        let most = if k.with(levels::MIP_LEVELS.name) { levels::most(k) } else { 1 };
        Reading { fractional: k.with(pictures::FRACTIONAL_COORDINATES.name), most }
    }

    /// What it keeps of the pictures and their levels given.
    #[inline]
    pub fn kept(self, pictures: Option<&pictures::Value>, levels: Option<&levels::Value>) -> Kept {
        Kept::of(pictures, self.fractional).levelled(levels, self.most)
    }
}
