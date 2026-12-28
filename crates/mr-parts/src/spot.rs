//! Where a ray met a surface, as a read of the surface's texture sees it ([`Spot`]): made from a
//! hit by the ray query edge type, read by the world's materials (`materials::Seen`), so neither
//! names the other.
use crate::cone::Cone;

/// What light a world's materials let through, as whoever's ray goes on behind what it meets asks it:
/// told by the world's materials, asked by the ray query edge type (`ray_query::panes`).
pub trait LetsLight {
    /// The share of light, per colour, `material` lets through on the side of its block and at the
    /// place on it (as in [`Spot`]) `at` says.
    fn share(&self, material: u16, at: impl FnOnce() -> (usize, [f32; 2])) -> [f32; 3];
    /// Whether it lets light through whatever a texture on a side of it says.
    fn clear(&self, material: u16) -> bool;
}

/// A hit's place in the world's texture map, as the hit states it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct InPicture {
    /// 0: none stated (a block's face, whose material and side say it); 1: a place showing no
    /// picture (the material's colour); `n + 2`: in texture `n`.
    pub picture: u32,
    /// The coordinates there, in the picture's own units (`[0, 0]` its top left, `[1, 1]` its
    /// bottom right), not kept to them.
    pub at: [f32; 2],
}

impl InPicture {
    pub const NONE: InPicture = InPicture { picture: 0, at: [0.0; 2] };
    /// A place showing no picture.
    pub const PLAIN: InPicture = InPicture { picture: 1, ..InPicture::NONE };
}

/// How far the coordinates a hit states go per unit of the world along the surface, by the ray meeting
/// it: `[u, v]` `along` the way the ray goes over the surface, and `across` that way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Strides {
    pub along: [f32; 2],
    pub across: [f32; 2],
}

impl Strides {
    pub const NONE: Strides = Strides { along: [0.0; 2], across: [0.0; 2] };
}

/// The material met, the side of its block it was met on and the place there (each 0 to 1
/// across the side), the distance `t` along the ray, the ray's direction `dir`, the face's
/// orientation `n`, the ray's footprint `cone` (zero width: a sample at a point, as for a
/// ray no camera made), the place in the texture map the hit states, `mapped`, and how far its
/// coordinates go per unit of the world: `stretch`, u and v each at most, or `steps`, by the ray's way; a
/// part the hit does not hold, its value of none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub material: u16,
    pub side: usize,
    pub place: [f32; 2],
    pub t: f32,
    pub dir: [f32; 3],
    pub n: [f32; 3],
    pub cone: Cone,
    pub mapped: InPicture,
    pub stretch: [f32; 2],
    pub steps: Strides,
}

impl Spot {
    /// On a surface of `material`, nothing more of it said: all a surface is asked with where no
    /// texture is asked for (the feature `textures`).
    #[inline]
    pub fn of(material: u16) -> Spot {
        Spot { material, ..Spot::default() }
    }
}

/// [`Spot`] in WGSL, its parts in one row: `cone` the footprint's width and spread, `picture` and `at` as
/// [`InPicture`], `steps` along (xy) and across (zw).
pub(crate) const WGSL: &str = "struct Spot { material: u32, side: u32, place: vec2<f32>, t: f32, dir: vec3<f32>, n: vec3<f32>, cone: vec2<f32>, picture: u32, at: vec2<f32>, stretch: vec2<f32>, steps: vec4<f32> }
";
