//! A probe of the colours of surfaces for the checks of nodes: one meeting of a ray and a surface per
//! pixel ([`met`]), and the colour the pixel is answered there. `seed` chooses the meetings.
use crate::cone::Cone;
use crate::edges::{
    arriving_light::Sample,
    camera_data, field,
    surface_colour::{self, Surface},
};
use crate::nodes::surface_samples::{In, Out};
use crate::random::{exact, hash};
use crate::setting;
use crate::spot::{InPicture, Spot, Strides};
use mr_core::{InputRole, Node};

/// Meeting `i` of seed `seed`: of one of the materials 1 to `materials`, on a drawn side of a cell, one
/// in eight looking nowhere, at a drawn place on it, 1 to 17 away along a ray towards that side; half
/// of the rays wider with the distance, by up to 1/64; one meeting in four stating its own place in the
/// texture map, up to one past the picture's ends, in one of the first four textures or in none.
#[inline]
fn met(i: u32, seed: u32, materials: u32) -> Spot {
    let s = hash(seed);
    let r = |k: u32| hash(s ^ (16 * i + k));
    let drawn = |k: u32| exact(r(k), 1);
    let (kind, looks) = (r(1), r(2));
    let (a, below) = ((looks % 3) as usize, looks / 3 % 2 == 1);
    let mut dir = [drawn(3), drawn(4), drawn(5)];
    let mut n = [0.0; 3];
    if !(looks / 6).is_multiple_of(8) {
        n[a] = if below { -1.0 } else { 1.0 };
        dir[a] = -n[a] * (0.5 + 0.5 * dir[a].abs());
    }
    let wide = if kind & 1 == 1 { drawn(6).abs() * 0.015625 } else { 0.0 };
    let mapped = kind / 2 % 4 == 0;
    let stated = |at: [f32; 2]| if mapped { at } else { [0.0; 2] };
    Spot {
        material: (1 + r(0) % materials) as u16,
        side: crate::side::side(n),
        place: [drawn(7).abs(), drawn(8).abs()],
        t: 1.0 + drawn(9).abs() * 16.0,
        dir,
        n,
        cone: Cone { width: 0.0, spread: wide },
        mapped: InPicture { picture: if mapped { 1 + kind / 8 % 5 } else { 0 }, at: stated([0.5 + 1.5 * drawn(10), 0.5 + 1.5 * drawn(11)]) },
        stretch: stated([1.0, 0.5]),
        steps: Strides { along: stated([0.75, 0.25]), across: stated([-0.25, 0.75]) },
    }
}

/// [`met`], and the sample there.
const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    crate::random::exact_wgsl!(),
    "fn $self.samples(px: vec2<u32>, screen: vec2<u32>) -> ColourSample {
    let s = $self.hash(u32($knob.seed)) ^ (16u * (px.y * screen.x + px.x));
    let kind = $self.hash(s ^ 1u);
    let looks = $self.hash(s ^ 2u);
    var at = Spot();
    at.dir = vec3<f32>($self.drawn(s ^ 3u), $self.drawn(s ^ 4u), $self.drawn(s ^ 5u));
    if ((looks / 6u) % 8u != 0u) {
        let a = looks % 3u;
        at.n[a] = select(1.0, -1.0, (looks / 3u) % 2u == 1u);
        at.dir[a] = -at.n[a] * (0.5 + 0.5 * abs(at.dir[a]));
    }
    at.material = 1u + $self.hash(s) % max(u32($knob.materials), 1u);
    at.side = ray_query_side(at.n);
    at.place = abs(vec2<f32>($self.drawn(s ^ 7u), $self.drawn(s ^ 8u)));
    at.t = 1.0 + abs($self.drawn(s ^ 9u)) * 16.0;
    if ((kind & 1u) == 1u) { at.cone = vec2<f32>(0.0, abs($self.drawn(s ^ 6u)) * 0.015625); }
    if ((kind / 2u) % 4u == 0u) {
        at.picture = 1u + (kind / 8u) % 5u;
        at.at = vec2<f32>(0.5 + 1.5 * $self.drawn(s ^ 10u), 0.5 + 1.5 * $self.drawn(s ^ 11u));
        at.stretch = vec2<f32>(1.0, 0.5);
        at.steps = vec4<f32>(0.75, 0.25, -0.25, 0.75);
    }
    let c = $surface.colour(at);
    return ColourSample(c.x, c.y, c.z);
}
fn $self.drawn(w: u32) -> f32 { return $self.exact($self.hash(w), 1u); }
"
);

pub struct NodeInstance {
    seed: u32,
    materials: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The sample at each pixel.
    #[function(gives = Out::samples)]
    #[inline]
    pub fn samples(&self, extent: [u32; 2], surface: impl Surface) -> impl Fn([u32; 2]) -> Sample {
        move |px| Sample(surface.colour(&met(px[1] * extent[0] + px[0], self.seed, self.materials)))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![surface_colour::port(In::surface), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![setting::seed(1.0, "which meetings"), setting::size("materials", 8.0, (1.0, 65535.0), "how many materials the surfaces are of")],
        code: vec![("wgsl", WGSL)],
        probes: Some(0),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, materials: (k.get("materials") as u32).clamp(1, 65535) })),
        )
    })
}
