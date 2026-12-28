//! Light at a point of a surface, for the checks of the edge types answering it (`arriving_light`,
//! `direct_light`, `side_light`: the point, already off the face, its orientation and the pixel, three
//! numbers), stated once for their generators ([`Told`], [`told_wgsl!`]).

/// Light told by a plain function of the point, the orientation and the pixel: each of them moves
/// the answer, so a reader handing on another is told apart, as is one asking another edge, each
/// generator's `base` its own. Red, green and blue by the axes x, y and z: the base, plus 1/8 of the
/// orientation there, plus 1/16 of how far the point lies there from the middle of its cell; blue
/// plus the pixel's column's last two bits in 64ths; all plus 1/64 of how far the view's eye lies
/// past a whole x (so it moves with the runs). It moves slowly with the point, which a device
/// rounds otherwise.
pub struct Told {
    base: f32,
    eye: f32,
}

impl Told {
    /// Of the base `base`, the view's eye at `x`.
    #[inline]
    pub fn of(base: f32, x: f32) -> Told {
        Told { base, eye: (x - x.floor()) * 0.015625 }
    }

    /// The light at `p` of a surface oriented `n`, for pixel `px`.
    #[inline]
    pub fn at(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        let [r, g, b] = [0, 1, 2].map(|k| self.base + n[k] * 0.125 + (p[k] - p[k].floor() - 0.5).abs() * 0.0625 + self.eye);
        [r, g, b + (px[0] & 3) as f32 * 0.015625]
    }
}

/// [`Told::at`] in WGSL, `told_wgsl!("PORT.FUNCTION", "BASE")`: the closure `FUNCTION` of the output
/// `PORT`, of a node whose view is the input `view`.
macro_rules! told_wgsl {
    ($closure:literal, $base:literal) => {
        concat!(
            "
fn $self.", $closure, "(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> vec3<f32> {
    let off = abs(p - floor(p) - vec3<f32>(0.5));
    let c = vec3<f32>(", $base, ") + n * 0.125 + off * 0.0625 + vec3<f32>(fract($any.view(0u).x) * 0.015625);
    return vec3<f32>(c.x, c.y, c.z + f32(px.x & 3u) * 0.015625);
}
"
        )
    };
}
pub(crate) use told_wgsl;
