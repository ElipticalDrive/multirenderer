//! A probe of shares of lights for the checks of nodes: one point per pixel, drawn within
//! `range` cells each side of the origin without rounding (`crate::random::exact`), and one of the
//! first `lights` lights of the world's list; the share the pixel is answered there, and with the
//! feature `coloured_shadows` that of each colour. `seed` chooses points and lights.
use crate::edges::{
    camera_data,
    field,
    light_share::{self, COLOUR, Sample, Shares},
};
use crate::featured::COLOURED_SHADOWS;
use crate::random::{exact, hash};
use crate::setting;
use crate::nodes::share_samples::{In, Out};
use mr_core::{InputRole, Node};

const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    crate::random::exact_wgsl!(),
    "fn $self.samples(px: vec2<u32>, screen: vec2<u32>) -> ShareSample {
    let i = 4u * (px.y * screen.x + px.x);
    let s = $self.hash(u32($knob.seed));
    let r = max(u32($knob.range), 1u);
    let p = vec3<f32>($self.exact($self.hash(s ^ i), r), $self.exact($self.hash(s ^ (i + 1u)), r), $self.exact($self.hash(s ^ (i + 2u)), r));
    let share = $share.share(p, $self.hash(s ^ (i + 3u)) % max(u32($knob.lights), 1u), px);
$holds share.colour
    return ShareSample(share.x, share.y, share.z, share.w);
$else
    return ShareSample(share, 0.0, 0.0, 0.0);
$end
}
"
);

pub struct NodeInstance {
    seed: u32,
    range: u32,
    lights: u32,
    /// Whether its share holds the colours'.
    coloured: bool,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The sample at each pixel.
    #[function(gives = Out::samples)]
    #[inline]
    pub fn samples(&self, extent: [u32; 2], share: impl Shares) -> impl Fn([u32; 2]) -> Sample {
        move |px| {
            let i = 4 * (px[1] * extent[0] + px[0]);
            let r = |k: u32| hash(hash(self.seed) ^ (i + k));
            let (p, which) = ([0, 1, 2].map(|a| exact(r(a), self.range)), (r(3) % self.lights) as usize);
            let [one] = share.share(p, which, px);
            Sample { one, colours: if self.coloured { share.share(p, which, px) } else { [0.0; 3] } }
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: vec![light_share::port(In::share).reads_with(COLOUR, COLOURED_SHADOWS), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![
            setting::seed(1.0, "which points and lights"),
            setting::size("range", 12.0, (1.0, 65536.0), "points are drawn within this many cells of the origin"),
            setting::size("lights", 4.0, (1.0, 64.0), "how many of the world's lights are asked of, from the first"),
        ],
        code: vec![("wgsl", WGSL)],
        probes: Some(0),
        ..Node::new(mr_core::instance_maker(|k| {
            let number = |name| (k.get(name) as u32).max(1);
            Box::new(NodeInstance { seed: k.get("seed") as u32, range: number("range"), lights: number("lights"), coloured: k.holds(In::share, COLOUR) })
        }))
    }))
}
