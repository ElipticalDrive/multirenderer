//! The share of a light by rays cast where it is asked: `rays` of them towards the light
//! (`lights::reach`, in units of their direction), ray i along d + x u + y v, d the light's
//! direction, (u, v) its `lights::extent` (a direction light's disc of its angular size, an
//! area's edges), (x, y) the pixel's place i on the light's shape (`lights::Shape::place`, divided
//! by 2048), each step an f32 one; the share k / rays of those meeting nothing correctly rounded
//! (in WGSL by `field::map::quotient_wgsl!`). A light of no extent (angular size 0, a point), or
//! made without the feature `extent` (its lights read `lights::across`): one ray along d. With the
//! feature `transparency` (scalar only; its WGSL lacks it) each ray goes on through the surfaces it
//! meets, up to `layers` of them (a knob), bringing the product of the shares they let through
//! (their material's number, refined by its texture with textures, `materials::transmission`),
//! exactly summed over the rays (`light_shares::panes`): followed as one number, or per colour where
//! its reader asks (the feature `coloured_shadows`), by one cast. Without it every surface stops a
//! ray, for every colour alike.
use crate::edges::{
    field,
    light_share::{self, Shares},
    ray_query::{Exiting, Finds, Plain, panes::{layers, layers_knob}},
    the_world::{
        lighting::{lights, sky},
        materials::{self, Kept, pictures, transmission},
    },
};
use crate::featured::{EXTENT, TRANSPARENCY};
use crate::nodes::light_shares::{self, Around, In, Out, panes};
use mr_core::Node;

/// The most rays per point and light.
const MOST: u32 = 16;

const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    sky::direct::place_wgsl!(),
    field::map::quotient_wgsl!(),
    light_shares::seen_wgsl!(),
    "
fn $self.share.share(p: vec3<f32>, which: u32, px: vec2<u32>) -> $type.share {
    if (which >= $count.lights) { return $type.share(0.0); }
    let l = $any.lights(which);
    let s = $self.seen(px, p, l, light_toward(l, p));
",
    materials::unread_wgsl!("A texture refines what a surface lets through: here nothing."),
    "$with coloured_shadows
    // Every surface stops every colour alike.
    return $type.share(s);
$else
    return s;
$end
}
"
);

/// The node: its rays per point and light, the most surfaces met along one, whether they are cast
/// across a light's extent and whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    rays: u32,
    layers: u32,
    /// How far a light with a direction alone reaches.
    far: f32,
    across: bool,
    /// How pictures refine what surfaces let through, and whether these let any through.
    pictures: Option<bool>,
    transparency: bool,
}

/// Its shares, asked at any point.
pub struct Cast<Q> {
    around: Around<Q>,
    rays: u32,
    across: bool,
}

impl<Q: Finds> Shares for Cast<Q> {
    #[inline]
    fn share<const N: usize>(&self, p: [f32; 3], which: usize, px: [u32; 2]) -> [f32; N] {
        let a = &self.around;
        let Some(light) = a.light(which) else { return [0.0; N] };
        panes::across::<Plain, Q, Exiting, Q, _, N>(&a.query, a.panes().as_ref(), p, &light, a.far, lights::toward(&light, p), px, self.rays, self.across)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its shares: the light surfaces let through and the pictures refining it are given only with
    /// transparency and textures.
    #[function(gives = Out::share)]
    #[inline]
    pub fn share<Q: Finds>(&self, lights: &lights::Value, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Cast<Q> {
        let around = Around::of(lights, query, self.far).through(Kept::asked(pictures, self.pictures), transmission.filter(|_| self.transparency), self.layers);
        Cast { around, rays: self.rays, across: self.across }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: light_shares::ports_through(),
        outputs: vec![light_share::port(Out::share).gives(light_share::COLOUR)],
        knobs: vec![sky::knobs::soft_shadows::rays(8.0), layers_knob(8.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                rays: (k.get("rays") as u32).clamp(1, MOST),
                layers: layers(k),
                far: lights::far(k),
                across: k.with(EXTENT.name),
                pictures: materials::refining(k),
                transparency: k.with(TRANSPARENCY.name),
            })
        }))
    }))
}
