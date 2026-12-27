//! What is seen by a coarse grid of rays: those of the pixels `apart` from each other along both axes of the view.
//! Each steps through the volume's cells, over the boxes it says are empty, to the first that hides,
//! then in steps of whole boxes from the eye to there. What lies between two rays and is met by neither is
//! not said to be seen (lossy by design): at the defaults, a view 1080 pixels and 60 degrees high has
//! its rays 9 cells from each other at 1000 cells, well within a box.
use crate::edges::voxel_volume::stepping::Dda;
use crate::nodes::world_sight::{self, Looks, Scene, Seen, known};
use crate::reach::Reach;
use crate::edges::{camera::Camera, voxel_volume::VoxelVolume};
use mr_core::{Component, KnobDecl, Ray, Spacing};

/// The first cell along `ray` that hides, and the distance at which the ray comes into it.
fn first<C: ?Sized, V: VoxelVolume + ?Sized>(scene: &mut Scene<C, V>, ray: &Ray) -> Option<([i32; 3], f32)> {
    let (lo, hi) = scene.volume.bounds();
    let side = scene.volume.empty_side();
    let mut at = Dda::enter(ray, lo, hi, Reach::to(scene.reach))?;
    for _ in 0..at.limit() {
        let from = at.cell.map(|c| c & -side);
        let to = from.map(|c| c + side);
        let on = if scene.volume.empty(from, to) {
            at.jump(from, to)
        } else if scene.hides(at.cell) && at.exit().1 > at.t {
            return Some((at.cell, at.t));
        } else {
            at.step()
        };
        if !on {
            break;
        }
    }
    None
}

/// Every cube `ray` comes into before the distance `to`.
fn cubes(ray: &Ray, to: f32, seen: &mut Seen) {
    // The ray in cubes for cells: its distances stay.
    let side = seen.side as f32;
    let ray = Ray { origin: ray.origin.map(|v| v / side), dir: ray.dir.map(|v| v / side) };
    let end = ray.at(to);
    let lo = [0, 1, 2].map(|a| ray.origin[a].min(end[a]).floor() as i32 - 1);
    let hi = [0, 1, 2].map(|a| ray.origin[a].max(end[a]).floor() as i32 + 2);
    let Some(mut at) = Dda::enter(&ray, lo, hi, Reach::to(to)) else { return };
    for _ in 0..at.limit() {
        if at.t >= to {
            break;
        }
        if at.exit().1 > at.t {
            seen.comes_into(at.cell, at.t);
        }
        if !at.step() {
            break;
        }
    }
}

/// Looks along the rays of the pixels so many from each other.
pub struct Coarse(u32);

impl Looks for Coarse {
    fn look<C: Camera + ?Sized, V: VoxelVolume + ?Sized>(&self, scene: &mut Scene<C, V>, seen: &mut Seen) {
        let apart = self.0;
        // The middle of each square of pixels, in a view smaller than one its last.
        let along = |size: u32| (0..size.div_ceil(apart)).map(move |k| (k * apart + apart / 2).min(size - 1));
        let [w, h] = scene.screen;
        for px in along(h).flat_map(|y| along(w).map(move |x| [x, y])) {
            let ray = scene.camera.ray(px, scene.screen).ray;
            let hidden = first(scene, &ray);
            cubes(&ray, hidden.map_or(scene.reach, |h| h.1), seen);
            if let Some((cell, t)) = hidden {
                seen.comes_into(seen.cube_of(cell), t);
            }
        }
    }
}

const APART: KnobDecl = KnobDecl {
    name: "apart",
    default: Some(8.0),
    doc: "How many pixels lie from one ray cast to the next: more is faster and misses more of what is seen.",
    range: Some((1.0, 256.0)),
    step: 1.0,
    spacing: Spacing::Logarithmic,
    ..KnobDecl::NONE
};

pub type Node = world_sight::Node<Coarse>;

pub type Is<'s> = crate::nodes::world_sight::WorldSight<'s>;

pub fn component() -> Component {
    Component {
        tested: mr_core::tested_by(crate::parts::WorldSight::SightReference),
        loss: mr_core::Loss::Design,
        known: mr_core::known_maker(|| known::answers(&[("apart", "1")])),
        ..world_sight::component(
            "What a coarse grid of the view's rays runs through up to what hides the rest (lossy: what lies between the rays is missed).",
            vec![("scalar", concat!(module_path!(), "::{Node::look}"))],
            vec![APART],
            |k| Coarse(k.get("apart") as u32),
        )
    }
}
