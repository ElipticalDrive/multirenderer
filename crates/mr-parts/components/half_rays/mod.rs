//! Primary rays at half resolution along each axis: one ray per block of 2 x 2 pixels, through
//! the centre of its top left pixel, its hit written to every pixel of the block (the nearest
//! upscale; blocks at the right and bottom edges of a frame of odd size are cut to it). Lossy by
//! design against the rays through every pixel (the reference of the type, `pixel_rays`): a
//! quarter of the pixels is exact, the others hold their block's hit (another t, another cell at
//! edges). A block's hit lies along the ray cast for it, so the camera of the rays cast
//! ([`Lent`]) is given on the output `camera`, for whoever asks where a hit is. Scalar only, as its
//! pattern `pixel_rays`.
use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera},
    camera_data::{self, View},
    field,
    ray_query::{self, Finds, Held, Hit, Members, Reach, laid},
};
use crate::nodes::query_hits::{Casts, Lent};
use mr_core::{Access, Combine, Component, Domain, DynNode, Extent, FnDecl, Io, Out, Read, Write};

pub struct Node {
    tmax: f32,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// The grid of one index per block of 2 x 2 pixels.
const BLOCKS: mr_core::Shape = mr_core::Shape::new("blocks", |words| {
    let v = View::of(words);
    [v.w.div_ceil(2), v.h.div_ceil(2)]
});

/// The pixels cast: the top left one of each block.
pub struct Corners;

impl Casts for Corners {
    #[inline]
    fn cast_for(&self, px: [u32; 2], _: [u32; 2]) -> [u32; 2] {
        px.map(|v| v & !1)
    }
}

/// The camera of the rays cast, for scalar code built together (the camera compiled in where the
/// build gives it as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn camera<C: Camera>(_: &Node, cam: C) -> Lent<C, Corners> {
    Lent { cam, casts: Corners }
}

/// Block `px` (pixels `2 px` to `2 px + 1` along each axis): its top left pixel cast, the hit
/// scattered to the block's pixels in the frame; for scalar code built together (camera and
/// query compiled in where the build gives them as their providers' own values) and its node's
/// own `call` alike.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn hits<I: Members, O: Members, C: Camera + ?Sized, Q: Finds + ?Sized>(
    node: &Node,
    px: [u32; 2],
    _: [u32; 2],
    cam: &C,
    query: &Q,
    view: &View,
    hits: &mut Vec<(u32, f32, Hit<O>)>,
    sets: (I, O),
) {
    let (screen, x0, y0) = ([view.w, view.h], px[0] * 2, px[1] * 2);
    let hit = ray_query::cast_placed(query, &cam.ray([x0, y0], screen), Reach::to(node.tmax), sets);
    for y in y0..(y0 + 2).min(screen[1]) {
        hits.extend((x0..(x0 + 2).min(screen[0])).map(|x| (y * screen[0] + x, 0.0, hit)));
    }
}
ray_query::holdings!(hits<C: Camera, Q: Finds>(node: &Node, px: [u32; 2], extent: [u32; 2],
    cam: &C, query: &Q, view: &View, hits: &mut Vec<(u32, f32, Hit<O>)>); sets);

impl Node {
    fn run(&self, io: &mut Io) {
        let held = Held::new(self.held);
        let cam: &camera::Value = io.input(0);
        let query = ray_query::input(io, 1);
        let view: &View = io.input(2);
        let mut values = vec![Hit::miss(held); view.w as usize * view.h as usize];
        let (grid, mut landed) = (BLOCKS.of(&view.words()), vec![]);
        for by in 0..grid[1] {
            for bx in 0..grid[0] {
                hits(self, [bx, by], grid, &**cam, &query, view, &mut landed, (held, held));
                for (i, _, hit) in landed.drain(..) {
                    values[i as usize] = hit;
                }
            }
        }
        io.put::<laid::Value>(0, Arc::new(laid::HitField::of(held.bits(), &values)));
    }
}

