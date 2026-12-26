//! A picture kept over frames: each pixel's ray moved within the pixel frame by frame, the last
//! frame's colours fetched from where that frame's camera, whose rays were moved too, saw the same
//! point, held to the spread of the pixel's neighbours now and blended with this frame's. Three late
//! edges carry the colours, the hits and the camera of the frame before. A pixel whose ray met another
//! cell the frame before starts over, so what is smoothed is what changes within a cell, as a texture
//! does, not the edges between cells. Of the textured test world at 320 x 200 the picture is off the
//! mean of 128 frames by 0.036 with the camera still and 0.038 while it moves, one frame alone by
//! 0.063; of cells of one colour each it is no nearer than one frame alone (both 0.024, still).
//! Lossy: a history moved is blended from four pixels, and one held to its neighbours forgets what
//! is thinner than they are.
use mr_core::structure::{Build, Structure};
use mr_parts::parts::{
    BilinearReprojection, Dda, DenseGrid, FaceShade, JitteredRays, PinholeCamera,
    VarianceClipHistory,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s
            .input("camera data")
            .named("view")
            .field("w", 320)
            .field("h", 200)
            .field("textures", 1);
        let world = s.input("world").named("world");
        let cam = s.add(PinholeCamera).named("cam");
        let store = s.add(DenseGrid).named("store");
        let walk = s.add(Dda).named("walk");
        let rays = s.add(JitteredRays).named("rays");
        let shade = s.add(FaceShade).named("shade");
        let moved = s.add(BilinearReprojection).named("moved");
        let blend = s.add(VarianceClipHistory).named("blend");
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        rays.camera(cam.camera);
        rays.query(walk.query);
        rays.view(view);
        shade.hits(rays.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        shade.pictures(world);
        moved.colour(shade.colour);
        moved.last(blend.colour.late());
        moved.hits(rays.hits);
        moved.last_hits(rays.hits.late());
        moved.camera(rays.camera);
        moved.last_camera(rays.camera.late());
        moved.view(view);
        blend.colour(shade.colour);
        blend.last(moved.colour);
        blend.view(view);
        s.output(blend.colour).named("image");
    }
}
