//! The light the world's lights bring straight to a point of a surface: per light that a direction leads
//! towards (every kind but the ambient, which is the side's: `side_lights`) and that counts there,
//! some colour of its strength at the point reaching the faintest that counts
//! (`lights::reaching`), its strength times n . d (d the direction towards it, where above 0) times
//! the share of it seen from there, one number, or per colour with coloured shadows. The shares
//! are asked of another node (`edges::light_share`), only where the light counts and the surface
//! looks towards it, so any technique finding shares goes with it.
use crate::edges::{
    camera_data, direct_light, faintest_light,
    light_share::{self, COLOUR},
    the_world::{lighting::lights, materials::pictures},
};
use crate::featured::COLOURED_SHADOWS;
use crate::list;
use mr_core::{MetaField, Port};

mr_core::node_type! {
    DirectLights: "The light the world's lights bring straight to a point of a surface: per light its strength there times max(0, n . toward) times the share of it seen from there, taken from another node instance.";
    takes { view: camera_data::View, lights: lights::Value, share: light_share::Value, faintest: faintest_light::Value }
    roles { light_textures: pictures::Value }
    gives { direct: direct_light::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of this type: the view, the lights, the textures they shine through (with
/// light textures), the shares (per colour with coloured shadows) and how faint a light counts.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        camera_data::port(In::view),
        lights::reading(In::lights).goes_on(list::any::<lights::Light>(), "no light of the lights"),
        lights::textures_port(In::light_textures),
        light_share::port(In::share).reads_with(COLOUR, COLOURED_SHADOWS),
        faintest_light::port(In::faintest),
    ]
}

/// The output of a node of this type: what its shares support (a light's extent, say), its light does
/// too.
pub(crate) fn direct() -> Port {
    direct_light::port(Out::direct).carries(In::share)
}
