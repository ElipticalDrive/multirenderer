//! A renderer built through its host in the tests with a conversion of its own, placed twice: the
//! world's exposed faces scattered, nearest wins, shaded, then brightened by one number and by
//! another.
use std::sync::Arc;

use mr_core::pipeline::{Build, Conversion, Pipeline};
use mr_parts::{
    edges::{camera_data::View, field::{Field, Value}},
    image::Rgb,
    parts::{ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches, WorldSource},
};

mr_core::conversion! {
    Brightened: "Brightens a view's colours.";
    takes { colour: Value<Rgb>, view: View }
    gives { colour: Value<Rgb> }
    carries { colour: [colour] }
}

/// Brightens by a factor, the more the higher in the view: by none at its lowest row.
#[derive(Clone)]
pub struct Brighten {
    pub by: f32,
}

impl Conversion for Brighten {
    const NAME: &'static str = "brighten";
    const DOC: &'static str = "Each colour times a factor, growing from 1 at the lowest row to `by` at the top.";
    type Is<'s> = Brightened<'s>;
    fn run(&mut self, takes: Takes) -> Gives {
        let (w, h) = (takes.view.w as usize, takes.view.h as f32);
        let factor = |i: usize| self.by + (1.0 - self.by) * ((i / w) as f32 / h);
        let values = takes.colour.values.iter().enumerate().map(|(i, c)| Rgb(c.0.map(|c| c * factor(i))));
        Gives { colour: Arc::new(Field { values: values.collect() }) }
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1).holding::<View>();
        let world = s.add(WorldSource::Forest).named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        cam.view(view);
        exposed.changes(world.cells);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade").view(view).materials(world.colours).lights(world.lights).sky(world.sky);
        shade.hits(raster.hits).faintest(faintest.faintest);
        let dim = s.add(Brighten { by: 0.5 }).colour(shade.colour).view(view);
        let bright = s.add(Brighten { by: 2.0 }).colour(shade.colour).view(view);
        s.output(shade.colour).named("image");
        s.output(dim.colour).named("dim");
        s.output(bright.colour).named("bright");
    }
}
