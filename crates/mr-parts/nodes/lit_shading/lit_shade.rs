//! Shading with the world's lights, one surface as `sky::direct::lit` states it, each light's share
//! asked of the node giving them (`light_share::per_colour`: one number, or per colour with the feature
//! `coloured_shadows`) at the hit point, only where the light counts there and the face looks
//! towards it. With the feature `bounces` the material's colour times the light arriving there from
//! other surfaces is added, asked of the node giving it; else with the feature `occlusion` the sky's
//! light on the face is dimmed by how open the sky is there, asked of the node giving that. With the
//! feature `transparency` (scalar only; its WGSL lacks it): front to back
//! along the camera's ray (`lit_shading::through`), each surface met so shaded, weighted by the
//! share of light the surfaces before it let through and by the share it does not let through
//! itself (its material's number, refined by its texture with textures,
//! `materials::transmission`), the query asked again behind each, up to `layers` surfaces (a
//! knob). Without it, the first surface alone, and no query. With the feature
//! `media_between_surfaces` what lies behind the first surface is seen through the media between,
//! asked of the node saying what they do over a stretch; that changes nothing without transparency.
//! Without the feature `lighting` the material's colour as it is, black on a miss: the inputs of
//! light then do not exist.
use crate::edges::{
    arriving_light::{Arriving, Bounced},
    camera::Camera,
    camera_data,
    field::{self, Each},
    light_share::{self, Coloured, Shares},
    medium_stretch::{Between, Stretches},
    ray_query::{self, Behind, Hit, Orientation, RayQuery, Set, panes::{layers, layers_knob}},
    sky_openness::{Occluded, Openness},
    the_world::lighting::{lights, sky::{self, direct, Lighted, Lights}},
    the_world::materials::{self, pictures, transmission::{self, Transparent}},
};
use crate::image::Rgb;
use crate::nodes::lit_shading::{self, Asks, In, Inputs, Out};
use mr_core::{DynInstance, InputRole, Io, Members, Node, Ray};

/// The colour of hit `h`, met along `ray` at pixel `px`, lit as `asks` says; without it (lighting
/// off) the material's colour as it is, black on a miss.
#[allow(clippy::too_many_arguments)]
#[inline]
fn shade<S: Members, L: Shares + ?Sized, O: Openness + ?Sized, A: Arriving + ?Sized>(
    h: &Hit<S>, ray: &Ray, px: [u32; 2], list: &[materials::Material], faintest: f32, asks: Option<&Asks<L, O, A>>,
    pics: materials::Seen,
) -> Rgb {
    if h.material == 0 {
        return Rgb(asks.map_or([0.0; 3], |a| a.sky.sky));
    }
    let c = pics.surface(h, list);
    let Some(asks) = asks else { return Rgb(c) };
    let n = h.part::<Orientation>();
    let p = direct::point(direct::at(ray, h.t), n);
    // Bounced light brings what an open sky stands for: with it the sky's light is whole.
    let open = if asks.arriving.is_some() { 1.0 } else { asks.openness.map_or(1.0, |o| o.open(p, n, px)) };
    let own = direct::lit(c, n, asks.sky, open, asks.lights, p, faintest, |which, _, _| light_share::per_colour(asks.share, asks.coloured, p, which, px));
    let Some(arriving) = asks.arriving else { return own };
    let brought = arriving.arriving(p, n, px);
    Rgb([0, 1, 2].map(|k| own[k] + c[k] * brought[k]))
}

