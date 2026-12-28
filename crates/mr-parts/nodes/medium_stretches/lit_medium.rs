//! What the world's media do to the light over a stretch of a ray, lit by the world's lights (node
//! type `medium_stretches`, subtype `scattering` `seen_through`, light shafts): of the medium asked, per
//! colour channel, tau(t, l) its optical depth over the stretch from t of length l
//! (`Medium::depth`, the world's description's: density l where it is even, whatever shape it has),
//! over the stretch from a of length S of the light it keeps exp(-tau(a, S)), and adds, per light
//! counting there, its strength (at the stretch's middle) times the medium's scattering share times
//! its s (of the medium it reads only the extinction, its thinning with height and the scattering
//! share), all summed by `crate::mean::Exact`. A light's s is its in-scattered share: the stretch
//! cut in `steps` equal parts, part i (from the eye) from t_i = a + S i / steps on, its share
//! e_i q_i of 1 - exp(-tau(a, S)), e_i = exp(-tau(a, S (i / steps))) and q_i =
//! `materials::seen_through::share`(tau(t_i, S / steps)), what the part takes away, without
//! cancellation;
//! s the sum (`crate::mean::Exact`) over the parts, each times the share of the light seen from its
//! middle, the ray at a + S ((i + 1/2) / steps) (`sky::direct::at`): asked of the node giving the
//! shares (one number, or per colour with the feature `coloured_shadows`), so any technique for
//! shadows goes with it. The parts' shares telescope: where every part sees the whole light s is
//! 1 - exp(-tau(a, S)) up to rounding, the medium's closed form with the light scattered in. Without
//! the feature `lighting` it adds nothing: the lights and their shares are then no inputs.
//! Rounding: each share within a few steps of its value whatever the density (no difference of
//! near values), but the argument of each exponential is rounded, so the light seen through a
//! stretch keeps within 3 steps of the same sum in f64 below optical depth tau 1, 4 below 4,
//! beyond up to 3/2 tau (`BOUND`, asserted by its unit test); on a GPU its `exp` is not correctly
//! rounded (and its division not), a few steps more, and 2^17 where next to nothing is kept (below
//! about 1e-36, an optical depth past 80).
#[cfg(test)]
#[path = "tests/lit_medium.rs"]
mod tests;

use crate::edges::the_world::lighting::sky::knobs::lit_steps;
use std::sync::Arc;

use crate::edges::{
    faintest_light::FaintestLight,
    light_share::{self, Shares},
    medium_stretch::{Seen, Stretches},
    the_world::lighting::lights,
    the_world::materials::{media, pictures},
};
use crate::featured::{COLOURED_SHADOWS, LIGHTING, LIGHT_TEXTURES};
use crate::nodes::medium_stretches::{self, In, Out};
use mr_core::{Node, Ray};

/// The steps (f32s in between) the scalar march keeps within of its own sum in f64, by the
/// optical depth density S: 4 below 1, 5 below 4, beyond 3/2 density S and 1 (the argument of
/// each exponential rounded up to three times, each time off by half a step of it, so its value by
/// up to 3/2 density S steps where the farthest parts make the pixel).
#[cfg(test)]
const BOUND: fn(f64) -> u32 = |depth| if depth < 1.0 { 4 } else if depth < 4.0 { 5 } else { (1.5 * depth).ceil() as u32 + 1 };

