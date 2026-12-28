//! A renderer built through its host in the tests with nodes of its own laid out as the library's
//! are, in their node type's directory beside this source (`laid_out/nodes/tone/`): a view's
//! colours halved, and the reference of that, found by the host's build.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::{
    edges::{camera_data::View, the_world::World},
    nodes::tone::{In, Out},
    parts::{ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches},
};

mod nodes {
    include!(concat!(env!("OUT_DIR"), "/laid_out.nodes.rs"));
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 32).field("h", 20).field("lighting", 1).holding::<View>();
        let world = s.input("world").named("world").holding::<World>();
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        cam.view(view);
        exposed.changes(world);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade").view(view).materials(world).lights(world).sky(world);
        shade.hits(raster.hits).faintest(faintest.faintest);
        let halved = s.own_instance("halved", nodes::tone::halved).named("halved");
        let held = s.own_instance("halved_reference", nodes::tone::references::halved_reference).named("held");
        for (instance, name) in [(halved, "image"), (held, "held")] {
            instance.read(In::colour, shade.colour);
            instance.read(In::view, view);
            s.output(instance.out(Out::colour)).named(name);
        }
    }
}
