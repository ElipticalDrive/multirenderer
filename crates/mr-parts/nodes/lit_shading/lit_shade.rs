//! The strategy of shading alone, each step an f32 one: the sky where the camera's ray meets nothing;
//! of a surface its colour times the light on it, `side * open + direct + arriving`, each asked of the
//! node instance connected for it at the hit point; nothing asked for light without the feature
//! `lighting`. With the feature `transparency` (scalar only; its WGSL lacks it): front to back along
//! the camera's ray (`lit_shading::through`), each surface met so shaded, weighted by the share of
//! light the surfaces before it let through and by the share it does not let through itself (its
//! material's number, refined by its texture with textures, `materials::transmission`), the query
//! asked again behind each, up to `layers` surfaces (a knob). Without it, the first surface alone,
//! and no query. With the feature `media_between_surfaces` what lies behind the first surface is seen
//! through the media between, asked of the node saying what they do over a stretch; that changes
//! nothing without transparency.
use crate::edges::{
    arriving_light::Arriving,
    camera::Camera,
    camera_data,
    direct_light::Direct,
    field::Each,
    media_reach::MediaReach,
    medium_stretch::Stretches,
    ray_query::{self, Behind, Finds, Full, Hit, Orientation, panes::{layers, layers_knob}},
    side_light::Side,
    sky_openness::Openness,
    surface_colour::Surface,
    the_world::{lighting::sky::{Lights, direct::{at, point}}, materials::{Seen, pictures, transmission}},
    view_reach::ViewReach,
};
use crate::featured::{FRACTIONAL_COORDINATES, TEXTURES};
use crate::image::Rgb;
use crate::nodes::lit_shading::{self, In, Out};
use crate::spot::Spot;
use mr_core::{InputRole, Members, Node, Ray};

const WGSL: &str = concat!(
    ray_query::spot_wgsl!("hits"),
    "
fn $self.colour(px: vec2<u32>, screen: vec2<u32>, h: $type.hits) -> Rgb {
$with lighting
    if (h.material == 0u) {
        let l = $any.sky(0u);
        return Rgb(l.r, l.g, l.b);
    }
$else
    if (h.material == 0u) { return Rgb(0.0, 0.0, 0.0); }
$end
    let c = $surface.colour($self.spot(h));
$with lighting
    let n = vec3<f32>(h.nx, h.ny, h.nz);
    let r = $camera.ray(px, screen);
    let p = r.origin + r.dir * h.t + n * (1.0 / 1024.0);
    var light = $side.side(p, n, px);
$with bounces
    // Bounced light brings what an open sky stands for: with it the sky is open.
    light = light + $direct.direct(p, n, px) + $arriving.arriving(p, n, px);
$else
$with occlusion
    light = light * $openness.open(p, n, px);
$end
    light = light + $direct.direct(p, n, px);
$end
    return Rgb(c.x * light.x, c.y * light.y, c.z * light.z);
$else
    return Rgb(c.x, c.y, c.z);
$end
}

$with media_between_surfaces
// Without transparency nothing is seen behind the first surface: no media lie between.
$holds view.media
// Nor then does it matter whether there are any.
$end
$end
$with fractional_coordinates
// Without transparency it reads no picture itself: what a surface lets through is asked of none.
$end
"
);

/// The node: the most surfaces met along one ray, whether media between surfaces are
/// gathered (where its view asks for them), whether textures are asked for and
/// whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    layers: u32,
    media: bool,
    textures: bool,
    fractional: bool,
}

/// The light on a surface at `p` oriented `n`, for pixel `px`, from who says each part of it.
#[inline]
fn light<D: Direct, S: Side, O: Openness, A: Arriving>(direct: &D, side: &S, openness: Option<&O>, arriving: Option<&A>, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
    let mut light = side.side(p, n, px);
    // Bounced light brings what an open sky stands for: with it the sky is open.
    if let (None, Some(sky)) = (arriving, openness) {
        let open = sky.open(p, n, px);
        light = light.map(|c| c * open);
    }
    let straight = direct.direct(p, n, px);
    light = [0, 1, 2].map(|k| light[k] + straight[k]);
    let Some(others) = arriving else { return light };
    let brought = others.arriving(p, n, px);
    [0, 1, 2].map(|k| light[k] + brought[k])
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour: the sky's light, the lights' and the side's are given only with lighting,
    /// how open the sky is with occlusion too, the light arriving with bounces too, the query, the
    /// light let through and the pictures refining it only with transparency.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn colour<O: Members>(
        &self,
        extent: [u32; 2],
        hits: impl Each<Hit<O>>,
        camera: impl Camera,
        surface: impl Surface,
        sky: Option<&Lights>,
        direct: Option<impl Direct>,
        side: Option<impl Side>,
        openness: Option<impl Openness>,
        arriving: Option<impl Arriving>,
        stretch: Option<impl Stretches>,
        query: Option<impl Finds>,
        pictures: Option<&pictures::Value>,
        transmission: Option<&transmission::Value>,
        view_reach: Option<impl ViewReach>,
        media_reach: Option<impl MediaReach>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let hit = hits.own();
        let far = view_reach.map_or(0.0, |r| r.far());
        let gathered = media_reach.filter(|_| self.media).map(|r| r.far());
        let lets = Seen::of(pictures, self.fractional, None).textures();
        move |px| {
            let ray: &Ray = &camera.ray(px, extent);
            let shade = |h: &Hit<Full>| {
                if h.material == 0 {
                    return Rgb(sky.map_or([0.0; 3], |l| l.sky));
                }
                let c = surface.colour(&if self.textures { Spot::from(h) } else { Spot::of(h.material) });
                let Some((direct, side)) = direct.as_ref().zip(side.as_ref()) else { return Rgb(c) };
                let n = h.part::<Orientation>();
                let light = light(direct, side, openness.as_ref(), arriving.as_ref(), point(at(ray, h.t), n), n, px);
                Rgb([0, 1, 2].map(|k| c[k] * light[k]))
            };
            let panes = query.as_ref().and_then(|q| lit_shading::panes(q, transmission, lets, self.layers));
            let media = lit_shading::between(stretch.as_ref(), gathered, ray, px);
            lit_shading::through::<_, Behind, _, _, _>(&hit(px), ray, far, panes.as_ref(), media.as_ref(), shade)
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: lit_shading::ports(),
        outputs: vec![lit_shading::colour().sized(In::view.extent(&camera_data::PIXELS))],
        own: lit_shading::own(),
        knobs: vec![layers_knob(8.0)],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: crate::edges::camera::AS_ROUNDED.to_vec(), ..Default::default() },
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance { layers: layers(k), media: lit_shading::media(k), textures: k.with(TEXTURES.name), fractional: k.with(FRACTIONAL_COORDINATES.name) })
        }))
    }))
}
