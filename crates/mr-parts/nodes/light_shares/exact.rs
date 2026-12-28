//! The share of a light seen from a point as plainly as it is stated, for the references: rays
//! towards it with their directions and shares in f64 ([`sampled`]), the surfaces a ray meets
//! listed (`ray_query::panes::exactly`).
use crate::edges::{
    light_share,
    ray_query::{RayQuery, Set, panes::{Panes, Passes, exactly}},
    the_world::lighting::{lights::{self, Light}, sky::direct},
};
use mr_core::Ray;

/// Direction `(x, y)` (on the unit disc or square) across `light` seen from `origin`, in f64:
/// d + x u + y v, d its direction and (u, v) its extent (`lights::toward`, `lights::extent`).
fn towards(light: &Light, origin: [f32; 3], x: f64, y: f64) -> [f32; 3] {
    let d = lights::toward(light, origin).map(f64::from);
    let (u, v) = lights::extent(light, origin);
    [0, 1, 2].map(|k| (d[k] + (x * f64::from(u[k]) + y * f64::from(v[k]))) as f32)
}

/// Whether `light` has no extent seen from `origin` (one ray along its direction shows it).
fn narrow(light: &Light, origin: [f32; 3]) -> bool {
    let (u, v) = lights::extent(light, origin);
    u.iter().chain(&v).all(|&c| c == 0.0)
}

/// The share of the whole of `light` seen from `origin` ([`sampled`], a direction light reaching as
/// `far`), independent of any
/// technique's places: one ray in f64 at the middle of each of its shape's equal-area cells
/// (`lights::Shape::cells`, `side` squared of them), so where every surface stops a ray the answer is off the true
/// fraction only by the cells the shadow's outline crosses, within `lights::Shape::bound` per
/// straight edge of the outline crossing the shape (at 64 a side the disc 130 / 4096, the square
/// 127 / 4096).
#[allow(clippy::too_many_arguments)]
pub fn seen_fraction<I: Set, Q: RayQuery<I> + ?Sized, J: Set, B: RayQuery<J> + ?Sized, S: Passes, const N: usize>(
    query: &Q, panes: Option<&Panes<B, S>>, origin: [f32; 3], light: &Light, far: f32, across: bool, side: u32,
) -> [f64; N] {
    // Its places made only where there is more than one ray.
    let cells = if across && !narrow(light, origin) { lights::shape(light).cells(side) } else { vec![] };
    sampled(query, panes, origin, light, far, across, cells.into_iter())
}

/// Place `(x, y)` on a light's shape as the techniques draw it, in units of 1 / `sky::direct::HALF`.
pub fn drawn([x, y]: [i32; 2]) -> [f64; 2] {
    [x, y].map(|c| f64::from(c) / f64::from(direct::HALF))
}

/// The share of `light` seen from `origin`, in `N` numbers: the mean over rays up to it
/// (`lights::reach`, a direction light's `far`) towards the `places` on its shape of what goes along each, all where it meets nothing of `query` and else
/// nothing, or with `panes` what passes them ([`exactly`]); each ray's
/// direction in f64 ([`towards`]), the share in f64; no extent, or not `across`: one ray along d.
#[allow(clippy::too_many_arguments)]
pub fn sampled<I: Set, Q: RayQuery<I> + ?Sized, J: Set, B: RayQuery<J> + ?Sized, S: Passes, const N: usize>(
    query: &Q, panes: Option<&Panes<B, S>>, origin: [f32; 3], light: &Light, far: f32, across: bool, places: impl Iterator<Item = [f64; 2]>,
) -> [f64; N] {
    // No ray goes towards an ambient light: nothing stops it.
    if !light.placed() {
        return [1.0; N];
    }
    let reach = lights::reach(light, origin, far);
    let along = |dir| exactly(query, panes, &Ray { origin, dir }, reach, light_share::exactly::<N>);
    if !across || narrow(light, origin) {
        return along(lights::toward(light, origin));
    }
    let (mut sum, mut rays) = ([0.0; N], 0u32);
    for [x, y] in places {
        let share = along(towards(light, origin, x, y));
        (0..N).for_each(|k| sum[k] += share[k]);
        rays += 1;
    }
    sum.map(|s| s / f64::from(rays))
}

#[cfg(test)]
#[path = "tests/exact.rs"]
mod tests;
