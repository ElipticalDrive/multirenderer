//! A renderer with a conversion of its own among the library parts: it takes the materials of
//! the world and the view, and a node of the library reads the colours it gives.
use mr_core::pipeline::{Build, Conversion, Pipeline};
use mr_parts::{
    edges::{camera_data::View, field::{Value, collect}, the_world::materials},
    image::Rgb,
    parts::{Tone, WorldSource},
};

mr_core::conversion! {
    Painted: "Paints a view from a world's materials.";
    takes { materials: materials::Value, view: View }
    gives { colour: Value<Rgb> }
}

/// Paints every pixel half white, given any material.
#[derive(Clone)]
pub struct Paint;

impl Conversion for Paint {
    const NAME: &'static str = "paint";
    const DOC: &'static str = "Half white everywhere where the world has a material, else black.";
    type Is<'s> = Painted<'s>;
    fn run(&mut self, takes: Takes) -> Gives {
        let level = if takes.materials.is_empty() { 0.0 } else { 0.5 };
        Gives { colour: collect(vec![Rgb([level; 3]); (takes.view.w * takes.view.h) as usize]) }
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        // The world uses light, which nothing here reads.
        let view = s.input("camera data").named("view").field("lighting", 0).holding::<View>();
        let world = s.add(WorldSource::Forest).named("world");
        let paint = s.add(Paint).materials(world.colours).view(view);
        s.output(paint.colour).named("painted");
        s.output(s.add(Tone::Vignette).colour(paint.colour).view(view).colour).named("shown");
    }
}
