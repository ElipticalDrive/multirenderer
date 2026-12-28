//! The colour of a surface, told by a plain function of where it was met, for the checks of its
//! readers: the material, the side, the place on it and the orientation each move the answer, so a
//! reader handing on another is told apart. Red 1/4 plus the material's last three bits in 32nds,
//! green 3/8 plus the side in 32nds, blue 1/2 plus 1/16 of its orientation along z; red and green plus
//! 1/16 of the place across and down; all plus 1/64 of how far the view's eye lies past a whole x (so it
//! moves with the runs). And what a hit holds only with a feature of a texture's read: blue plus the
//! last two bits of the picture it states in 32nds, red plus 1/64 of its ray's direction along y, green
//! plus 1/32 where its footprint is of any width.
use crate::edges::{camera_data::View, surface_colour::{self, Surface}};
use crate::nodes::surface_colours::{self, In, Out};
use crate::spot::Spot;
use mr_core::{Node, Role};

const WGSL: &str = "
fn $self.surface.colour(at: Spot) -> vec3<f32> {
    let eye = fract($any.view(0u).x) * 0.015625;
    return vec3<f32>(
        0.25 + f32(at.material & 7u) * 0.03125 + at.place.x * 0.0625 + eye + at.dir.y * 0.015625,
        0.375 + f32(at.side) * 0.03125 + at.place.y * 0.0625 + eye + select(0.0, 0.03125, at.cone.x + at.cone.y > 0.0),
        0.5 + at.n.z * 0.0625 + eye + f32(at.picture & 3u) * 0.03125,
    );
}
";

/// The same natively: the eye's share.
pub struct Told(f32);

impl Surface for Told {
    #[inline]
    fn colour(&self, at: &Spot) -> [f32; 3] {
        [
            0.25 + f32::from(at.material & 7) * 0.03125 + at.place[0] * 0.0625 + self.0 + at.dir[1] * 0.015625,
            0.375 + at.side as f32 * 0.03125 + at.place[1] * 0.0625 + self.0 + if at.cone.width + at.cone.spread > 0.0 { 0.03125 } else { 0.0 },
            0.5 + at.n[2] * 0.0625 + self.0 + (at.mapped.picture & 3) as f32 * 0.03125,
        ]
    }
}

pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Its colours.
    #[function(gives = Out::surface)]
    #[inline]
    pub fn surface(&self, view: &View) -> Told {
        let x = view.eye[0];
        Told((x - x.floor()) * 0.015625)
    }
}

pub fn node() -> Node {
    // It brings nothing with a feature: no pictures.
    let mut inputs = surface_colours::ports();
    inputs.retain(|p| ![In::pictures.name(), In::levels.name()].contains(&p.name));
    NodeInstance::node("scalar", Node {
        inputs,
        outputs: vec![surface_colour::port(Out::surface)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
