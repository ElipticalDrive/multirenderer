//! A renderer with a conversion of its own that takes what components of the library take in ways of
//! their own, and gives a member of a world to one of them.
use mr_core::structure::{Build, Conversion, Structure};
use mr_parts::edges::{camera_data::View, instances, the_world::{World, geometry, materials::pictures}, tiles};

mr_core::conversion! {
    Taking: "Makes a world's changes of several values.";
    takes { view: View, tiles: tiles::Value, pictures: pictures::Value, instances: instances::Value }
    gives { changes: geometry::Value }
    of { changes: [view] }
}

/// Takes them all and changes nothing.
#[derive(Clone)]
pub struct Take;

impl Conversion for Take {
    const NAME: &'static str = "take";
    const DOC: &'static str = "No change.";
    type Is<'s> = Taking<'s>;
    fn run(&mut self, _: Takes) -> Gives {
        Gives { changes: Default::default() }
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data").named("view").holding::<View>();
        let world = s.input("world").named("world").holding::<World>();
        let instances = s.input("instances").named("instances");
        let tiles = s.node("screen_tiles").named("tiles");
        tiles.read("view", view);
        let take = s.add(Take).view(view).tiles(tiles.out("tiles")).pictures(world).instances(instances);
        let exposed = s.node("exposed_faces").named("exposed");
        exposed.read("changes", take.changes);
        s.output(exposed.out("faces")).named("faces");
    }
}
