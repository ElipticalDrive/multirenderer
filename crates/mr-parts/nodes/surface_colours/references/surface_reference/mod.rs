//! The reference of the colour of a surface, as plainly as it is stated: what its picture shows at the
//! place met, if it has one there, else its material's colour. A hit stating its own place in the
//! texture map is read at it, in the texture it names; any other at the place on the side of its cell its
//! material's picture lies on. Where levels are given and the ray has a footprint, the picture is
//! read at the level that footprint chooses, or as the mean of samples along it, the footprint
//! found in f64 (`materials::levels`); else the nearest texel.
mod known;

use crate::cone::Cone;
use crate::edges::{
    surface_colour::{self, Surface},
    the_world::materials::{self, levels::{self, Levels}, pictures::{self, Shown}},
};
use crate::featured::{FRACTIONAL_COORDINATES, MESH_TEXTURES, MIP_LEVELS};
use crate::nodes::surface_colours::{self, In, Out};
use crate::spot::Spot;
use mr_core::Node;

/// The node: whether pictures are read at the coordinates stated, whether at the place a mesh states,
/// and the most samples a read takes.
pub struct NodeInstance {
    fractional: bool,
    mesh_textures: bool,
    most: i64,
}

/// The colours, asked where a ray met a surface.
pub struct Stated {
    list: materials::Value,
    pictures: Option<pictures::Value>,
    levels: Option<levels::Value>,
    fractional: bool,
    mesh_textures: bool,
    most: i64,
}

impl Stated {
    /// What the surface's picture shows where the ray met it, none where it has none there.
    fn shown(&self, at: &Spot) -> Option<[f32; 3]> {
        let pictures = Shown::of(self.pictures.as_ref()?, self.fractional);
        let levels = self.levels.as_ref().filter(|_| at.cone != Cone::POINT);
        // 1 says a place showing no picture, k + 2 a place in texture k, 0 none of its own.
        match (at.mapped.picture, levels) {
            (1, _) => None,
            (0, None) => pictures.texel(at.material, at.side, at.place),
            (0, Some(levels)) => self.levelled(levels, &pictures, at),
            (k, None) => pictures.at(k - 2, at.mapped.at),
            (k, Some(levels)) => self.levelled_in(levels, &pictures, k - 2, at),
        }
    }

    /// On the side of a cell, at a level.
    fn levelled(&self, levels: &Levels, pictures: &Shown, at: &Spot) -> Option<[f32; 3]> {
        let (t, dir, n) = (f64::from(at.t), at.dir.map(f64::from), at.n.map(f64::from));
        if self.most > 1 {
            return levels.along(*pictures, at.material, at.side, at.place, levels::axes(at.side, t, dir, n, at.cone), self.most);
        }
        levels.texel(*pictures, at.material, at.side, at.place, |texels| levels::footprint64(texels, t, dir, n, at.cone))
    }

    /// In the texture numbered `k`, at a level.
    fn levelled_in(&self, levels: &Levels, pictures: &Shown, k: u32, at: &Spot) -> Option<[f32; 3]> {
        let (t, dir, n) = (f64::from(at.t), at.dir.map(f64::from), at.n.map(f64::from));
        if self.most > 1 {
            return levels.stated_along(*pictures, k, at.mapped.at, &at.steps, levels::sides(t, dir, n, at.cone), self.most);
        }
        levels.at(*pictures, k, at.mapped.at, at.stretch, |texels| levels::footprint64(texels, t, dir, n, at.cone))
    }
}

impl Surface for Stated {
    fn colour(&self, at: &Spot) -> [f32; 3] {
        self.shown(&surface_colours::met(at, self.mesh_textures)).unwrap_or_else(|| materials::colour(&self.list, at.material))
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The colours.
    #[function(gives = Out::surface)]
    pub fn surface(&self, materials: &materials::Value, pictures: Option<&pictures::Value>, levels: Option<&levels::Value>) -> Stated {
        Stated { list: materials.clone(), pictures: pictures.cloned(), levels: levels.cloned(), fractional: self.fractional, mesh_textures: self.mesh_textures, most: self.most }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: surface_colours::ports(),
        outputs: vec![surface_colour::port(Out::surface)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            let most = if k.with(MIP_LEVELS.name) { levels::most(k) } else { 1 };
            Box::new(NodeInstance { fractional: k.with(FRACTIONAL_COORDINATES.name), mesh_textures: k.with(MESH_TEXTURES.name), most })
        }))
    }))
}