impl DynNode for Node {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.run(io)
        } else {
            let cam = io.input::<camera::Value>(0).clone();
            camera::give(io, 1, camera(self, cam));
        }
    }
}

pub type Is<'s> = crate::nodes::query_hits::QueryHits<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![camera::port("camera"), ray_query::port("query"), camera_data::port("view")],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>("hits").carries("query")), camera::port("camera")],
        functions: vec![
            FnDecl {
                reads: vec![
                    Read::Input { input: 0, how: Access::Calls },
                    Read::Input { input: 1, how: Access::Calls },
                    Read::Input { input: 2, how: Access::AtAny },
                ],
                writes: vec![Write::Output { port: 0, how: Out::Scatter(Combine::Unique, Extent { input: 2, shape: &camera_data::PIXELS }) }],
                apis: vec!["scalar"],
                ..FnDecl::new("hits", Domain::Grid(Extent { input: 2, shape: &BLOCKS }))
            },
            FnDecl {
                reads: vec![Read::Input { input: 0, how: Access::Calls }],
                writes: vec![Write::Output { port: 1, how: Out::Callable }],
                apis: vec!["scalar"],
                ..FnDecl::new("camera", Domain::Open)
            },
        ],
        code: vec![("scalar", ray_query::holdings_code!("hits", ["camera"], "hits", "query"))],
        meta: &[("is", "technique")],
        cases: mr_core::Cases { keeps: vec![camera::AS_CAST], ..Default::default() },
        loss: mr_core::Loss::Design,
        ..Component::new(
            "The first hit along the camera's ray through the top left pixel of each block of 2 x 2, given to the block; with the camera of the rays cast.",
            mr_core::node_maker(|k| Box::new(Node { tmax: camera_data::far(k), held: ray_query::held_out(k, 0) })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edges::ray_query::{Set};
    use crate::edges::ray_query::RayQuery;
    use crate::edges::camera::Pinhole;
    use crate::edges::ray_query::Full;
    use mr_core::Ray;

    /// A query answering every ray with a hit naming its direction's bits.
    struct Echo;

    impl RayQuery<Full> for Echo {
        fn cast(&self, ray: &Ray, _: Reach) -> Option<Hit<Full>> {
            let c = ray.dir.map(|d| d.to_bits() as i32);
            Some(ray_query::axis_hit(1.0, c, [0, 0, 1], 1))
        }
    }

    #[test]
    fn each_pixel_holds_the_hit_of_its_block_s_top_left_pixel() {
        let cam = Pinhole::looking([1.0, 2.0, 3.0], [4.0, 1.0, -2.0], 70.0, 0.5);
        let node = Node { tmax: 1000.0, held: 0 };
        for (w, h) in [(7, 5), (8, 4), (1, 1), (3, 1), (1, 6)] {
            let view = View { w, h, ..View::EMPTY };
            let grid = BLOCKS.of(&view.words());
            let mut out = vec![None; (w * h) as usize];
            for by in 0..grid[1] {
                for bx in 0..grid[0] {
                    let mut landed = vec![];
                    hits(&node, [bx, by], grid, &cam, &ray_query::Kept(Echo), &view, &mut landed, (Full::NONE, Full::NONE));
                    for (i, _, hit) in landed {
                        assert!(out[i as usize].replace(hit).is_none(), "pixel {i} written twice");
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let ray = cam.ray([x & !1, y & !1], [w, h]);
                    let want = Echo.cast(&ray, Reach::to(1000.0)).map(|h| h.placed(&ray));
                    assert_eq!(out[(y * w + x) as usize], want, "pixel {x} {y} of {w} x {h}");
                    // The camera given is that of the rays cast, a point of one within its bounds.
                    let given = camera(&node, &cam);
                    assert_eq!(given.ray([x, y], [w, h]), ray);
                    let on = [0, 1, 2].map(|k| ray.origin[k] + 3.0 * ray.dir[k]);
                    let [x0, y0, x1, y1] = given.bounds(&[on], [w, h]);
                    assert!((x0..x1).contains(&x) && (y0..y1).contains(&y));
                }
            }
        }
    }
}
