//! Rays towards a light going on through surfaces letting light through (`ray_query::panes`): the
//! share of a light seen by one or by several across it ([`seen`], [`across`]), for every technique
//! casting rays towards the lights; and the same in WGSL, where every surface stops a ray
//! ([`seen_wgsl!`]).
use crate::edges::{
    light_share,
    ray_query::{RayQuery, Set, panes::{self, Panes, Passes}},
    the_world::lighting::{lights::{self, Light}, sky::direct},
};
use mr_core::Ray;

/// The share of `light` seen from `origin`, in `N` numbers ([`light_share::numbers`]): the mean over
/// `rays` rays, ray `i` along `dir(i)` up to the light ([`lights::reach`], a direction light's
/// `far`), of what goes along each (`ray_query::panes::seen`: without `panes` every surface stops
/// it); the whole of an ambient light, which no ray goes towards.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn seen<I: Set, Q: RayQuery<I> + ?Sized, J: Set, B: RayQuery<J> + ?Sized, S: Passes, const N: usize>(
    query: &Q, panes: Option<&Panes<B, S>>, origin: [f32; 3], light: &Light, far: f32, rays: u32, dir: impl Fn(u32) -> [f32; 3],
) -> [f32; N] {
    if !light.placed() {
        return [1.0; N];
    }
    panes::seen(query, panes, lights::reach(light, origin, far), rays, |i| Ray { origin, dir: dir(i) }, light_share::numbers)
}

/// The share of `light` seen from `origin`, `d` the direction towards it, at pixel `px` ([`seen`]):
/// by `rays` rays across its extent where `across` (made with the feature `extent`), ray i along
/// d + x u + y v, (u, v) its `lights::extent` and (x, y) the pixel's place i on its shape
/// (`lights::Shape::place` over 2048), each step an f32 one; else, or of no extent, by one ray
/// along `d`. By a query of hits holding `I`, through `panes` where given.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn across<I: Set, Q: RayQuery<I> + ?Sized, J: Set, B: RayQuery<J> + ?Sized, S: Passes, const N: usize>(
    query: &Q, panes: Option<&Panes<B, S>>, origin: [f32; 3], light: &Light, far: f32, d: [f32; 3], px: [u32; 2], rays: u32, across: bool,
) -> [f32; N] {
    let one = || seen(query, panes, origin, light, far, 1, |_| d);
    if !across {
        return one();
    }
    let (u, v) = lights::extent(light, origin);
    if u.iter().chain(&v).all(|&c| c == 0.0) {
        return one();
    }
    seen(query, panes, origin, light, far, rays, |i| {
        let [a, b] = lights::shape(light).place(px, i);
        let (x, y) = (a as f32 * (1.0 / direct::HALF as f32), b as f32 * (1.0 / direct::HALF as f32));
        [0, 1, 2].map(|k| d[k] + (x * u[k] + y * v[k]))
    })
}

/// [`across`] in WGSL, every surface stopping a ray, so one number:
/// `fn $self.seen(px: vec2<u32>, origin: vec3<f32>, l: Light, d: vec3<f32>) -> f32`, for a node
/// with the knob `rays`, the feature `extent` and the inputs `query` and `light_reach`, holding
/// `hash_wgsl!`,
/// `place_wgsl!` and `quotient_wgsl!`.
macro_rules! seen_wgsl {
    () => {
        "
// A light of no extent: one ray along d, by the loop casting across the others.
// Made without the feature extent: the same, every light of no extent.
fn $self.seen(px: vec2<u32>, origin: vec3<f32>, l: Light, d: vec3<f32>) -> f32 {
    if (!light_placed(l)) { return 1.0; }
    let e = light_extent(l, origin);
    let u = e[0];
    let v = e[1];
$with extent
    let none = all(u == vec3<f32>(0.0)) && all(v == vec3<f32>(0.0));
$else
    let none = true;
$end
    let reach = light_reach(l, origin, $light_reach.far());
    let rays = select(clamp(u32($knob.rays), 1u, 16u), 1u, none);
    var free = 0;
    for (var i = 0u; i < rays; i++) {
        let p = $self.place(px, i, light_shape(l));
        let x = f32(p.x) * (1.0 / 2048.0);
        let y = f32(p.y) * (1.0 / 2048.0);
        let dir = select(d + (x * u + y * v), d, none);
        let q = $query.cast(Ray(origin, dir), 0.0, reach);
        if (q.material == 0u) { free += 1; }
    }
    return $self.quotient(free, i32(rays));
}
"
    };
}
pub(crate) use seen_wgsl;

#[cfg(test)]
#[path = "tests/panes.rs"]
mod tests;
