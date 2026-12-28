//! How open the sky is by a few occlusion rays: the share of them meeting nothing. The rays: the
//! `occlusion_rays` that [`directions::occlusion`] gives, up to four of them the cube's diagonals
//! turned to the surface's side, of more a set spread by the cosine about its orientation, reaching
//! as far as the knob `reach` says (in units of the diagonal); a surface with no orientation is
//! unoccluded. With the feature `transparency` each ray goes on through the surfaces it meets that
//! let light through, up to `layers` of them (a knob), as one towards a light does
//! (`ray_query::panes`), bringing the product of the shares they let through, each the mean of its
//! colours (their material's number, refined by its texture with textures); the mean over the rays.

use crate::edges::{
    field,
    light_share,
    ray_query::{Exiting, Finds, Plain, panes::{self, layers, layers_knob}},
    sky_openness::{self, Openness},
    the_world::{lighting::sky::knobs, materials::{self, Kept, pictures, transmission}},
};
use crate::directions;
use crate::featured::TRANSPARENCY;
use crate::nodes::sky_opennesses::{self, Around, In, Out};
use mr_core::{Node, Ray};

const WGSL: &str = concat!(
    field::map::quotient_wgsl!(),
    directions::occlusion_wgsl!(),
    "$with transparency
",
    transmission::let_through_wgsl!(),
    panes::passing_wgsl!(),
    "$else
",
    materials::unread_wgsl!("A texture refines what a surface lets through: here nothing."),
    "$end
fn $self.openness.open(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> f32 {
    if (all(n == vec3<f32>(0.0))) { return 1.0; }
    let rays = clamp(u32($knob.occlusion_rays), 1u, 8u);
$with transparency
    var open = 0.0;
    for (var i = 0u; i < rays; i++) { open += $self.passing(Ray(p, $self.occlusion(rays, i, n)), $knob.reach); }
    return $self.divide(open, f32(rays));
$else
    var free = 0u;
    for (var i = 0u; i < rays; i++) {
        let q = $query.cast(Ray(p, $self.occlusion(rays, i, n)), 0.0, $knob.reach);
        if (q.material == 0u) { free += 1u; }
    }
    return $self.quotient(i32(free), i32(rays));
$end
}
"
);

/// The node: its occlusion rays, how far each goes, the most surfaces met along one and
/// whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    rays: u32,
    reach: f32,
    layers: u32,
    /// How pictures refine what surfaces let through, and whether these let any through.
    pictures: Option<bool>,
    transparency: bool,
}

/// Its openness, asked at any point, by so many rays, each going so far through so many surfaces.
pub struct Few<Q>(Around<Q>, u32, f32, u32);

impl<Q: Finds> Openness for Few<Q> {
    #[inline]
    fn open(&self, p: [f32; 3], n: [f32; 3], _: [u32; 2]) -> f32 {
        if n == [0.0; 3] {
            return 1.0;
        }
        let Few(around, rays, reach, layers) = self;
        let ray = |i| Ray { origin: p, dir: directions::occlusion(*rays, i, n) };
        let [open] = panes::seen::<Plain, Q, Exiting, Q, _, 1>(&around.query, around.panes(*layers).as_ref(), *reach, *rays, ray, light_share::numbers);
        open
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its openness: the light surfaces let through and the pictures refining it are given only
    /// with transparency and textures.
    #[function(gives = Out::openness)]
    #[inline]
    pub fn openness<Q: Finds>(&self, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Few<Q> {
        Few(Around::of(query, Kept::asked(pictures, self.pictures), transmission.filter(|_| self.transparency)), self.rays, self.reach, self.layers)
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: sky_opennesses::ports(),
        outputs: vec![sky_openness::port(Out::openness)],
        knobs: vec![knobs::occlusion_rays::occlusion_rays(4.0), knobs::occlusion_rays::reach(2.0), layers_knob(8.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                rays: (k.get("occlusion_rays") as u32).clamp(1, 8),
                reach: k.get("reach") as f32,
                layers: layers(k),
                pictures: materials::refining(k),
                transparency: k.with(TRANSPARENCY.name),
            })
        }))
    }))
}