/// The same per pixel, in WGSL.
const WGSL: &str = concat!(
    materials::seen_wgsl!("hits"),
    sky::direct::shade_wgsl!("hits", "materials", "sky", "lights", "camera"),
    "
$with lighting
fn $self.open(px: vec2<u32>, origin: vec3<f32>, n: vec3<f32>) -> f32 {
$with bounces
    // Bounced light brings what an open sky stands for.
    return 1.0;
$else
$with occlusion
    return $openness.open(origin, n, px);
$else
    return 1.0;
$end
$end
}

fn $self.gathered(px: vec2<u32>, origin: vec3<f32>, n: vec3<f32>, c: vec3<f32>, own: vec3<f32>) -> Rgb {
$with bounces
    let brought = $arriving.arriving(origin, n, px);
    return Rgb(own.x + c.x * brought.x, own.y + c.y * brought.y, own.z + c.z * brought.z);
$else
    return Rgb(own.x, own.y, own.z);
$end
}

$with media_between_surfaces
// Without transparency nothing is seen behind the first surface: no media lie between.
$holds view.media
// Nor then does it matter whether there are any.
$end
$end

$holds share.colour
fn $self.seen(px: vec2<u32>, origin: vec3<f32>, which: u32, l: Light, d: vec3<f32>) -> vec3<f32> { return $share.share(origin, which, px).yzw; }
$else
fn $self.seen(px: vec2<u32>, origin: vec3<f32>, which: u32, l: Light, d: vec3<f32>) -> f32 { return $share.share(origin, which, px); }
$end
$end
"
);

/// The node: the most surfaces met along one ray, how far the camera's is followed, how strong a
/// light counts (`lights::faintest`), how far media between surfaces are gathered (where its view
/// asks for them) and the features it is made with.
pub struct NodeInstance {
    layers: u32,
    far: f32,
    faintest: f32,
    media: Option<f32>,
    features: mr_core::Chosen<holds::Features>,
}

#[mr_macros::functions(call = by_hand)]
impl NodeInstance {
    /// Each pixel's colour; generic over the camera, the functions asked of other nodes and the
    /// query, so each is compiled in where the build gives it as its provider's own value. The
    /// sky's light, the lights and their shares are given only with lighting, how open the sky is
    /// with occlusion too, the light arriving with bounces too, the query and the light let
    /// through only with transparency.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn colour<O: Members, I: Set, F: Members>(
        &self,
        extent: [u32; 2],
        hits: &(impl Each<Hit<O>> + ?Sized),
        materials: &materials::Value,
        sky: Option<&Lights>,
        lights: Option<&lights::Value>,
        light_textures: Option<&pictures::Value>,
        camera: &(impl Camera + ?Sized),
        share: Option<&(impl Shares + ?Sized)>,
        openness: Option<&(impl Openness + ?Sized)>,
        arriving: Option<&(impl Arriving + ?Sized)>,
        stretch: Option<&(impl Stretches + ?Sized)>,
        query: Option<&(impl RayQuery<I> + ?Sized)>,
        #[features] f: F,
        #[group] seen: materials::Seen,
        transmission: Option<&transmission::Value>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let hit = hits.own();
        move |px| {
            let panes = query.and_then(|q| lit_shading::panes(q, transmission, seen.textures(), self.layers));
            let asks = Asks::of(sky, lights, light_textures, share, f.holds::<Coloured>(), openness, arriving);
            let first: &Ray = &camera.ray(px, extent);
            let media = lit_shading::between(stretch, self.media, first, px);
            lit_shading::through(&hit(px), first, self.far, panes.as_ref(), media.as_ref(), |h| {
                shade(h, first, px, materials, self.faintest, asks.as_ref(), seen)
            })
        }
    }
}

/// [`NodeInstance::colour`] asked at one pixel, its hit `h`, for scalar code built together: one
/// function per holding of its hits and of the query it calls, so the build names the types
/// ([`holds`]), which name a function per index.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn colour<
    O: Members, I: Set, C: Camera + ?Sized, L: Shares + ?Sized, N: Openness + ?Sized, A: Arriving + ?Sized, M: Stretches + ?Sized,
    Q: RayQuery<I> + ?Sized, F: Members,
