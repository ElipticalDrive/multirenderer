//! The world's lighting, a part of the world ([`super`]) whose own parts are members: `sky`
//! (the sky's colour and its light on a face by the side it faces, [`sky`]) and `lights` (a list of
//! lights: points, directions, areas and ambient light, [`lights`]) and `media` (a list of media:
//! boxes of space filled with matter taking light away and scattering it, [`media`]).
pub mod lights;
pub mod media;
pub mod sky;

/// The lighting as a whole; never a value of its own (its members are).
pub struct Lighting;

super::of_members! {
    Lighting: "world lighting", "The sky and its light, and a list of lights.";
    "sky": "the sky's colour and its light on a face by the side it faces" = || sky::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, sky::feed::<W>);
    "lights": "a list of lights: points, directions, areas and ambient light" = || lights::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, lights::feed::<W>);
    "media": "a list of media: boxes of space filled with matter taking light away and scattering it" = || media::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, media::feed::<W>);
    gives sky::Lights, lights::Value, media::Value
}
