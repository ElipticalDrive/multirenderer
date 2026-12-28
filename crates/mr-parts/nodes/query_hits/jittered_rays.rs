//! Jittered primary rays: for every pixel, asks a ray query along a camera ray through a point
//! inside the pixel moved from its centre by a jitter chosen once per run from `seed` and the
//! view's number, the same for every pixel of the image (as temporal antialiasing moves it).
//! The camera gives rays through pixel centres only, so the point is the centre of one of
//! `grid` x `grid` equal sub-pixels: the camera asked for pixel `[x * grid + jx, y * grid + jy]`
//! of an image `grid` times as wide and high. Every camera answers for any image, so this holds
//! for every camera. The rays so moved are a camera's too ([`Moved`]), given on the output
//! `camera`: a hit's point lies along its ray, not along the ray through its pixel's centre, so
//! whoever asks where a hit is (a shading, shares of lights) is given this camera with the hits.
//! Lossy by design against the rays through the centres (the reference of the type,
//! `pixel_rays`): a jittered ray is another ray, its hit at another t, often in another cell at
//! edges; only with `grid` odd and the middle sub-pixel drawn is an image exact. Scalar only, as
//! its pattern `pixel_rays`.
use crate::edges::{
    camera::{self, Camera, Cast},
    camera_data,
    field,
    ray_query::{self, Finds, Hit, Members, Reach, laid},
};
use crate::through::Through;
use crate::setting;
use crate::nodes::query_hits::{In, Out};
use mr_core::{
    Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, Read, Samplings, Vec3,
    Write,
};
use crate::random::{self, hash};

pub struct NodeInstance {
    seed: u32,
    grid: u32,
    tmax: f32,
    /// The view's number: how many runs `advance` began.
    run: u32,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

impl NodeInstance {
    /// The image's sub-pixel, each of `0..grid`.
    fn jitter(&self) -> [u32; 2] {
        let s = random::of_run(self.seed, self.run);
        [s % self.grid, hash(s) % self.grid]
    }
}

/// A new run begins: its jitter drawn.
#[inline]
pub fn advance(instance: &mut NodeInstance) {
    instance.run = instance.run.wrapping_add(1);
}

/// The camera whose rays through the pixels' centres are `cam`'s through the image's sub-pixel
/// `jitter` of `grid` x `grid` in each.
pub struct Moved<C> {
    cam: C,
    grid: u32,
    jitter: [u32; 2],
}

impl<C: Camera> Moved<C> {
    /// The place on the finer run of pixel `px`, and that image's size.
    #[inline]
    fn finer(&self, px: [u32; 2], screen: [u32; 2]) -> ([u32; 2], [u32; 2]) {
        ([0, 1].map(|a| px[a] * self.grid + self.jitter[a]), screen.map(|s| s * self.grid))
    }
    /// The ray of pixel `px`, its footprint that of the finer run.
    #[inline]
    fn fine(&self, px: [u32; 2], screen: [u32; 2]) -> Cast {
        let (px, screen) = self.finer(px, screen);
        self.cam.ray(px, screen)
    }
}

impl<C: Camera> Camera for Moved<C> {
    /// It stands for its pixel of the image, not of the finer one it is cast through: its
    /// footprint is the pixel's.
    #[inline]
    fn ray(&self, px: [u32; 2], screen: [u32; 2]) -> Cast {
        Cast { cone: self.cam.ray(px, screen).cone, ..self.fine(px, screen) }
    }
    fn bounds(&self, points: &[Vec3], screen: [u32; 2]) -> [u32; 4] {
        let b = self.cam.bounds(points, self.finer([0; 2], screen).1);
        [0, 1, 2, 3].map(|i| b[i].saturating_sub(self.jitter[i % 2]).div_ceil(self.grid))
    }
    fn pixel(&self, p: Vec3, screen: [u32; 2]) -> Option<[f32; 2]> {
        let at = self.cam.pixel(p, self.finer([0; 2], screen).1)?;
        Some([0, 1].map(|a| (at[a] - self.jitter[a] as f32) / self.grid as f32))
    }
    fn exact(&self, px: [u32; 2], screen: [u32; 2]) -> Option<Through> {
        let (px, screen) = self.finer(px, screen);
        self.cam.exact(px, screen)
    }
}

/// The run's camera, for scalar code built together (the camera moved compiled in where the
/// build gives it as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn camera<C: Camera>(instance: &NodeInstance, cam: C) -> Moved<C> {
    Moved { cam, grid: instance.grid, jitter: instance.jitter() }
}

