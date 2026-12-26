//! The reference of what is seen: the ray of every pixel, cut in `f64` at every plane between cells it
//! crosses up to the view's reach; the middle of each stretch between two cuts says which cell it
//! runs through, and the first that hides ends it.
use crate::nodes::world_sight::{self, Looks, Scene, Seen, known};
use crate::edges::{camera::Camera, voxel_volume::VoxelVolume};
use mr_core::{Component, Ray};

/// The distances along `ray` at which it crosses from one cell to another, from 0 to `reach`, both among
/// them, in order.
fn cuts(ray: &Ray, reach: f64) -> Vec<f64> {
    let mut all = vec![0.0, reach];
    for a in 0..3 {
        let (o, d) = (f64::from(ray.origin[a]), f64::from(ray.dir[a]));
        let end = o + d * reach;
        let planes = o.min(end).ceil() as i64..=o.max(end).floor() as i64;
        all.extend(planes.filter(|_| d != 0.0).map(|p| (p as f64 - o) / d).filter(|&t| 0.0 < t && t < reach));
    }
    all.sort_by(f64::total_cmp);
    all
}

/// Looks along every pixel's ray.
pub struct EveryPixel;

impl Looks for EveryPixel {
    fn look<C: Camera + ?Sized, V: VoxelVolume + ?Sized>(&self, scene: &mut Scene<C, V>, seen: &mut Seen) {
        let [w, h] = scene.screen;
        for px in (0..h).flat_map(|y| (0..w).map(move |x| [x, y])) {
            let ray = scene.camera.ray(px, scene.screen).ray;
            for stretch in cuts(&ray, f64::from(scene.reach)).windows(2).filter(|s| s[0] < s[1]) {
                let middle = (stretch[0] + stretch[1]) / 2.0;
                let cell = [0, 1, 2].map(|a| (f64::from(ray.origin[a]) + f64::from(ray.dir[a]) * middle).floor() as i32);
                seen.comes_into(seen.cube_of(cell), stretch[0] as f32);
                if scene.hides(cell) {
                    break;
                }
            }
        }
    }
}

pub type Node = world_sight::Node<EveryPixel>;

pub type Is<'s> = crate::nodes::world_sight::WorldSight<'s>;

pub fn component() -> Component {
    Component {
        meta: &[("is", "reference")],
        known: mr_core::known_maker(|| known::answers(&[])),
        ..world_sight::component(
            "Reference: every cell the ray of each pixel runs through, up to the first that hides, in f64.",
            vec![("scalar", concat!(module_path!(), "::{Node::look}"))],
            vec![],
            |_| EveryPixel,
        )
    }
}
