//! A world for stress tests: one huge hollow sphere of `radius` cells and `thickness` cells
//! thick, centred on cell (8, 8, 8): the shipped structures' camera is inside. Every ray hits far;
//! nothing is near.
//! Its world changes: first the whole world as changes from an empty one; after that, `edits`
//! cells a value, a run along x or z set to materials 0-5 (dug or built), chosen by `seed` and
//! the value's number. How it ideally looks, the same every value: the colours of its
//! materials and its lights and sky.

use mr_core::KnobDecl;

use crate::setting;
use crate::edges::the_world::{lighting::lights::{self, Light}, materials::pictures::Picture};
use crate::sphere::Sphere;

/// The values of a turn of the point light round the shell's centre, its radius and its height
/// above it, cells.
const TURN: u32 = 24;
const ORBIT: f64 = 8.0;
const HEIGHT: f64 = 4.0;
/// How far across the point light is, cells.
const WIDE: f32 = 2.0;
/// The spot light: how far above the shell's centre it hangs, the angle of its cone from side to
/// side and the softness of its edge, degrees, and the texels along a side of its texture.
const ABOVE: f32 = 24.0;
const ANGLE: f32 = 50.0;
const SOFT: f32 = 5.0;
const TEXELS: u32 = 256;

use crate::edges::{
    the_world::lighting::sky::{Lighting, Lights},
    the_world::materials::{Coloured},
    the_world::geometry::{self, Edited, Seeded, Change},
};

#[cfg(test)]
mod tests;

/// The shell's shape, from the settings' values.
type Shape = Sphere;

impl Seeded for Shape {
    const SETTINGS: usize = SETTINGS.len();

    fn of(values: &[f64]) -> Shape {
        let radius = (values[0] as i32).max(2);
        Sphere { radius, thickness: (values[1] as i32).clamp(1, radius) }
    }

    /// The whole shell (no cell of it is chosen by the seed).
    fn whole(&self, _: u32) -> Vec<Change> {
        self.cells().into_iter().map(Change::from).collect()
    }

    fn cube(&self) -> (i32, i32) {
        Sphere::cube(self)
    }
}

impl Coloured for Shape {
    /// The colours of materials 1 to 5 (grass, darker grass, stone, red, blue), then grey for every
    /// material after them.
    const COLOURS: &'static [[f32; 3]] = &[
        [0.45, 0.6, 0.3], [0.35, 0.5, 0.25], [0.6, 0.55, 0.5],
        [0.8, 0.3, 0.25], [0.3, 0.4, 0.75], [0.7, 0.7, 0.7],
    ];
}

impl Lighting for Shape {
    /// A pale blue sky; full light from above, none from below, less along z than along x.
    const LIGHTS: Lights =
        Lights { sky: [0.55, 0.7, 0.9], sides: [0.35, 0.35, 0.55, 0.0, 0.2, 0.2] };
    /// White, on every face alike.
    const AMBIENT: Light = Light::ambient([1.0; 3], 0.45);
}

/// The settings, in the order a feed is given their values: the shape's, then `edits` and
/// `seed`.
const SETTINGS: &[KnobDecl] = &[
    setting::size("radius", 40.0, (2.0, 128.0), "outer radius, cells (at least 2)"),
    setting::size("thickness", 1.0, (1.0, 64.0), "cells through the shell (1 to radius)"),
    setting::edits(0.0, "cells changed each value after the first"),
    setting::seed(0.0, "which edits"),
];

/// The shell as a world the program feeds input nodes with.
pub fn world() -> crate::World {
    crate::edges::the_world::world::<Shape>(
        "A hollow sphere of radius cells, thickness thick, centred on cell (8, 8, 8) (materials 1 and 5); then `edits` cells a value. Colours, a sky and side lights, a point light with a diameter and a spot light.",
        SETTINGS,
    )
}

impl crate::edges::the_world::Own for Shape {
    const SUN_SIZE: f64 = 0.0;
    const GEOMETRY: crate::NewFeed = geometry::feed::<Edited<Shape>>;

    /// Beside the day's sun and its ambient light: a second, bluish direction light from the
    /// west-north-west and above, a warm point light `WIDE` across circling the shell's centre
    /// above it, a turn every `TURN` values, and a spot light looking down from above the centre: a
    /// point light through the texture of a cone ([`lights::cone`]).
    fn beside(value: u32) -> Vec<Light> {
        let angle = std::f64::consts::TAU * f64::from(value % TURN) / f64::from(TURN);
        let c = f64::from(crate::sphere::CENTRE);
        let at = [c + ORBIT * angle.cos(), c + HEIGHT, c + ORBIT * angle.sin()].map(|x| x as f32);
        vec![
            Light::direction(lights::unit([-0.8, 0.5, -0.3]), [0.25, 0.3, 0.45], 1.0, 0.1),
            Light::point(at, [1.0, 0.8, 0.6], 900.0).wide(WIDE),
            Light::point([c as f32, c as f32 + ABOVE, c as f32], [0.8, 0.9, 1.0], 2500.0).textured(Self::COLOURS.len() as u32, [0.0, -1.0, 0.0]),
        ]
    }

    /// The spot light's cone.
    fn cast() -> Vec<Picture> {
        vec![lights::cone(TEXELS, ANGLE.to_radians(), SOFT.to_radians())]
    }
}
