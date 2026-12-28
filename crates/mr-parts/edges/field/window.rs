//! The square window of a pixel over a colour field, written once for the techniques reading it
//! whole and their references: its function ([`function`]) and run ([`run`]; both also of any
//! per-pixel technique reading the colours at any index), the nine values of the smallest
//! ([`gather`]) and the mean of any ([`square_mean`], in WGSL [`square_mean_wgsl!`]), each a pixel
//! beyond the image's edge the edge's own and one past the colours' end black, and, for the
//! references, its values gathered in another way ([`square`]).
use std::sync::Arc;

use super::{Field, Value};
use crate::image::Rgb;
use mr_core::{Access, Domain, FnDecl, InputRole, Io, Out, OutputRole};

/// The function `name` reading the colours of the input `from` at any index, per index of the grid
/// the input `over` states by `shape`, one value out, to the output `to`; pure, in `apis`.
pub fn function(
    name: &'static str, from: impl InputRole, over: impl InputRole, to: impl OutputRole, shape: &'static mr_core::Shape, apis: Vec<&'static str>,
) -> FnDecl {
    FnDecl {
        reads: vec![from.read(Access::AtAny)],
        writes: vec![to.write(Out::One)],
        apis,
        ..FnDecl::new(name, Domain::Grid(over.extent(shape)))
    }
}

/// The run of such a function: the output `to` the field of `f`, its element function, of each pixel,
/// the image's size and the colours of the input `from`, over the cells the node is given.
pub fn run<N>(instance: &N, io: &mut Io, (from, to): (impl InputRole, impl OutputRole), f: impl Fn(&N, [u32; 2], [u32; 2], &Value<Rgb>) -> Rgb) {
    let colours: &Value<Rgb> = io.read(from);
    let size = io.extent;
    let out = Field::from_fn(io, |px| f(instance, px, size, colours));
    io.write::<Value<Rgb>>(to, Arc::new(out));
}

/// The nine values of the window around `px` in an image `size` large, row by row from the top
/// left, each by [`super::clamped_at`]. The scalar side of [`window_wgsl!`].
#[inline]
pub(crate) fn gather<T: Copy + Default>(values: &[T], px: [u32; 2], size: [u32; 2]) -> [T; 9] {
    std::array::from_fn(|i| super::clamped_at(values, px, [i as i32 % 3 - 1, i as i32 / 3 - 1], size))
}

/// The `2r + 1` x `2r + 1` window around pixel `x`, `y` of `colours` in an image `w` x `h`, row
/// by row from the top left, by indices clamped in i64 (one past the colours' end black): the
/// references' side of a window of any radius, of colours or of any other values (the
/// default one past their end).
pub(crate) fn square<T: Copy + Default>(colours: &[T], [w, h]: [i64; 2], x: i64, y: i64, r: i64) -> Vec<T> {
    let index = |x: i64, y: i64| (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
    let mut v = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            v.push(super::any(colours, index(x + dx, y + dy)));
        }
    }
    v
}

/// The square window of half side `r` around `px` in an image `size` large ((2 r + 1)^2 pixels,
/// each by [`super::clamped_at`]), per channel its exact mean, weights equal, rounded once
/// ([`super::mean::Exact`]); `r` 0 the pixel itself (but -0, given as +0). `r` at most 63 (the
/// weights' sum within [`super::mean::MOST_WEIGHT`]). The scalar side of [`square_mean_wgsl!`].
#[inline]
pub(crate) fn square_mean(colours: &[Rgb], px: [u32; 2], size: [u32; 2], r: u32) -> Rgb {
    let r = r as i32;
    let mut sum = [super::mean::Exact::default(); 3];
    for dy in -r..=r {
        for dx in -r..=r {
            let c = super::clamped_at(colours, px, [dx, dy], size);
            (0..3).for_each(|k| sum[k].add(c[k], 1));
        }
    }
    Rgb(sum.map(|s| s.mean()))
}

/// The WGSL of [`square_mean`] over a colour field read at any index, its input port named
/// `$port`: `fn $self.square_mean(px, r, screen) -> vec3<f32>`, with `$self.at` of
/// [`super::clamped_wgsl!`] and the exact mean of [`crate::mean::exact_wgsl!`].
macro_rules! square_mean_wgsl {
    ($port:literal) => {
        concat!(
            $crate::edges::field::clamped_wgsl!($port),
            $crate::edges::field::mean::exact_wgsl!(),
            "fn $self.square_mean(px: vec2<u32>, r: i32, screen: vec2<u32>) -> vec3<f32> {\n",
            "    var s0: array<i32, 21>;\n",
            "    var s1: array<i32, 21>;\n",
            "    var s2: array<i32, 21>;\n",
            "    for (var dy = -r; dy <= r; dy++) {\n",
            "        for (var dx = -r; dx <= r; dx++) {\n",
            "            let c = $self.at(px, dx, dy, screen);\n",
            "            $self.exact_add(&s0, c.x, 1);\n",
            "            $self.exact_add(&s1, c.y, 1);\n",
            "            $self.exact_add(&s2, c.z, 1);\n",
            "        }\n",
            "    }\n",
            "    return vec3<f32>($self.exact_mean(&s0), $self.exact_mean(&s1), $self.exact_mean(&s2));\n",
            "}\n"
        )
    };
}
pub(crate) use square_mean_wgsl;
