//! Reprojection of the last frame's colours (Karis 2014, "High-quality temporal supersampling"):
//! each pixel's hit point is found in the last frame at q, the four pixels about q are fetched
//! bilinearly, a tap that hit another cell (or nothing, or lies outside the frame) weighs
//! nothing and the weights left are renormalised. A miss, a point the last camera does not see,
//! a last frame of another size or no tap left gives the pixel its own colour.
//!
//! Lossy by design against its reference: it blends up to four pixels where the reference takes
//! the nearest one.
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
    let [w, h] = screen.map(|v| v as usize);
    let whole = last.values.len() == w * h && last_hits.count() == w * h;
    if hit.material == 0 || !whole {
        return *own;
    }
    let ray = cam.ray(px, screen).ray;
    let p = [0, 1, 2].map(|k| (f64::from(ray.origin[k]) + f64::from(ray.dir[k]) * f64::from(hit.t)) as f32);
    let Some(q) = last_cam.pixel(p, screen) else { return *own };
    let low = q.map(f32::floor);
    let part = [q[0] - low[0], q[1] - low[1]];
    let (mut sum, mut total) = ([0.0_f32; 3], 0.0_f32);
    for tap in 0..4 {
        let up = [tap & 1, tap >> 1];
        let weigh = |a: usize| if up[a] == 0 { 1.0 - part[a] } else { part[a] };
        let weight = weigh(0) * weigh(1);
        let [x, y] = [low[0] + up[0] as f32, low[1] + up[1] as f32];
        if !(weight > 0.0 && x >= 0.0 && x < w as f32 && y >= 0.0 && y < h as f32) {
            continue;
        }
        let j = y as usize * w + x as usize;
        let then = last_hits.hit(j);
        if then.material != 0 && then.cell == hit.cell {
            sum = [0, 1, 2].map(|c| sum[c] + weight * last.values[j][c]);
            total += weight;
        }
    }
    if total > 0.0 { Rgb(sum.map(|c| c / total)) } else { *own }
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
        meta: &[("is", "technique")],
        loss: mr_core::Loss::Design,
        ..Component::new(
            "Bilinear reprojection (Karis 2014): the last colours about where the last camera saw each pixel's hit, of those that hit the same cell.",
            mr_core::node_maker(|_| Box::new(Node)),
        )
    }
}
