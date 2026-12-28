//! The view's colours seen through the world's media (node type `medium`): per pixel the colour c
//! given, the media of the stretches the camera's ray crosses on the way to it, as the node giving
//! them says (`edges::medium_stretch`), taken from the eye on: the share of the light still seen and
//! the light gathered so far (`medium_stretch::Gathered`), at the end c times the one plus the
//! other, each step an f32 one. The stretches are found cell by cell (`ray_query::bodies`): the
//! query asked again along the camera's ray from where it left the last cell plus 1/1024, as long
//! as light goes on behind the cell, by its number and its texture where the ray meets it
//! (`medium::Follows`), and at most `cells` times (a knob). Without the feature `media` the colour
//! as it is.
use crate::edges::{
    camera::Camera,
    media_reach::MediaReach,
    medium_stretch::{Gathered, Stretches},
    ray_query::{Finds, bodies::Walk, panes::{Passes, joined_wgsl, leaving}},
    the_world::materials::{pictures, transmission},
};
use crate::formed::Each;
use crate::image::Rgb;
use crate::nodes::medium::{self, Follows, In, Out};
use mr_core::{Node, Ray};

const WGSL: &str = concat!("
$with media
$holds view.media_between_surfaces
$else
$holds view.transparency
",
    crate::divide::divide_wgsl!(),
    transmission::let_through_wgsl!("$holds view.textures", "$holds view.fractional_coordinates"),
    "$holds view.textures
",
    joined_wgsl!(),
    "$end
$end
$end
// Whether the ray r goes on behind the cell h, met from where it left the cell before (not later: the
// first met; panes::Passes::goes_on).
fn $self.goes_on(r: Ray, later: bool, before: $type.query, h: $type.query) -> bool {
$holds view.media_between_surfaces
    return false;
$else
$holds view.transparency
$holds view.textures
    if (h.material == 0u) { return false; }
    if (!later) { return $self.let_through(r, h) > 0.0; }
    return $self.joined(before, h) || $self.let_through(r, $self.entered(r, h, before.exit + 0.0009765625)) > 0.0;
$else
    return $self.clear(h.material);
$end
$else
    return false;
$end
$end
}
$end

fn $self.through(px: vec2<u32>, screen: vec2<u32>, c: Rgb) -> Rgb {
    var o = vec3<f32>(c.x, c.y, c.z);
$with media
    let ray = $camera.ray(px, screen);
    let cells = max(u32($knob.cells), 1u);
    let reach = $media_reach.far();
    var left = vec3<f32>(1.0);
    var gathered = vec3<f32>(0.0);
    // Where the body the ray is in began, the medium inside it, where the last cell was left and
    // where along the ray the query is asked from.
    var open = 0.0;
    var within = 0u;
    var last = 0.0;
    var asked = 0.0;
    var before: $type.query;
    for (var k = 0u; k <= cells; k++) {
        // The cells counted out: what is met now is not seen, the body ends at its last cell.
        let ended = k == cells;
        // Nothing met before the media end is as nothing met at all.
        var h = $query.cast(ray, min(asked, reach), reach);
        if (asked > reach) { h.material = 0u; }
        let start = select(select(last, h.t, h.t > asked), max(reach, last), h.material == 0u);
        if (ended || h.material == 0u || h.t > asked || h.material != within) {
            // The body, then the space behind it.
            for (var i = 0u; i < 2u && !(ended && i == 1u); i++) {
                let near = select(open, last, i == 1u);
                let far = min(select(last, start, i == 1u), reach);
                if (far > near) {
                    let seen = $stretch.seen(ray, near, far - near, select(within, 0u, i == 1u), px);
                    gathered += left * seen.added;
                    left *= seen.kept;
                }
            }
            open = start;
            within = h.material;
        }
        if (ended || !$self.goes_on(ray, k > 0u, before, h)) { break; }
        before = h;
        last = h.exit;
        asked = h.exit + 0.0009765625;
    }
    o = left * o + gathered;
$end
    return Rgb(o.x, o.y, o.z);
}
");

/// The node: how it follows a ray.
pub struct NodeInstance {
    follows: Follows,
}

impl NodeInstance {
    /// The colour `c` of pixel `px` seen along `ray` through the media up to `far`, crossed before
    /// the first thing `query` meets that `lets` says light does not go on behind.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn walked<Q: Finds + ?Sized, M: Stretches + ?Sized>(&self, px: [u32; 2], c: Rgb, ray: &Ray, query: &Q, stretch: &M, far: f32, lets: &impl Passes) -> Rgb {
        let (mut walk, mut light, mut asked) = (Walk::start(far), Gathered::EYE, 0.0);
        let mut on = |from, length, which| light.through(&stretch.seen(ray, from, length, which, px));
        let (mut whole, mut before) = (false, None);
        for _ in 0..self.follows.cells {
            let h = self.follows.met(query, ray, asked, far);
            walk.meets(asked, &h, &mut on);
            whole = !self.follows.goes_on(lets, ray, before.as_ref(), &h);
            if whole {
                break;
            }
            asked = leaving(&h);
            before = Some(h);
        }
        if !whole {
            walk.ends(on);
        }
        light.surface(*c, [0.0; 3]);
        Rgb(light.out)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour: the one given, seen along the camera's ray through the world's media where
    /// the node is made with them (then what they do over a stretch and how far they are followed
    /// are given, and the light the materials let through and the textures refining it), else as it
    /// is.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn through(
        &self,
        extent: [u32; 2],
        colour: impl Each<Rgb>,
        camera: impl Camera,
        query: impl Finds,
        stretch: Option<impl Stretches>,
        media_reach: Option<impl MediaReach>,
        pictures: Option<&pictures::Value>,
        transmission: Option<&transmission::Value>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        let media = stretch.zip(media_reach).zip(transmission).filter(|_| self.follows.media).map(|((m, far), list)| (m, far.far(), list));
        move |px| {
            let c = colour(px);
            media.as_ref().map_or(c, |(m, far, list)| self.walked(px, c, &camera.ray(px, extent), &query, m, *far, &self.follows.lets(list, pictures)))
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: medium::ports(),
        outputs: vec![medium::colour()],
        own: medium::own(),
        knobs: vec![medium::cells_knob(64.0)],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: crate::edges::camera::AS_ROUNDED.to_vec(), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { follows: Follows::of(k) })),
        )
    }))
}
