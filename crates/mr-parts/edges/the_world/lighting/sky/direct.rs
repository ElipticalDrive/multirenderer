//! Where the light on a surface is asked for: the hit point, the camera's ray at the hit's `t` ([`at`])
//! plus the orientation times [`OFFSET`] ([`point`]), each step an f32 one. And the places on a
//! light's extent its rays are cast towards, drawn per pixel ([`place`]).
use mr_core::Ray;
#[cfg(test)]
use mr_core::Vec3;

#[cfg(test)]
use super::Lights;
#[cfg(test)]
use crate::edges::the_world::lighting::lights::{self, Light, Lit};
#[cfg(test)]
use crate::image::Rgb;
use crate::random::hash;

/// How far the hit point is moved off the face, along its orientation.
pub(crate) const OFFSET: f32 = 1.0 / 1024.0;

/// The point `t` along `ray`, each step an f32 one.
#[inline]
pub fn at(ray: &Ray, t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| ray.origin[k] + ray.dir[k] * t)
}

/// The hit point of a hit at `at` oriented `n`: moved off the face by [`OFFSET`].
#[inline]
pub fn point(at: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| at[k] + n[k] * OFFSET)
}

/// The colour of a hit of colour `c` oriented `n` at `t` along `ray`, unoccluded, under the sky's light
/// `l` and `lights`, for the tests of what lies before a surface: c times the side's light plus, per
/// ambient light, c times its strength and, per other light, c times its strength at the hit point
/// times n . d times its share seen `seen(point, index, light, d)`, d its [`lights::toward`] from there,
/// asked only where n . d is above 0 ([`lights::summed`]).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn shade<'a>(c: Vec3, n: [f32; 3], t: f32, ray: &Ray, l: &Lights, list: impl Into<Lit<'a>>, faintest: f32, mut seen: impl FnMut([f32; 3], usize, &Light, Vec3) -> Vec3) -> Rgb {
    let p = point(at(ray, t), n);
    let side = l.side(n);
    Rgb(lights::summed(c.map(|c| c * side), c, list, p, faintest, |i, light| {
        if !light.placed() {
            return [1.0; 3];
        }
        let d = lights::toward(light, p);
        let facing = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
        if facing > 0.0 { seen(p, i, light, d).map(|share| facing * share) } else { [0.0; 3] }
    }))
}

/// Half the side of the square of whole numbers a place is drawn from.
pub(crate) const HALF: i32 = 2048;
/// How many draws a place takes at most before it is the disc's centre.
const TRIES: u32 = 16;

/// The word place `i` of pixel `px` is drawn from first.
fn word(px: [u32; 2], i: u32) -> u32 {
    hash(px[0] ^ hash(px[1] ^ hash(i)))
}

/// Whole numbers `(a, b)` drawn from 12 bits each of `w`, `a` from the low ones, in
/// `-HALF..HALF`.
fn drawn(w: u32) -> [i32; 2] {
    [(w & 0xfff) as i32 - HALF, (w >> 12 & 0xfff) as i32 - HALF]
}

/// Place `i` of pixel `px` on the unit disc, in units of 1 / [`HALF`]: whole numbers `(a, b)`
/// drawn from 12 bits each of a hashed word, `a` from the low ones, in `-HALF..HALF`, drawn
/// again from the word hashed until a^2 + b^2 < HALF^2, at most [`TRIES`] times (then `(0, 0)`).
/// Integers only, so every API draws the same places.
pub fn place(px: [u32; 2], i: u32) -> [i32; 2] {
    let mut w = word(px, i);
    for _ in 0..TRIES {
        let [a, b] = drawn(w);
        if a * a + b * b < HALF * HALF {
            return [a, b];
        }
        w = hash(w);
    }
    [0, 0]
}

/// Place `i` of pixel `px` on the square from -1 to 1, in units of 1 / [`HALF`]: the first
/// whole numbers [`place`] draws, kept wherever they lie.
pub(crate) fn square(px: [u32; 2], i: u32) -> [i32; 2] {
    drawn(word(px, i))
}

/// The same as `lights::Shape::place` in WGSL, `shape` as `light_shape` gives it (0 the point,
/// 1 the disc: [`place`], 2 the square: [`square`]): `fn $self.place(px: vec2<u32>, i: u32,
/// shape: u32) -> vec2<i32>`, calling `$self.hash` ([`crate::random::hash_wgsl!`]).
macro_rules! place_wgsl {
    () => {
        "
fn $self.place(px: vec2<u32>, i: u32, shape: u32) -> vec2<i32> {
    if (shape == 0u) { return vec2<i32>(0, 0); }
    var w = $self.hash(px.x ^ $self.hash(px.y ^ $self.hash(i)));
    for (var k = 0u; k < 16u; k++) {
        let a = i32(w & 0xfffu) - 2048;
        let b = i32((w >> 12u) & 0xfffu) - 2048;
        if (shape == 2u || a * a + b * b < 2048 * 2048) { return vec2<i32>(a, b); }
        w = $self.hash(w);
    }
    return vec2<i32>(0, 0);
}
"
    };
}
pub(crate) use place_wgsl;
