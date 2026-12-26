//! The reference of last frame's colours moved to this frame's pixels, the nearest pixel's
//! colour: pixel i's point is P = o + d t_i of its camera ray, each coordinate exact and rounded
//! to f32 once; the last camera sees P at q, and j = floor(q + 1/2) (in f64) is the pixel it
//! belongs to. The pixel takes `last[j]` where all of these hold: its hit is no miss; q exists; j
//! lies in the frame; `last` and `last_hits` have the frame's size; `last_hits[j]` is no miss and
//! of the same cell as the pixel's hit. Elsewhere it takes its own colour.
mod known;

use crate::edges::{
    camera::Camera,
    field,
    ray_query::{self, Hit, laid},
};
use crate::image::Rgb;
use crate::nodes::history_moved;
use mr_core::Component;

pub struct Node;

/// `moved` per pixel, for scalar code built together (the cameras compiled in where the build
/// gives them as their providers' own values) and its node's own `call`
/// ([`history_moved::run`]) alike.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn moved<S, T, H, C, D>(
    _: &Node,
    px: [u32; 2],
    screen: [u32; 2],
    own: &Rgb,
    last: &field::Value<Rgb>,
    hit: &Hit<S>,
    last_hits: &H,
    cam: &C,
    last_cam: &D,
) -> Rgb
where
    H: laid::Indexed<T> + ?Sized,
    C: Camera + ?Sized,
    D: Camera + ?Sized,
{
    let [w, h] = screen;
    let pixels = w as usize * h as usize;
    let whole = last.values.len() == pixels && last_hits.count() == pixels;
    if hit.material == 0 || !whole {
        return *own;
    }
    let ray = cam.ray(px, screen).ray;
    let p = [0, 1, 2].map(|k| {
        let along = f64::from(ray.dir[k]) * f64::from(hit.t);
        field::mean::rounded_sum(&[f64::from(ray.origin[k]), along])
    });
    let Some(q) = last_cam.pixel(p, screen) else { return *own };
    let [x, y] = q.map(|v| (f64::from(v) + 0.5).floor());
    if !(x >= 0.0 && x < f64::from(w) && y >= 0.0 && y < f64::from(h)) {
        return *own;
    }
    let j = y as usize * w as usize + x as usize;
    let then = last_hits.hit(j);
    if then.material != 0 && then.cell == hit.cell { last.values[j] } else { *own }
}

ray_query::holdings!(moved<H: laid::Indexed<O>, C: Camera, D: Camera>(node: &Node, px: [u32; 2],
    screen: [u32; 2], own: &Rgb, last: &field::Value<Rgb>, hit: &Hit<I>, last_hits: &H, cam: &C,
    last_cam: &D) -> Rgb);

crate::called::called!(Node, history_moved::run, moved);

pub type Is<'s> = history_moved::HistoryMoved<'s>;

pub fn component() -> Component {
    Component {
        inputs: history_moved::ports(),
        outputs: vec![field::port::<Rgb>("colour").carries("colour")],
        functions: vec![history_moved::function(vec!["scalar"])],
        code: vec![("scalar", ray_query::holdings_code!("moved", "last_hits", "hits"))],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        ..Component::new(
            "Reference: the last colour of the pixel nearest to where the last camera saw each pixel's hit, if it hit the same cell there.",
            mr_core::node_maker(|_| Box::new(Node)),
        )
    }
}
