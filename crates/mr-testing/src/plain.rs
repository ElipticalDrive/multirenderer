//! The tests' own plain program: a camera and a world, one voxel storage, a walk, primary rays
//! and a shading by face direction. For the tests that count nodes, edges or inputs, go over
//! every edge, or edit a structure whose nodes must all be made anew: no ray is cast towards a
//! light.
use mr_core::structure::{Build, Structure};
use mr_parts::parts::{Dda, DenseGrid, FaceShade, PinholeCamera, Primary};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
        let cam = s.add(PinholeCamera).named("cam");
        let store = s.add(DenseGrid).named("store");
        let walk = s.add(Dda).named("walk");
        let prim = s.add(Primary).named("prim");
        let shade = s.add(FaceShade).named("shade");
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        prim.view(view);
        shade.view(view);
        s.output(shade.colour).named("image");
    }
}