const WGSL: &str = concat!(
    media::depth_wgsl!(),
    "
$with lighting
",
    lights::sum_wgsl!("lights", ", px: vec2<u32>, me: Medium, r: Ray, a: f32, span: f32", ", px, me, r, a, span"),
    "
$holds share.colour
fn $self.seen(px: vec2<u32>, p: vec3<f32>, which: u32) -> vec3<f32> { return $share.share(p, which, px).yzw; }
$else
fn $self.seen(px: vec2<u32>, p: vec3<f32>, which: u32) -> vec3<f32> { return vec3<f32>($share.share(p, which, px)); }
$end

// The shares of the parts of the stretch, each times the share of the light its middle sees.
fn $self.share(which: u32, li: Light, p: vec3<f32>, px: vec2<u32>, me: Medium, r: Ray, a: f32, span: f32) -> vec3<f32> {
    let count = clamp(u32($knob.steps), 1u, 32u);
    let n = f32(count);
    var sr: array<i32, 21>;
    var sg: array<i32, 21>;
    var sb: array<i32, 21>;
    for (var i = 0u; i < count; i++) {
        let q = r.origin + r.dir * (a + span * ((f32(i) + 0.5) / n));
        let seen = $self.seen(px, q, which);
        if (any(seen != vec3<f32>(0.0))) {
            let part = $self.media_depth(me, r, a + span * (f32(i) / n), span / n);
            let taken = vec3<f32>(lights_share(part.x), lights_share(part.y), lights_share(part.z));
            let e = exp(-$self.media_depth(me, r, a, span * (f32(i) / n))) * taken * seen;
            $self.exact_add(&sr, e.x, 1);
            $self.exact_add(&sg, e.y, 1);
            $self.exact_add(&sb, e.z, 1);
        }
    }
    return vec3<f32>($self.exact_sum(&sr), $self.exact_sum(&sg), $self.exact_sum(&sb));
}
$end

fn $self.stretch.seen(ray: Ray, start: f32, length: f32, which: u32, px: vec2<u32>) -> MediumSeen {",
    medium_stretches::found_wgsl!(),
    "    let kept = exp(-$self.media_depth(me, ray, start, length));
$with lighting
    let scattering = vec3<f32>(me.scattering_r, me.scattering_g, me.scattering_b);
    let middle = ray.origin + ray.dir * (start + length * 0.5);
    return MediumSeen(kept, $self.light_sum(middle, vec3<f32>(0.0), scattering, px, me, ray, start, length));
$else
    return MediumSeen(kept, vec3<f32>(0.0));
$end
}
"
);

/// The node: the parts of a stretch and whether the shares of a light are asked per colour, media
/// are lit and lights shine through textures.
pub struct NodeInstance {
    steps: u32,
    coloured: bool,
    lighting: bool,
    textures: bool,
}

/// Its media lit by the world's lights, how strong one counts and the shares seen of them (only
/// with lighting), asked over any stretch.
pub struct Marched<L> {
    media: media::Value,
    lit: Option<(lights::Kept, f32, L)>,
    steps: u32,
    coloured: bool,
}

impl<L: Shares> Stretches for Marched<L> {
    #[inline]
    fn seen(&self, ray: &Ray, from: f32, length: f32, which: usize, px: [u32; 2]) -> Seen {
        let Some(m) = medium_stretches::found(&self.media, which, length) else { return Seen::CLEAR };
        let Some((ls, faintest, share)) = &self.lit else { return medium_stretches::unlit(m, ray, from, length) };
        medium_stretches::through(m, ray, from, length, self.steps, ls.lit(), *faintest, |light, _, p| {
            light_share::per_colour(share, self.coloured, p, light, px)
        })
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its media: the lights, how faint one counts and their shares are given only with lighting,
    /// the textures they shine through only with light textures too.
    #[function(gives = Out::stretch)]
    #[inline]
    pub fn stretch<L: Shares>(
        &self, media: &media::Value, lights: Option<&lights::Value>, faintest: Option<impl FaintestLight>, light_textures: Option<&pictures::Value>, share: Option<L>,
    ) -> Marched<L> {
        let textures = light_textures.filter(|_| self.textures);
        let lit = lights.filter(|_| self.lighting).zip(faintest).zip(share).map(|((ls, f), share)| (lights::Kept::of(ls, textures), lights::faintest(f.stops()), share));
        Marched { media: Arc::clone(media), lit, steps: self.steps, coloured: self.coloured }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: medium_stretches::ports_lit(),
        outputs: vec![medium_stretches::stretch().carries(In::share)],
        knobs: vec![lit_steps::steps(8.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                steps: medium_stretches::steps(k),
                coloured: k.with(COLOURED_SHADOWS.name),
                lighting: k.with(LIGHTING.name),
                textures: k.with(LIGHT_TEXTURES.name),
            })
        }))
    }))
}