>(
    instance: &NodeInstance, px: [u32; 2], extent: [u32; 2], h: &Hit<O>, list: &materials::Value, l: Option<&Lights>, ls: Option<&lights::Value>,
    cast: Option<&pictures::Value>, cam: &C, share: Option<&L>, openness: Option<&N>, arriving: Option<&A>, stretch: Option<&M>, query: Option<&Q>,
    f: F, seen: materials::Seen, transmission: Option<&transmission::Value>,
) -> Rgb {
    instance.colour(extent, &field::own(h), list, l, ls, cast, cam, share, openness, arriving, stretch, query, f, seen, transmission)(px)
}
materials::seen_holdings!([ray_query::holdings] colour<C: Camera, L: Shares, N: Openness, A: Arriving, M: Stretches, Q: RayQuery<I>>(instance: &NodeInstance, px: [u32; 2], extent: [u32; 2],
    h: &Hit<O>, list: &materials::Value, l: Option<&Lights>, ls: Option<&lights::Value>, cast: Option<&pictures::Value>, cam: &C, share: Option<&L>,
    openness: Option<&N>, arriving: Option<&A>, stretch: Option<&M>, query: Option<&Q>) -> Rgb;
    []; [lighting: Lighted, occlusion: Occluded, bounces: Bounced, coloured_shadows: Coloured, light_textures: lights::Cast, transparency: Transparent => ref transmission: &transmission::Value,
    media_between_surfaces: Between]);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        lit_shading::run(io, self.features, |px, h, ray, i: &Inputs| {
            let media = i.media(self.media, ray, px);
            lit_shading::through::<_, Behind, _, _, _>(h, ray, self.far, i.panes(self.layers).as_ref(), media.as_ref(), |h| {
                shade(h, ray, px, i.list, self.faintest, i.asks.as_ref(), i.seen)
            })
        });
    }
}

pub fn node() -> Node {
    let node = Node {
        inputs: lit_shading::ports(),
        outputs: vec![lit_shading::colour().sized(In::view.extent(&camera_data::PIXELS))],
        own: lit_shading::own(),
        knobs: vec![layers_knob(8.0)],
        code: vec![
            ("wgsl", WGSL),
            ("scalar", materials::seen_code!([ray_query::holdings_code] ("colour", "hits", "query"); []; [lighting, occlusion, bounces, coloured_shadows, light_textures, transparency, media_between_surfaces])),
        ],
        cases: mr_core::Cases { keeps: crate::edges::camera::AS_ROUNDED.to_vec(), ..Default::default() },
        // Rounding: exact on the CPU without transparency; with it its front-to-back sums in f32
        // differ from the reference's back-to-front ones in f64, a rounding more with each surface
        // and stretch summed, and one more where a light has a texture, whose texel its strength is
        // multiplied by: by up to 5 steps, 4 without the lights' textures.
        // On a GPU the hit point rounds otherwise (the camera's ray and the query's t by another
        // formula), which a point light's inverse-square term amplifies: 107 steps seen on llvmpipe,
        // 90 on NVIDIA; without bounces, the side's light dimmed by how open the sky is instead, 172
        // and 105. Where the camera's ray meets an edge of cells exactly, the point lies in the plane
        // two cells share, so do rays from it towards some lights, and which cells those meet is
        // no matter of rounding: no bound holds there.
        loss: mr_core::Loss::RoundingAt(
            &[("cpu", 5), ("gpu", 107)],
            &[
                (mr_core::Departs::Without("transparency"), &[("cpu", 0), ("gpu", 107)]),
                (mr_core::Departs::Without("bounces"), &[("cpu", 4), ("gpu", 172)]),
                (mr_core::Departs::Without("light_textures"), &[("cpu", 4), ("gpu", 107)]),
                (mr_core::Departs::Knob("layers", 1.0), &[("cpu", 1), ("gpu", 107)]),
                (mr_core::Departs::Knob("layers", 64.0), &[("cpu", 5), ("gpu", 107)]),
            ],
        ),
        ..Node::new(mr_core::instance_maker(|k| {
            let features = mr_core::made_with::<holds::Features>(k);
            Box::new(NodeInstance { layers: layers(k), far: lit_shading::far(k, features), faintest: lights::faintest(k), media: lit_shading::media(k, features), features })
        }))
    };
    // Its scalar code is named above, per holding and per index: its function alone is added,
    // and built as one written per index.
    let mut node = node.formed(NodeInstance::forms(), "scalar", None);
    node.functions.iter_mut().for_each(|f| f.formed = None);
    crate::featured::by_view(node)
}