/// `hits` per pixel, for scalar code built together (camera and query compiled in where the
/// build gives them as their providers' own values) and its node's own `call` alike.
#[inline]
pub fn hits<I: Members, O: Members, C: Camera + ?Sized, Q: Finds + ?Sized>(
    instance: &NodeInstance,
    px: [u32; 2],
    extent: [u32; 2],
    cam: &C,
    query: &Q,
    (asks, gives): (I, O),
) -> Hit<O> {
    let moved = camera(instance, cam);
    // Its footprint asked of the camera only where the hits hold it.
    let ray = if gives.holds::<ray_query::Footprint>() { moved.ray(px, extent) } else { moved.fine(px, extent) };
    ray_query::cast_placed(query, &ray, Reach::to(instance.tmax), (asks, gives))
}
ray_query::holdings!(hits<C: Camera, Q: Finds>(instance: &NodeInstance, px: [u32; 2], extent: [u32; 2],
    cam: &C, query: &Q) -> Hit<O>; sets);

impl DynInstance for NodeInstance {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            advance(self);
        } else if f == 2 {
            let cam = io.read::<camera::Value>(In::camera).clone();
            camera::give(io, Out::camera, camera(self, cam));
        } else {
            let cam = io.read::<camera::Value>(In::camera).clone();
            let query = ray_query::input(io, In::query);
            laid::run(io, Out::hits, self.held, |px, screen, held| {
                hits(self, px, screen, &*cam, &query, (held, held))
            });
        }
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![camera::port(In::camera), ray_query::port(In::query), camera_data::port(In::view)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query)), camera::port(Out::camera)],
        knobs: vec![
            setting::seed(1.0, "which jitters"),
            setting::size("grid", 4.0, (1.0, 16.0), "sub-pixels along each axis a jitter chooses among (below 1 taken as 1: the centres, no jitter)"),
        ],
        functions: vec![
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Write::State],
                apis: vec!["scalar"],
                chooses: Some(Samplings { spread: 0.03 }),
                ..FnDecl::new("advance", Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State, In::camera.read(Access::Calls), In::query.read(Access::Calls)],
                writes: vec![Out::hits.write(mr_core::Out::One)],
                apis: vec!["scalar"],
                ..FnDecl::new("hits", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
            },
            FnDecl {
                reads: vec![Read::State, In::camera.read(Access::Calls)],
                writes: vec![Out::camera.write(mr_core::Out::Callable)],
                apis: vec!["scalar"],
                ..FnDecl::new("camera", Domain::Open)
            },
        ],
        code: vec![("scalar", ray_query::holdings_code!("hits", ["advance", "camera"], "hits", "query"))],
        cases: mr_core::Cases { keeps: vec![camera::AS_CAST], ..Default::default() },
        loss: mr_core::Loss::Design,
        ..Node::new(mr_core::instance_maker(|k| {
            let grid = (k.get("grid") as u32).max(1);
            Box::new(NodeInstance { seed: k.get("seed") as u32, grid, tmax: camera_data::far(k), run: 0, held: ray_query::held_out(k, Out::hits) })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edges::ray_query::{RayQuery, Set};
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
    fn each_run_one_sub_pixel_for_every_pixel_and_grid_one_gives_the_centres() {
        let cam = Pinhole::looking([1.0, 2.0, 3.0], [4.0, 1.0, -2.0], 60.0, 0.25);
        let mut seen = std::collections::HashSet::new();
        for (seed, grid) in [(1, 4), (7, 3), (3, 1)] {
            let mut instance = NodeInstance { seed, grid, tmax: 1000.0, run: 0, held: 0 };
            for _ in 0..200 {
                advance(&mut instance);
                let j = instance.jitter();
                assert!(j[0] < grid && j[1] < grid);
                seen.insert((grid, j));
                for (px, screen) in [([0, 0], [7, 5]), ([6, 4], [7, 5]), ([3, 9], [16, 10])] {
                    let got: Hit<Full> = hits(&instance, px, screen, &cam, &ray_query::Kept(Echo), (Full::NONE, Full::NONE));
                    // The finer grid's ray, the footprint its pixel's.
                    let fine = cam.ray([px[0] * grid + j[0], px[1] * grid + j[1]], [screen[0] * grid, screen[1] * grid]);
                    let want = crate::cone::Cast { cone: cam.ray(px, screen).cone, ..fine };
                    assert_eq!(got, Echo.cast(&want, Reach::to(1000.0)).expect("a hit").placed(&want));
                    // The camera given is the one cast by: its ray that ray, and the place it
                    // sees a point of it at that pixel.
                    let given = camera(&instance, &cam);
                    assert_eq!(given.ray(px, screen), want);
                    let on = [0, 1, 2].map(|k| want.origin[k] + 3.0 * want.dir[k]);
                    let at = given.pixel(on, screen).expect("in front");
                    assert!((0..2).all(|a| (at[a] - px[a] as f32).abs() < 1e-3), "{at:?} for {px:?}");
                    let [x0, y0, x1, y1] = given.bounds(&[on], screen);
                    assert!((x0..x1).contains(&px[0]) && (y0..y1).contains(&px[1]));
                    if grid == 1 {
                        let ray = cam.ray(px, screen);
                        assert_eq!(got, Echo.cast(&ray, Reach::to(1000.0)).expect("a hit").placed(&ray));
                    }
                }
            }
        }
        // Every sub-pixel is drawn over 200 runs.
        assert_eq!(seen.len(), 16 + 9 + 1);
    }
}
