//! The colour of a surface, its picture read where it is asked, by the nearest texel or its levels.
use crate::edges::{
    surface_colour::{self, Surface},
    the_world::materials::{self, Kept, levels, pictures},
};
use crate::nodes::surface_colours::{self, In, Out, Reading};
use crate::spot::Spot;
use mr_core::Node;

const WGSL: &str = concat!(
    materials::seen_wgsl!(),
    "
fn $self.surface.colour(at: Spot) -> vec3<f32> {
    let count = $count.materials;
    var c = vec3<f32>(0.0);
    if (count > 0u) {
        let m = $any.materials(min(at.material - 1u, count - 1u));
        c = vec3<f32>(m.r, m.g, m.b);
    }
$with textures
    c = $self.pictured(at, c);
$end
    return c;
}
"
);

/// The colours, asked where a ray met a surface.
pub struct Coloured {
    list: materials::Value,
    pictures: Kept,
    mesh_textures: bool,
}

impl Surface for Coloured {
    #[inline]
    fn colour(&self, at: &Spot) -> [f32; 3] {
        self.pictures.seen().surface(surface_colours::met(at, self.mesh_textures), &self.list)
    }
}

/// The node: how it reads pictures.
pub struct NodeInstance(Reading);

#[mr_macros::functions]
impl NodeInstance {
    /// Its colours.
    #[function(gives = Out::surface)]
    #[inline]
    pub fn surface(&self, materials: &materials::Value, pictures: Option<&pictures::Value>, levels: Option<&levels::Value>) -> Coloured {
        Coloured { list: materials.clone(), pictures: self.0.kept(pictures, levels), mesh_textures: self.0.mesh_textures }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: surface_colours::ports(),
        outputs: vec![surface_colour::port(Out::surface)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(Reading::of(k)))))
    }))
}
