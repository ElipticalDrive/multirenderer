//! An orthographic camera as the camera data gives it: parallel rays along the direction from
//! the eye to the target (y up), from points of the plane through the eye across that
//! direction; the view as many cells high as the camera data's height says, as wide as the
//! image's aspect says, moved up by the camera data's lens shift in half-heights. The camera
//! data's field of view is not read. Its WGSL bounds are the whole image (always right).
use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera, Cast, Cone},
    camera_data::{self, View},
};
use crate::nodes::view_camera::{In, Out};
use mr_core::{
    Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, Ray, Read, Vec3, Write,
    math,
};

/// The camera: eye, its three axes, half the view's height and the shift.
pub struct Orthographic {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    half: f32,
    shift: f32,
}

impl Camera for Orthographic {
    /// Its footprint: a pixel's height wide (the view's height over the image's in pixels),
    /// spreading not at all. One formula with [`WGSL`]'s, from the image's middle, exact, and
    /// divided last, as the pinhole's: another rounds a column in the plane between two layers of
    /// cells to one side of it.
    fn ray(&self, px: [u32; 2], screen: [u32; 2]) -> Cast {
        let (w, h) = (screen[0] as f32, screen[1] as f32);
        let u = (px[0] as f32 * 2.0 + 1.0 - w) / h * self.half;
        let v = ((h - 1.0 - px[1] as f32 * 2.0) / h + self.shift) * self.half;
        let ray = Ray { origin: math::add(self.eye, math::add(math::scale(self.right, u), math::scale(self.up, v))), dir: self.forward };
        Cast { ray, cone: Cone { width: 2.0 * self.half / screen[1].max(1) as f32, spread: 0.0 } }
    }
    /// The inverse of `ray`; nothing behind the plane through the eye.
    fn pixel(&self, p: Vec3, screen: [u32; 2]) -> Option<[f32; 2]> {
        let (w, h) = (screen[0] as f32, screen[1] as f32);
        let aspect = w / h;
        let d = math::sub(p, self.eye);
        if math::dot(d, self.forward) < 0.0 {
            return None;
        }
        let x = (math::dot(d, self.right) / (self.half * aspect) + 1.0) / 2.0 * w - 0.5;
        let y = (1.0 + self.shift - math::dot(d, self.up) / self.half) / 2.0 * h - 0.5;
        Some([x, y])
    }
}

impl Orthographic {
    /// Looking from `eye` at `target` (y up), the view `height` cells high, moved up by `shift`.
    fn looking(eye: Vec3, target: Vec3, height: f32, shift: f32) -> Orthographic {
        let [forward, right, up] = camera::axes(eye, target);
        Orthographic { eye, forward, right, up, half: height / 2.0, shift }
    }
    /// What its WGSL binding holds: eye, forward, right, up, half the height, the shift.
    fn words(&self) -> Vec<u32> {
        let floats = [self.eye, self.forward, self.right, self.up].concat();
        floats.iter().chain([&self.half, &self.shift]).map(|f| f.to_bits()).collect()
    }
    fn of_words(w: &[u32]) -> Orthographic {
        let f = |i: usize| f32::from_bits(w[i]);
        let v = |i: usize| [f(i), f(i + 1), f(i + 2)];
        Orthographic { eye: v(0), forward: v(3), right: v(6), up: v(9), half: f(12), shift: f(13) }
    }
}

pub struct NodeInstance {
    camera: Arc<Orthographic>,
    version: u64,
}

/// Its camera, for scalar code built together and its node's own `call` alike.
#[inline]
pub fn camera(instance: &NodeInstance) -> Arc<Orthographic> {
    instance.camera.clone()
}

impl DynInstance for NodeInstance {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            let p = io.read::<View>(In::view);
            let aimed = Orthographic::looking(p.eye, p.target, p.height, p.shift);
            if aimed.words() != self.camera.words() {
                self.camera = Arc::new(aimed);
                self.version += 1;
            }
        } else {
            camera::give(io, Out::camera, camera(self));
        }
    }
    fn words_version(&self) -> u64 {
        self.version
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.camera.words()]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let words = words.into_iter().next().expect("the camera's binding");
        self.camera = Arc::new(Orthographic::of_words(&words));
        self.version += 1;
    }
}

const WGSL: &str = concat!(
    "
@group(0) @binding($bind.0) var<storage, read_write> $self.p: array<f32, 14>;
fn $self.camera.ray(px: vec2<u32>, screen: vec2<u32>) -> Ray {
    let eye = vec3<f32>($self.p[0], $self.p[1], $self.p[2]);
    let forward = vec3<f32>($self.p[3], $self.p[4], $self.p[5]);
    let right = vec3<f32>($self.p[6], $self.p[7], $self.p[8]);
    let up = vec3<f32>($self.p[9], $self.p[10], $self.p[11]);
    let half = $self.p[12];
    let u = (f32(px.x) * 2.0 + 1.0 - f32(screen.x)) / f32(screen.y) * half;
    let v = ((f32(screen.y) - 1.0 - f32(px.y) * 2.0) / f32(screen.y) + $self.p[13]) * half;
    return Ray(eye + (right * u + up * v), forward);
}
fn $self.camera.cone(screen: vec2<u32>) -> vec2<f32> {
    return vec2<f32>($self.divide(2.0 * $self.p[12], f32(max(screen.y, 1u))), 0.0);
}
",
    camera::whole_image_wgsl!(),
    camera::aim_wgsl!("    $self.p[12] = pose.height / 2.0; $self.p[13] = pose.shift;\n"),
);

pub fn node() -> Node {
    Node {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![camera::port(Out::camera)],
        functions: vec![
            FnDecl {
                reads: vec![In::view.read(Access::AtAny)],
                writes: vec![Write::State],
                apis: vec!["scalar", "wgsl"],
                ..FnDecl::new("aim", Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Out::camera.write(mr_core::Out::Callable)],
                apis: vec!["scalar", "wgsl"],
                ..FnDecl::new("camera", Domain::Open)
            },
        ],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{camera}"))],
        loss: mr_core::Loss::Rounding(&[("cpu", 2), ("gpu", 4)]),
        ..Node::new(mr_core::instance_maker(|_| {
            let p = View::EMPTY;
            Box::new(NodeInstance { camera: Arc::new(Orthographic::looking(p.eye, p.target, p.height, p.shift)), version: 0 })
        }))
    }
}

#[cfg(test)]
#[path = "tests/orthographic_camera.rs"]
mod tests;
