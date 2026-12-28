//! A probe of what media do to the light, for the checks of nodes: one stretch per pixel along
//! the camera's ray for it, starting at the eye one time in four and else up to `range` from it, up
//! to `range` long, one in eight of no length and one in eight of a length below 0; of one of the
//! first `media` media of the world's list, drawn alike. Each number is drawn without rounding
//! (`crate::random::exact`); `seed` chooses them.
use crate::edges::{
    camera::{self, Camera},
    camera_data,
    field,
    medium_stretch::{self, Sample, Stretches},
};
use crate::random::{exact, hash};
use crate::setting;
use crate::nodes::stretch_samples::{In, Out};
use mr_core::{Node, InputRole};

const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    crate::random::exact_wgsl!(),
    "fn $self.samples(px: vec2<u32>, screen: vec2<u32>) -> StretchSample {
    let i = 4u * (px.y * screen.x + px.x);
    let s = $self.hash(u32($knob.seed));
    let range = max(u32($knob.range), 1u);
    let pick = $self.hash(s ^ (i + 2u));
    var start = abs($self.exact($self.hash(s ^ i), range));
    if (pick % 4u == 0u) { start = 0.0; }
    var length = abs($self.exact($self.hash(s ^ (i + 1u)), range));
    if (pick / 4u % 8u == 0u) { length = 0.0; }
    if (pick / 4u % 8u == 1u) { length = -length; }
    let m = $stretch.seen($camera.ray(px, screen), start, length, $self.hash(s ^ (i + 3u)) % max(u32($knob.media), 1u), px);
    return StretchSample(m.kept.x, m.kept.y, m.kept.z, m.added.x, m.added.y, m.added.z);
}
"
);

pub struct NodeInstance {
    seed: u32,
    range: u32,
    media: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The sample at each pixel.
    #[function(gives = Out::samples)]
    #[inline]
    pub fn samples(&self, extent: [u32; 2], stretch: impl Stretches, camera: impl Camera) -> impl Fn([u32; 2]) -> Sample {
        move |px| {
            let i = 4 * (px[1] * extent[0] + px[0]);
            let r = |k: u32| hash(hash(self.seed) ^ (i + k));
            let pick = r(2);
            let from = if pick.is_multiple_of(4) { 0.0 } else { exact(r(0), self.range).abs() };
            let length = exact(r(1), self.range).abs();
            let length = match pick / 4 % 8 {
                0 => 0.0,
                1 => -length,
                _ => length,
            };
            Sample(stretch.seen(&camera.ray(px, extent), from, length, (r(3) % self.media) as usize, px))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![medium_stretch::port(In::stretch), camera_data::port(In::view), camera::port(In::camera)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![
            setting::seed(1.0, "which stretches and media"),
            setting::size("range", 32.0, (1.0, 65536.0), "stretches start within this distance of the eye and are at most this long"),
            setting::size("media", 5.0, (1.0, 64.0), "how many of the world's media are asked of, from the first"),
        ],
        code: vec![("wgsl", WGSL)],
        probes: Some(0),
        ..Node::new(mr_core::instance_maker(|k| {
            let number = |name| (k.get(name) as u32).max(1);
            Box::new(NodeInstance { seed: k.get("seed") as u32, range: number("range"), media: number("media") })
        }))
    })
}
