//! What feeds fields of colours where a check reads them: patterns picked by hand, random channels,
//! and those as shading leaves their low bits; and, for what comes nearer to its truth alone, a
//! scene seen by one ray per pixel with that truth.
use mr_core::{Port, PortRole};

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    vec![
        (super::port::<crate::image::Rgb>(PortRole::UNNAMED), &["picked_colours", "random_colours", "shaded_colours", "scene_colours"]),
    ]
}
