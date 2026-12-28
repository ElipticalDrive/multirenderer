//! A world's lights, as the world ideally looks, once a run: a list of any number of lights,
//! each of a kind ([`LightKind`]): a point light (a place and its diameter, 0 a point), a direction
//! light (the unit direction toward it, the same from every point, and its angular size: the
//! angle its disc spans, 0 a point at infinity), an area light (a parallelogram: its centre and the
//! two half-edges from it) and an ambient light (uniform and without direction). Each states its
//! colour and its intensity apart; their product, made in one place ([`Light::strength`]), is its
//! strength: a factor per number of a face's colour where the light falls square on (1:
//! the colour as it is), an ambient light's on every face alike; a point's and an area's are those
//! at distance 1, falling off with the square of the distance.
//!
//! What every reader needs of a light seen from a shaded point is stated once here, the same
//! in Rust and WGSL ([`toward`], [`reach`], [`strength`], [`extent`], [`shape`]; WGSL
//! [`WGSL`]): a shadow ray towards the light goes along `toward + x u + y v`, (u, v) the light's
//! [`extent`] and (x, y) a place on its [`shape`] (the unit disc, the square from -1 to 1 or
//! the point (0, 0), its centre), and meets the light at `t` = [`reach`] in units of that
//! direction; the light's direct term applies where it meets nothing before. A light of size 0 has
//! an extent of 0, so every such ray is `toward` itself: the hard shadow
//! exactly. [`toward`] is the one reduction of a light to a point: a reader casting rays across
//! its extent does so only with the feature [`EXTENT`] (its lights input [`across`]); every other
//! reader, and that one without the feature, sees each light at its centre, one ray along
//! [`toward`]. An ambient light comes from no place: no ray goes towards it, and nothing between
//! stops it ([`Light::placed`]); how open the sky is dims it, where a reader asks that.
//!
//! A light may name a texture of the world's map, spread over the whole sphere around it: its light
//! leaving in a direction is multiplied, per colour, by the texel there ([`Light::textured`],
//! [`coordinates`]). It is the feature [`LIGHT_TEXTURES`], and enters in one place, a light's
//! strength at a point ([`Lit`], in WGSL [`light_textures_wgsl!`]), so whoever takes that has it.
//! Its one meaning serves every light a direction leads to: a point's by the way from its place, an
//! area's from its centre, where its strength is taken too; of a direction light one direction
//! leaves, so one texel tints it whole. An ambient light has no direction and is refused one. A
//! spot light is a point light with a texture dark outside its cone ([`cone`]).
pub mod day;

use mr_core::{ApiType, Category, DataCheck, Difference, Element, ElementPart, Field, Number, Port, Role, TypePart, Vec3};

use super::super::materials::pictures::{self, Picture, Textures};
use crate::list;

pub(crate) use crate::featured::LIGHT_TEXTURES;
pub use crate::featured::EXTENT;

/// [`EXTENT`] as a member of the set of features a node is made with (`crate::featured`).
pub struct Extended;

impl ElementPart for Extended {
    const PART: TypePart = crate::featured::part(EXTENT);
    type Value = ();
    const NONE: () = ();
}

/// [`LIGHT_TEXTURES`] as a member of the set of features a node is made with (`crate::featured`):
/// the world's texture map is passed beside the set, by reference.
pub struct Cast;

impl ElementPart for Cast {
    const PART: TypePart = crate::featured::part(LIGHT_TEXTURES);
    type Value = ();
    const NONE: () = ();
}

/// A light's kind, its first word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum LightKind {
    /// At `at`, shining every way, seen from any point as a disc `size` across.
    #[default]
    Point = 0,
    /// Toward `at` (a unit direction) from everywhere, its disc `size` radians across.
    Direction = 1,
    /// The parallelogram `at + x u + y v`, x and y from -1 to 1.
    Area = 2,
    /// From no place and every way alike.
    Ambient = 3,
}

/// One light: what [`LightKind`] says of `at`, `size`, `u` and `v`, its colour, its intensity and
/// its texture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    pub kind: LightKind,
    /// A point's place, a direction light's unit direction toward it, an area's centre (others: 0).
    pub at: Vec3,
    /// Its colour (r, g, b).
    pub colour: Vec3,
    /// How much of its colour it gives ([`Light::strength`]).
    pub intensity: f32,
    /// A direction light's angular size in radians, a point's diameter (others: 0).
    pub size: f32,
    /// An area's two half-edges (others: 0).
    pub u: Vec3,
    pub v: Vec3,
    /// Its texture's number in the world's map plus one (0: none, it shines alike every way).
    pub texture: u32,
    /// The unit direction its texture's middle shines along (of none: 0).
    pub facing: Vec3,
}

impl Light {
    /// A direction light toward unit `d`, `size` radians across.
    pub const fn direction(d: Vec3, colour: Vec3, intensity: f32, size: f32) -> Light {
        Light { kind: LightKind::Direction, at: d, size, ..Light::ambient(colour, intensity) }
    }

    /// A point light at `at`, of diameter 0.
    pub const fn point(at: Vec3, colour: Vec3, intensity: f32) -> Light {
        Light { kind: LightKind::Point, at, ..Light::ambient(colour, intensity) }
    }

    /// An area light about `at`, its half-edges `u` and `v`.
    pub const fn area(at: Vec3, colour: Vec3, intensity: f32, u: Vec3, v: Vec3) -> Light {
        Light { kind: LightKind::Area, at, u, v, ..Light::ambient(colour, intensity) }
    }

    /// A light falling on everything alike.
    pub const fn ambient(colour: Vec3, intensity: f32) -> Light {
        let none = [0.0; 3];
        Light { kind: LightKind::Ambient, at: none, colour, intensity, size: 0.0, u: none, v: none, texture: 0, facing: none }
    }

    /// This light, a point one, `diameter` across.
    pub const fn wide(self, diameter: f32) -> Light {
        assert!(matches!(self.kind, LightKind::Point), "a diameter is a point light's");
        Light { size: diameter, ..self }
    }

    /// This light shining through texture `number` of the world's map, the texture's middle along
    /// unit `facing`. Refused for an ambient light, which no direction leads from.
    pub const fn textured(self, number: u32, facing: Vec3) -> Light {
        assert!(self.placed(), "an ambient light has no direction, so it carries no texture");
        Light { texture: number + 1, facing, ..self }
    }

    /// Its strength for each colour: its colour times its intensity, each product an f32 one.
    #[inline]
    pub fn strength(&self) -> Vec3 {
        self.colour.map(|c| c * self.intensity)
    }

    /// Whether a direction leads towards it, so that something may lie between: every kind but the
    /// ambient one (WGSL `light_placed`).
    #[inline]
    pub const fn placed(&self) -> bool {
        !matches!(self.kind, LightKind::Ambient)
    }
}

/// What a lights edge carries.
pub type Value = list::Value<Light>;

/// `d` scaled to length 1 (each step an f32 one: the root of the sum of squares, then a
/// quotient per coordinate).
pub fn unit(d: Vec3) -> Vec3 {
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    d.map(|c| c / len)
}

/// From `p` to the light's `at` and its length, each step an f32 one.
fn offset(l: &Light, p: [f32; 3]) -> (Vec3, f32) {
    let o = [0, 1, 2].map(|k| l.at[k] - p[k]);
    (o, (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt())
}

/// The unit direction from `p` toward the light (an area's centre); of an ambient one none, 0.
pub(crate) fn toward(l: &Light, p: [f32; 3]) -> Vec3 {
    match l.kind {
        LightKind::Direction | LightKind::Ambient => l.at,
        _ => {
            let (o, len) = offset(l, p);
            o.map(|c| c / len)
        }
    }
}

/// Where a shadow ray from `p` along `toward` (plus the extent) meets the light, in units of
/// its direction: `far` ([`far()`]) for a direction light, else the distance to it (none to an
/// ambient one: 0).
pub fn reach(l: &Light, p: [f32; 3], far: f32) -> f32 {
    match l.kind {
        LightKind::Direction => far,
        LightKind::Ambient => 0.0,
        _ => offset(l, p).1,
    }
}

/// The light's strength at `p`, its texture apart: a direction light's and an ambient one's own,
/// else its own over the squared distance.
fn falling(l: &Light, p: [f32; 3]) -> Vec3 {
    match l.kind {
        LightKind::Direction | LightKind::Ambient => l.strength(),
        _ => {
            let (_, len) = offset(l, p);
            let sq = len * len;
            l.strength().map(|c| c / sq)
        }
    }
}

/// The light's strength at `p`, of the world's `textures` where they are read: its own as it falls
/// off, times the texel its light leaves through on the way to `p`.
#[inline]
pub fn strength(l: &Light, p: [f32; 3], textures: Option<&Textures>) -> Vec3 {
    let s = falling(l, p);
    let texel = textures.filter(|_| l.texture != 0).and_then(|t| t.numbered(l.texture - 1, coordinates(l, toward(l, p).map(|c| -c))));
    texel.map_or(s, |t| [0, 1, 2].map(|k| s[k] * t[k]))
}

/// Where in its texture, each coordinate 0 to 1, the light `l` leaving along unit `d` passes: with
/// (x, y, z) the parts of d along [`basis`] of `facing` and along it, over |x| + |y| + |z|, the
/// octahedron's upper half (z >= 0) is the square's middle, (x, y), and its lower half folded out
/// into the corners, ((1 - |y|) sgn x, (1 - |x|) sgn y) (sgn 0 = 1), the square from -1 to 1 then
/// taken to 0 to 1. So a texture covers the whole sphere, no direction twice, its middle what
/// shines along `facing`, the middles of its edges what shines square to it and its corners what
/// shines backwards. Each step an f32 one.
pub fn coordinates(l: &Light, d: Vec3) -> [f32; 2] {
    let (u, v) = basis(l.facing);
    let [x, y, z] = [u, v, l.facing].map(|a| d[0] * a[0] + d[1] * a[1] + d[2] * a[2]);
    let n = x.abs() + y.abs() + z.abs();
    let on = [x / n, y / n];
    let on = if z >= 0.0 { on } else { folded(on) };
    on.map(|c| c * 0.5 + 0.5)
}

/// The place `[x, y]` of the square from -1 to 1 folded about its inner square's edge
/// ([`coordinates`]); folded twice, itself.
fn folded([x, y]: [f32; 2]) -> [f32; 2] {
    let sign = |c: f32| if c >= 0.0 { 1.0 } else { -1.0 };
    [(1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y)]
}

/// A light's texture of `side` by `side` texels, for a pipeline making one: each texel what `shine`
/// gives of the unit direction through its middle, its parts along the two axes across the light's
/// `facing` and along it ([`coordinates`]'s x, y and z).
pub fn sphere(side: u32, shine: impl Fn(Vec3) -> Vec3) -> Picture {
    let at = |i: u32| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
    let through = |i: u32| {
        let on = [at(i % side), at(i / side)];
        let z = 1.0 - on[0].abs() - on[1].abs();
        let [x, y] = if z >= 0.0 { on } else { folded(on) };
        shine(unit([x, y, z]))
    };
    Picture { size: [side; 2], texels: (0..side * side).map(through).collect() }
}

/// The texture of a spot light, `side` by `side` texels ([`sphere`]): white within a cone about
/// `facing`, `angle` radians from side to side, dark outside it, going smoothly from the one to the
/// other over the `softness` radians inside its edge (0: at once).
pub fn cone(side: u32, angle: f32, softness: f32) -> Picture {
    let edge = f64::from(angle) * 0.5;
    sphere(side, |[_, _, z]| {
        let off = f64::from(z.clamp(-1.0, 1.0)).acos();
        let within = if softness > 0.0 { day::smooth(0.0, f64::from(softness), edge - off) } else { f64::from(u8::from(off <= edge)) };
        [within as f32; 3]
    })
}

/// The world's lights as a node reads them: the list, and with [`LIGHT_TEXTURES`] the world's
/// textures, which its lights name theirs of.
#[derive(Clone, Copy, Debug)]
pub struct Lit<'a> {
    pub list: &'a [Light],
    textures: Option<&'a Textures>,
}

impl<'a> Lit<'a> {
    /// `list`, its lights shining through the textures they name of `textures` where given.
    #[inline]
    pub fn of(list: &'a [Light], textures: Option<&'a pictures::Value>) -> Lit<'a> {
        Lit { list, textures: textures.map(|t| &**t) }
    }
}

/// A list alone: its lights shine alike every way.
impl<'a, T: AsRef<[Light]> + ?Sized> From<&'a T> for Lit<'a> {
    #[inline]
    fn from(list: &'a T) -> Lit<'a> {
        Lit { list: list.as_ref(), textures: None }
    }
}

/// What an open function keeps of the lights: [`Lit`], held.
#[derive(Clone)]
pub struct Kept {
    list: Value,
    textures: Option<pictures::Value>,
}

impl Kept {
    /// [`Lit::of`], held.
    #[inline]
    pub fn of(list: &Value, textures: Option<&pictures::Value>) -> Kept {
        Kept { list: list.clone(), textures: textures.cloned() }
    }

    /// The lights kept, as a node reads them.
    #[inline]
    pub fn lit(&self) -> Lit<'_> {
        Lit::of(&self.list, self.textures.as_ref())
    }
}

/// How far a ray towards a direction light goes, in units of its direction: the view's knob
/// `light_reach` reaching a node made with `k` (WGSL: `$knob.light_reach`).
pub fn far(k: &mr_core::Knobs) -> f32 {
    k.recompiled("light_reach").expect("a view reaches every node instance casting rays towards the lights") as f32
}

/// The strength from which on a light counts at a point: 2^-n, n the view's knob
/// `faintest_light` reaching a node made with `k`, held only to the powers an `f32` writes in full (WGSL: `$self.counts`,
/// [`counts_wgsl!`]).
pub fn faintest(k: &mr_core::Knobs) -> f32 {
    let stops = k.recompiled("faintest_light").expect("a view reaches every node instance lit by the lights");
    f32::from_bits(((127 - (stops as i32).clamp(-127, 126)) as u32) << 23)
}

/// The lights of `lights` that count at `p`, each with its index in the list and its [`strength`]
/// there: those of which some colour's reaches `faintest` ([`faintest()`]).
#[inline]
pub fn reaching<'a>(lights: impl Into<Lit<'a>>, p: Vec3, faintest: f32) -> impl Iterator<Item = (usize, &'a Light, Vec3)> {
    let Lit { list, textures } = lights.into();
    counting(list.iter().enumerate(), textures, p, faintest)
}

/// Those of `lights`, each with its index in the list, that count at `p` ([`reaching`]).
#[inline]
fn counting<'a>(lights: impl Iterator<Item = (usize, &'a Light)>, textures: Option<&'a Textures>, p: Vec3, faintest: f32) -> impl Iterator<Item = (usize, &'a Light, Vec3)> {
    lights.map(move |(i, l)| (i, l, strength(l, p, textures))).filter(move |(_, _, s)| s.iter().any(|&c| c >= faintest))
}

/// `first` plus, per light of `lights` counting at `p` ([`reaching`]), `weight` times its strength
/// there times its `share(index, light)` (the index in `list`, for what is kept per light), per
/// colour, each product an f32 one: the one statement of the sum over the lights, for whatever
/// they shine on. All terms summed exactly and rounded once
/// ([`crate::mean::Sum`]), so in any order; a light whose share is 0 adds nothing.
#[inline]
pub fn summed<'a>(first: Vec3, weight: Vec3, lights: impl Into<Lit<'a>>, p: Vec3, faintest: f32, share: impl FnMut(usize, &Light) -> Vec3) -> Vec3 {
    added(first, weight, reaching(lights, p, faintest), share)
}

/// [`summed`] over `lights`, each with its index and its strength.
#[inline]
fn added<'a>(first: Vec3, weight: Vec3, lights: impl Iterator<Item = (usize, &'a Light, Vec3)>, mut share: impl FnMut(usize, &Light) -> Vec3) -> Vec3 {
    let mut sums = first.map(|x| {
        let mut sum = crate::mean::Sum::default();
        sum.add(x);
        sum
    });
    for (i, light, s) in lights {
        let share = share(i, light);
        if share != [0.0; 3] {
            (0..3).for_each(|k| sums[k].add(weight[k] * s[k] * share[k]));
        }
    }
    sums.map(|sum| sum.sum())
}

/// `first` plus, per ambient light of `list` counting, `weight` times its strength ([`summed`]):
/// the light of the list a reader shows that asks no other node how much of a light is seen.
#[inline]
pub fn ambient(first: Vec3, weight: Vec3, list: &[Light], faintest: f32) -> Vec3 {
    let ambient = list.iter().enumerate().filter(|(_, l)| !l.placed());
    added(first, weight, counting(ambient, None, [0.0; 3], faintest), |_, _| [1.0; 3])
}

/// The light as seen from `p`, in units of the direction toward it: the two vectors (u, v) a
/// shadow ray's direction `toward + x u + y v` spans it by. A direction light: tan(size / 2)
/// times [`basis`] of its direction (a disc for (x, y) on the unit disc); a point: half its
/// diameter over the distance times [`basis`] of the direction toward it (the disc of its diameter
/// about it, square to that direction); an area: its half-edges over the distance; an ambient one:
/// zero.
pub fn extent(l: &Light, p: [f32; 3]) -> (Vec3, Vec3) {
    match l.kind {
        LightKind::Direction => {
            let r = (l.size * 0.5).tan();
            let (u, v) = basis(l.at);
            (u.map(|c| c * r), v.map(|c| c * r))
        }
        LightKind::Point if l.size > 0.0 => {
            let (o, len) = offset(l, p);
            let (u, v) = basis(o.map(|c| c / len));
            let r = l.size * 0.5 / len;
            (u.map(|c| c * r), v.map(|c| c * r))
        }
        LightKind::Point | LightKind::Ambient => ([0.0; 3], [0.0; 3]),
        LightKind::Area => {
            let len = offset(l, p).1;
            (l.u.map(|c| c / len), l.v.map(|c| c / len))
        }
    }
}

/// How far the light reaches to a side of its centre at most, as seen from distance 1: the length
/// of a direction light's [`extent`], half a point's diameter, half the longer diagonal of an area.
pub fn radius(l: &Light) -> f32 {
    let length = |a: Vec3| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    match l.kind {
        LightKind::Direction => length(extent(l, [0.0; 3]).0),
        LightKind::Point => l.size * 0.5,
        LightKind::Area => {
            let corner = |s: f32| length([0, 1, 2].map(|k| l.u[k] + s * l.v[k]));
            corner(1.0).max(corner(-1.0))
        }
        LightKind::Ambient => 0.0,
    }
}

/// Where a light's places (x, y) of [`extent`] lie, by its kind: the one statement of a light's
/// shape, which every reader casting rays across a light takes its places and its quadrature
/// from (WGSL `light_shape`, 0, 1, 2 in this order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// (0, 0) alone: a light coming from no place.
    Point,
    /// The unit disc: a direction light's of its angular size, a point's of its diameter.
    Disc,
    /// The square of x and y from -1 to 1: an area's parallelogram.
    Square,
}

/// The shape of `l`'s places.
pub fn shape(l: &Light) -> Shape {
    match l.kind {
        LightKind::Ambient => Shape::Point,
        LightKind::Direction | LightKind::Point => Shape::Disc,
        LightKind::Area => Shape::Square,
    }
}

impl Shape {
    /// Place `i` of pixel `px` on the shape, in units of 1 / `sky::direct::HALF`: the disc's
    /// `sky::direct::place`, the square's `sky::direct::square`, the point's (0, 0).
    pub fn place(self, px: [u32; 2], i: u32) -> [i32; 2] {
        use crate::edges::the_world::lighting::sky::direct;
        match self {
            Shape::Point => [0, 0],
            Shape::Disc => direct::place(px, i),
            Shape::Square => direct::square(px, i),
        }
    }

    /// An equal-area quadrature of the shape in f64: the middles of its cells, each the same
    /// share of it, `side` squared of them (`side` even). The disc: R = `side` / 2 rings by S = 2
    /// `side` spokes (ring j between radii sqrt(j / R) and
    /// sqrt((j + 1) / R), spoke k between angles 2 pi k / S and 2 pi (k + 1) / S; the middle at
    /// radius sqrt((j + 1/2) / R), angle 2 pi (k + 1/2) / S), ring by ring. The square: N x N
    /// squares of side 2 / N, N = `side`, the middle of square (i, j) at x = -1 + (i + 1/2) 2 / N,
    /// y = -1 + (j + 1/2) 2 / N, row by row. The point: (0, 0).
    pub fn cells(self, side: u32) -> Vec<[f64; 2]> {
        match self {
            Shape::Point => vec![[0.0, 0.0]],
            Shape::Disc => (0..side / 2)
                .flat_map(|j| {
                    let r = ((f64::from(j) + 0.5) / f64::from(side / 2)).sqrt();
                    (0..2 * side).map(move |k| {
                        let a = std::f64::consts::TAU * (f64::from(k) + 0.5) / f64::from(2 * side);
                        [r * a.cos(), r * a.sin()]
                    })
                })
                .collect(),
            Shape::Square => {
                let at = |i: u32| -1.0 + (f64::from(i) + 0.5) * 2.0 / f64::from(side);
                (0..side).flat_map(|j| (0..side).map(move |i| [at(i), at(j)])).collect()
            }
        }
    }

    /// How far the share of [`Shape::cells`] on one side of a straight line may be off the share
    /// of the shape there: the most cells the line crosses over all cells. The disc: a line meets
    /// each ring's circles at most twice and at most half the spokes plus one, at most
    /// 2 R + S / 2 + 2 cells, (2 R + S / 2 + 2) / (R S) = 130 / 4096 at 64 a side; the square: at
    /// most 2 N - 1 of N^2 squares, 127 / 4096; the point: 0.
    #[cfg(test)]
    pub fn bound(self, side: u32) -> f64 {
        match self {
            Shape::Point => 0.0,
            Shape::Disc => f64::from(2 * side + 2) / f64::from(side * side),
            Shape::Square => f64::from(2 * side - 1) / f64::from(side * side),
        }
    }
}

/// Two unit vectors across unit vector `d` and each other (Duff et al., 2017): with s = 1 where
/// d's z is at least 0, else -1, a = -1 / (s + z) and b = x y a, u = (1 + s x^2 a, s b, -s x)
/// and v = (b, s + y^2 a, -y), each step an f32 one in that order.
fn basis(d: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let [x, y, z] = d;
    let s = if z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + z);
    let b = x * y * a;
    ([1.0 + s * x * x * a, s * b, -s * x], [b, s + y * y * a, -y])
}

/// What WGSL code sees of a light.
const DECL: &str = "struct Light { kind: u32, x: f32, y: f32, z: f32, r: f32, g: f32, b: f32, intensity: f32, size: f32, ux: f32, uy: f32, uz: f32, vx: f32, vy: f32, vz: f32, texture: u32, fx: f32, fy: f32, fz: f32 }\n";

/// The same as [`toward`], [`reach`], [`strength`] of a light without a texture, [`extent`] and
/// [`shape`] in WGSL, each step as there, its roots and quotients correctly rounded as Rust's are
/// (`light_root`, `light_divide`: [`crate::divide`]'s; WGSL's own `sqrt` and `/` are not exact);
/// declared by every port of lights.
pub const WGSL: &str = concat!(
    crate::divide::divide_wgsl!("light_"),
    crate::divide::root_wgsl!("light_"),
    "
fn light_over(v: vec3<f32>, d: f32) -> vec3<f32> { return vec3<f32>(light_divide(v.x, d), light_divide(v.y, d), light_divide(v.z, d)); }
fn light_offset(l: Light, p: vec3<f32>) -> vec3<f32> { return vec3<f32>(l.x - p.x, l.y - p.y, l.z - p.z); }
fn light_length(o: vec3<f32>) -> f32 { return light_root(o.x * o.x + o.y * o.y + o.z * o.z); }
fn light_placed(l: Light) -> bool { return l.kind != 3u; }
fn light_toward(l: Light, p: vec3<f32>) -> vec3<f32> {
    if (l.kind == 1u || l.kind == 3u) { return vec3<f32>(l.x, l.y, l.z); }
    let o = light_offset(l, p);
    return light_over(o, light_length(o));
}
fn light_reach(l: Light, p: vec3<f32>, far: f32) -> f32 {
    if (l.kind == 1u) { return far; }
    if (l.kind == 3u) { return 0.0; }
    return light_length(light_offset(l, p));
}
fn light_strength(l: Light, p: vec3<f32>) -> vec3<f32> {
    let s = vec3<f32>(l.r * l.intensity, l.g * l.intensity, l.b * l.intensity);
    if (l.kind == 1u || l.kind == 3u) { return s; }
    let len = light_length(light_offset(l, p));
    return light_over(s, len * len);
}
fn light_shape(l: Light) -> u32 {
    if (l.kind == 2u) { return 2u; }
    if (l.kind == 3u) { return 0u; }
    return 1u;
}
fn light_basis(d: vec3<f32>) -> array<vec3<f32>, 2> {
    let sg = select(-1.0, 1.0, d.z >= 0.0);
    let a = light_divide(-1.0, sg + d.z);
    let b = d.x * d.y * a;
    return array<vec3<f32>, 2>(vec3<f32>(1.0 + sg * d.x * d.x * a, sg * b, -sg * d.x), vec3<f32>(b, sg + d.y * d.y * a, -d.y));
}
fn light_extent(l: Light, p: vec3<f32>) -> array<vec3<f32>, 2> {
    if (l.kind == 1u) {
        let r = tan(l.size * 0.5);
        let e = light_basis(vec3<f32>(l.x, l.y, l.z));
        return array<vec3<f32>, 2>(e[0] * r, e[1] * r);
    }
    if (l.kind == 3u || (l.kind == 0u && !(l.size > 0.0))) { return array<vec3<f32>, 2>(vec3<f32>(0.0), vec3<f32>(0.0)); }
    let len = light_length(light_offset(l, p));
    if (l.kind == 0u) {
        let r = light_divide(l.size * 0.5, len);
        let e = light_basis(light_over(light_offset(l, p), len));
        return array<vec3<f32>, 2>(e[0] * r, e[1] * r);
    }
    return array<vec3<f32>, 2>(light_over(vec3<f32>(l.ux, l.uy, l.uz), len), light_over(vec3<f32>(l.vx, l.vy, l.vz), len));
}
"
);

/// [`strength`] in WGSL, for `concat!` into the text of a node reading the lights' textures on its
/// port `light_textures`, only with the feature `light_textures`; without it nothing at all:
/// `fn $self.light_strength(l: Light, p: vec3<f32>) -> vec3<f32>`, and [`coordinates`].
macro_rules! light_textures_wgsl {
    () => {
        concat!(
            "
$with light_textures
",
            crate::edges::the_world::materials::pictures::numbered_wgsl!("light_textures", "light_texel"),
            "fn $self.light_coordinates(l: Light, d: vec3<f32>) -> vec2<f32> {
    let f = vec3<f32>(l.fx, l.fy, l.fz);
    let e = light_basis(f);
    let x = d.x * e[0].x + d.y * e[0].y + d.z * e[0].z;
    let y = d.x * e[1].x + d.y * e[1].y + d.z * e[1].z;
    let z = d.x * f.x + d.y * f.y + d.z * f.z;
    let n = abs(x) + abs(y) + abs(z);
    var on = vec2<f32>(light_divide(x, n), light_divide(y, n));
    if (z < 0.0) { on = (1.0 - abs(on.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), on >= vec2<f32>(0.0)); }
    return on * 0.5 + 0.5;
}
fn $self.light_strength(l: Light, p: vec3<f32>) -> vec3<f32> {
    let s = light_strength(l, p);
    if (l.texture == 0u) { return s; }
    let t = $self.light_texel(l.texture - 1u, $self.light_coordinates(l, -light_toward(l, p)), vec3<f32>(1.0));
    return vec3<f32>(s.x * t.x, s.y * t.y, s.z * t.z);
}
$end
"
        )
    };
}
pub(crate) use light_textures_wgsl;

/// Whether a light counts at a point ([`reaching`]), in WGSL:
/// `fn $self.counts(strength: vec3<f32>) -> bool`, asked of its strength there.
macro_rules! counts_wgsl {
    () => {
        "
fn $self.counts(strength: vec3<f32>) -> bool {
    let stops = clamp(i32($knob.faintest_light), -127, 126);
    return any(strength >= vec3<f32>(bitcast<f32>(u32(127 - stops) << 23u)));
}
"
    };
}
pub(crate) use counts_wgsl;

/// The same as [`ambient`] in WGSL, for a node whose port of lights is named `lights`:
/// `fn $self.ambient(first: vec3<f32>, weight: vec3<f32>) -> vec3<f32>`. It holds `crate::mean`'s
/// WGSL and [`counts_wgsl!`].
macro_rules! ambient_wgsl {
    () => {
        concat!(
            crate::mean::exact_wgsl!(),
            crate::edges::the_world::lighting::lights::counts_wgsl!(),
            "
fn $self.ambient(first: vec3<f32>, weight: vec3<f32>) -> vec3<f32> {
    var out = first;
    for (var k = 0; k < 3; k++) {
        var e: array<i32, 21>;
        var some = false;
        for (var i = 0u; i < $count.lights; i++) {
            let li = $any.lights(i);
            if (light_placed(li)) { continue; }
            let s = light_strength(li, vec3<f32>(0.0));
            if (!$self.counts(s)) { continue; }
            some = true;
            $self.exact_add(&e, weight[k] * s[k], 1);
        }
        if (some) {
            $self.exact_add(&e, first[k], 1);
            out[k] = $self.exact_sum(&e);
        }
    }
    return out;
}
"
        )
    };
}
pub(crate) use ambient_wgsl;

/// The same as [`summed`] in WGSL, for a node whose port of lights is named `$lights`:
/// `fn $self.light_sum(p: vec3<f32>, first: vec3<f32>, weight: vec3<f32> PARAMS) -> vec3<f32>`,
/// calling the node's own `fn $self.share(which: u32, li: Light, p: vec3<f32> PARAMS) -> vec3<f32>`
/// (`which` the light's index in the list), PARAMS (`", NAME: TYPE.."`) what a share is told
/// besides, handed on as `$args` (`", NAME.."`). It holds `crate::mean`'s WGSL, [`counts_wgsl!`]
/// and [`light_textures_wgsl!`].
macro_rules! sum_wgsl {
    ($lights:literal, $params:literal, $args:literal) => {
        concat!(
            crate::mean::exact_wgsl!(),
            crate::edges::the_world::lighting::lights::counts_wgsl!(),
            crate::edges::the_world::lighting::lights::light_textures_wgsl!(),
            "
// One channel after another: three exact sums live at once came out 1-2 steps high on some
// pixels on the GPU (NVIDIA, as pointers or by value; the CPU equal). A light's share is asked
// with the first channel and kept (the first 8; any further one asked again per channel).
fn $self.light_sum(p: vec3<f32>, first: vec3<f32>, weight: vec3<f32>", $params, ") -> vec3<f32> {
    var shares: array<vec3<f32>, 8>;
    var out = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        var e: array<i32, 21>;
        $self.exact_add(&e, first[k], 1);
        for (var i = 0u; i < $count.", $lights, "; i++) {
            let li = $any.", $lights, "(i);
$with light_textures
            let s = $self.light_strength(li, p);
$else
            let s = light_strength(li, p);
$end
            var share = shares[min(i, 7u)];
            if (k == 0 || i >= 8u) {
                share = vec3<f32>(0.0);
                if ($self.counts(s)) { share = $self.share(i, li, p", $args, "); }
                if (i < 8u) { shares[i] = share; }
            }
            if (share[k] != 0.0) { $self.exact_add(&e, weight[k] * s[k] * share[k], 1); }
        }
        out[k] = $self.exact_sum(&e);
    }
    return out;
}
"
        )
    };
}
pub(crate) use sum_wgsl;

/// The check that each light is of a kind there is and has the directions it needs, and that an
/// ambient one, which has none, names no texture.
const KINDS: DataCheck = DataCheck::of::<Value>("kinds", |_, words| {
    words.as_chunks::<{ Light::WORDS }>().0.iter().enumerate().find_map(|(k, w)| {
        let l = Light::read(w);
        let wrong = match w[0] {
            4.. => format!("is of kind {}, which there is not", w[0]),
            _ if l.kind == LightKind::Direction && l.at == [0.0; 3] => "shines from a direction and states none".into(),
            _ if l.kind == LightKind::Ambient && l.texture != 0 => "is ambient and names a texture".into(),
            _ if l.texture != 0 && l.facing == [0.0; 3] => "names a texture and no direction its middle shines along".into(),
            _ => return None,
        };
        Some(format!("light {k} {wrong}"))
    })
});

/// The check that a texture a light names is one of the world's map, of a node reading both.
pub(crate) const TEXTURED: DataCheck = DataCheck::beside::<Value, pictures::Value>("cast", |words, pictures| {
    let there = pictures::count(pictures);
    let named = words.as_chunks::<{ Light::WORDS }>().0.iter().map(|w| Light::read(w).texture as usize);
    named.enumerate().find(|(_, n)| *n > there).map(|(k, n)| format!("light {k} names texture {} of {there}", n - 1))
});

impl Element for Light {
    const CATEGORY: Category = Category::new("light list", "One light: its kind, place or direction, colour, intensity, extent and texture.");
    const WORDS: usize = 19;
    const CHECKS: &'static [DataCheck] = &[DataCheck::FINITE, KINDS, TEXTURED];
    const TYPES: &'static [ApiType] = &[ApiType { api: "wgsl", name: "Light", decls: DECL }];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        out.push(self.kind as u32);
        let fs = self.at.iter().chain(&self.colour).chain([&self.intensity, &self.size]).chain(&self.u).chain(&self.v);
        out.extend(fs.map(|f| f.to_bits()));
        out.push(self.texture);
        out.extend(self.facing.map(f32::to_bits));
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        let f = |i: usize| f32::from_bits(w[i]);
        let v = |i: usize| [f(i), f(i + 1), f(i + 2)];
        let kind = match w[0] {
            1 => LightKind::Direction,
            2 => LightKind::Area,
            3 => LightKind::Ambient,
            _ => LightKind::Point,
        };
        Light { kind, at: v(1), colour: v(4), intensity: f(7), size: f(8), u: v(9), v: v(12), texture: w[15], facing: v(16) }
    }
    const FIELDS: &'static [Field] = &[
        Field { name: "kind", word: 0, number: Number::U32 },
        Field { name: "x", word: 1, number: Number::F32 },
        Field { name: "y", word: 2, number: Number::F32 },
        Field { name: "z", word: 3, number: Number::F32 },
        Field { name: "r", word: 4, number: Number::F32 },
        Field { name: "g", word: 5, number: Number::F32 },
        Field { name: "b", word: 6, number: Number::F32 },
        Field { name: "intensity", word: 7, number: Number::F32 },
        Field { name: "size", word: 8, number: Number::F32 },
        Field { name: "ux", word: 9, number: Number::F32 },
        Field { name: "uy", word: 10, number: Number::F32 },
        Field { name: "uz", word: 11, number: Number::F32 },
        Field { name: "vx", word: 12, number: Number::F32 },
        Field { name: "vy", word: 13, number: Number::F32 },
        Field { name: "vz", word: 14, number: Number::F32 },
        Field { name: "texture", word: 15, number: Number::U32 },
        Field { name: "fx", word: 16, number: Number::F32 },
        Field { name: "fy", word: 17, number: Number::F32 },
        Field { name: "fz", word: 18, number: Number::F32 },
    ];
    /// Per word, its rounding steps (kinds: the kind, the place or direction, the strength,
    /// the extent, the texture and the way it faces).
    const MEASURE: Option<fn(&Self, &Self) -> Vec<Difference>> = Some(|a, b| {
        let (mut x, mut y) = (vec![], vec![]);
        a.write(&mut x);
        b.write(&mut y);
        (0..Self::WORDS)
            .filter(|&i| x[i] != y[i])
            .map(|i| match i {
                0 => Difference { kind: "kind", steps: None },
                15 => Difference { kind: "texture", steps: None },
                _ => {
                    let kind = match i {
                        1..=3 => "place",
                        4..=7 => "strength",
                        16.. => "facing",
                        _ => "extent",
                    };
                    let steps = mr_core::math::rounding_steps(f32::from_bits(x[i]), f32::from_bits(y[i]));
                    Difference { kind, steps: Some(steps) }
                }
            })
            .collect()
    });
}

/// A world's lights each value: the sun of its day ([`day::feed`]), its ambient light
/// ([`super::sky::Lighting::AMBIENT`]) and then the lights it states beside them
/// ([`super::super::Own::beside`]), the list as long as they make it.
pub fn feed<W: crate::edges::the_world::Own>(values: &[f64]) -> crate::Feed {
    let mut sun = day::feed(values);
    let mut value = 0;
    Box::new(move || {
        let mut words = sun();
        W::AMBIENT.write(&mut words);
        W::beside(value).iter().for_each(|l| l.write(&mut words));
        value += 1;
        words
    })
}

/// Lights use their extent where one has a size (a direction light's disc, a point's, an area
/// light) and their textures where one names one.
pub(crate) fn uses() -> crate::Uses {
    let features = |words: &[u32]| -> Vec<&'static str> {
        let all: Vec<Light> = words.as_chunks::<{ Light::WORDS }>().0.iter().map(|w| Light::read(w)).collect();
        let sized = all.iter().any(|l| l.size > 0.0 || l.kind == LightKind::Area);
        let textured = all.iter().any(|l| l.texture != 0);
        sized.then_some(EXTENT.name).into_iter().chain(textured.then_some(LIGHT_TEXTURES.name)).collect()
    };
    crate::Uses { ty: port(mr_core::PortRole::UNNAMED).ty, features }
}

/// A port carrying lights; stored, one `Light` per item, declaring [`WGSL`].
pub fn port(role: impl Role) -> Port {
    crate::edges::the_world::stated(list::port::<Light>(role), None)
        .category(Category::new("light list", "A world's lights: points, directions, areas and ambient light."))
        .code("wgsl", WGSL)
}

/// A port of a shader reading the world's lights (`lighting.lights`) and drawing on the
/// functions of a light in WGSL: declaring [`WGSL`]. A texture a light names and the map has not
/// tints it nowhere ([`strength`]).
pub fn reading(role: impl Role) -> Port {
    crate::edges::the_world::port(role).reads("lighting.lights").code("wgsl", WGSL).goes_on(TEXTURED, "that light alike every way")
}

/// [`reading`], of a shader casting rays across each light's extent only with [`EXTENT`]: the
/// lights read with it, declaring the feature.
pub fn across(role: impl Role) -> Port {
    reading(role).reads_with("lighting.lights", EXTENT)
}

/// The port of the world's texture map its lights shine through, of a node taking a light's
/// strength ([`Lit::of`]): only with [`LIGHT_TEXTURES`].
pub(crate) fn textures_port(role: impl Role) -> Port {
    crate::edges::the_world::port(role).reads("materials.pictures").only_with(LIGHT_TEXTURES).optional().goes_on(pictures::THERE, "no texture on that side")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What falls on every face alike has one home, the list: no shipped world's sky holds a part
    /// common to its six sides, and each world's list holds one ambient light that shines.
    #[test]
    fn every_world_states_its_ambient_light_in_its_list_alone() {
        for (name, world) in crate::worlds() {
            let fed = |path: &str| (world.feed)(path).map(|new| new(&world.defaults())).unwrap_or_else(|| panic!("{name} feeds no {path}"))();
            let sides = super::super::sky::Lights::of(&fed("lighting.sky")).sides;
            assert_eq!(sides.into_iter().fold(f32::INFINITY, f32::min), 0.0, "{name}: {sides:?}");
            let list = fed("lighting.lights");
            let (lights, rest) = list.as_chunks::<{ Light::WORDS }>();
            assert!(rest.is_empty());
            let ambient = lights.iter().map(|w| Light::read(w)).filter(|l| l.kind == LightKind::Ambient);
            assert!(matches!(ambient.collect::<Vec<_>>()[..], [l] if l.strength().iter().any(|&c| c > 0.0)), "{name}");
        }
    }

    #[test]
    fn a_light_is_read_back_from_its_stored_form() {
        let l = Light { size: 0.125, ..Light::area([1.0, 2.0, 3.0], [0.5, 0.25, 1.0], 4.0, [1.0, 0.0, 0.0], [0.0, 0.0, 2.0]).textured(2, [0.0, 1.0, 0.0]) };
        let mut w = vec![];
        l.write(&mut w);
        assert_eq!((w.len(), Light::read(&w)), (Light::WORDS, l));
    }

    /// At a threshold of 2^-n a light just reaching it, in one colour, counts; one a step below,
    /// a point light's falling off below it and one of no strength add nothing and their share
    /// (its rays) is never asked.
    #[test]
    fn a_light_counts_from_the_threshold_on_and_a_fainter_one_is_never_asked() {
        for stops in [4, 16, 24] {
            let least = 0.5f32.powi(stops);
            let toward = |s: Vec3| Light::direction([0.0, 1.0, 0.0], s, 1.0, 0.0);
            let list = [
                toward([least.next_down(); 3]),
                toward([0.0, least, 0.0]),
                Light::point([0.0, 2.0, 0.0], [4.0; 3], least),
                Light::point([0.0, 2.0, 0.0], [4.0; 3], least.next_down()),
                toward([0.0; 3]),
            ];
            let mut asked = vec![];
            let sum = summed([0.0; 3], [1.0; 3], &list, [0.0; 3], least, |i, l| {
                asked.push((i, *l));
                [1.0; 3]
            });
            assert_eq!((sum, asked), ([least, 2.0 * least, least], vec![(1, list[1]), (2, list[2])]), "{stops} stops");
        }
    }

    #[test]
    fn the_threshold_is_the_views_knob_in_whole_stops_beyond_its_range_too() {
        let at = |n| faintest(&mr_core::Knobs { recompiling: vec![("faintest_light", n)], ..Default::default() });
        for (n, stops) in [(16.0, 16), (24.0, 24), (30.0, 30), (0.0, 0), (-3.0, -3), (500.0, 126)] {
            assert_eq!(at(n), 0.5f32.powi(stops), "{n}");
        }
    }

    #[test]
    fn each_kind_states_its_direction_reach_strength_and_extent_from_a_point() {
        let p = [1.0, 0.0, 0.0];
        let d = Light::direction([0.0, 1.0, 0.0], [0.5; 3], 1.0, 0.0);
        assert_eq!((toward(&d, p), reach(&d, p, 7.0), strength(&d, p, None), extent(&d, p)), ([0.0, 1.0, 0.0], 7.0, [0.5; 3], ([0.0; 3], [0.0; 3])));
        let s = Light::point([1.0, 2.0, 0.0], [1.0; 3], 4.0);
        assert_eq!((toward(&s, p), reach(&s, p, 1.0), strength(&s, p, None), extent(&s, p)), ([0.0, 1.0, 0.0], 2.0, [1.0; 3], ([0.0; 3], [0.0; 3])));
        let a = Light { kind: LightKind::Area, u: [0.5, 0.0, 0.0], v: [0.0, 0.0, 1.0], ..s };
        assert_eq!(extent(&a, p), ([0.25, 0.0, 0.0], [0.0, 0.0, 0.5]));
        let wide = Light { size: 0.5, ..d };
        let (u, v) = extent(&wide, p);
        let r = 0.25f32.tan();
        assert_eq!((u, v), (basis(d.at).0.map(|c| c * r), basis(d.at).1.map(|c| c * r)));
    }

    /// A point of diameter 1 at distance 2 is a disc of radius 1/2 there, square to the way to it
    /// from wherever it is seen: half a radius of 1/4 per unit of the way. An ambient light comes
    /// from no place, as strong everywhere.
    #[test]
    fn a_point_with_a_diameter_is_a_disc_square_to_the_way_to_it() {
        let lamp = Light::point([1.0, 2.0, 0.0], [1.0; 3], 4.0).wide(1.0);
        for p in [[1.0, 0.0, 0.0], [3.0, 2.0, 0.0], [1.0, 2.0, 2.0]] {
            let (d, (u, v)) = (toward(&lamp, p), extent(&lamp, p));
            let dot = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            assert_eq!([dot(u, u), dot(v, v), dot(u, v), dot(u, d), dot(v, d)], [0.0625, 0.0625, 0.0, 0.0, 0.0], "from {p:?}");
        }
        assert_eq!((shape(&lamp), radius(&lamp)), (Shape::Disc, 0.5));
        let sky = Light::ambient([0.5, 0.25, 1.0], 0.5);
        for p in [[0.0; 3], [7.0, -2.0, 9.0]] {
            assert_eq!((strength(&sky, p, None), reach(&sky, p, 7.0), extent(&sky, p)), ([0.25, 0.125, 0.5], 0.0, ([0.0; 3], [0.0; 3])));
        }
    }

    /// Of two texels side by side, dark and (1, 1/2, 1/4), a light facing +z lights the half of
    /// everything its axis u points to ([`basis`] of +z: u = +x) and none of the other half,
    /// forward and backward alike; without the textures, and naming one the map does not hold, it
    /// shines every way.
    #[test]
    fn a_texture_of_two_halves_one_dark_lights_one_side() {
        let halves = Picture { size: [2, 1], texels: vec![[0.0; 3], [1.0, 0.5, 0.25]] };
        let map = Textures::packed(&[Picture { size: [1, 1], texels: vec![[0.75; 3]] }, halves], &[]);
        let at = |number| Light::point([0.0; 3], [1.0; 3], 4.0).textured(number, [0.0, 0.0, 1.0]);
        for z in [-1.5, 0.0, 1.5] {
            // At distance 2 or 2.5 in the plane x z.
            let p = |x: f32| [x, 0.0, z];
            let full = strength(&at(1), p(2.0), None);
            assert_eq!(strength(&at(1), p(2.0), Some(&map)), [full[0], full[0] * 0.5, full[0] * 0.25], "z {z}");
            assert_eq!(strength(&at(1), p(-2.0), Some(&map)), [0.0; 3], "z {z}");
            assert_eq!(strength(&at(7), p(-2.0), Some(&map)), full, "a texture the map does not hold");
        }
        // The dark half counts nowhere, so nothing is asked of it.
        let pictures: pictures::Value = std::sync::Arc::new(map);
        let list = [at(1)];
        assert_eq!(reaching(Lit::of(&list, Some(&pictures)), [-2.0, 0.0, 0.0], 0.0625).count(), 0);
        assert_eq!(reaching(Lit::of(&list, Some(&pictures)), [2.0, 0.0, 0.0], 0.0625).count(), 1);
    }

    /// Every texel of a sphere's texture is read back by the direction it was made for, whatever
    /// way the light faces.
    #[test]
    fn a_texture_is_read_where_it_was_made() {
        for facing in [[0.0, 0.0, 1.0], [0.0, -1.0, 0.0], unit([0.3, -0.8, 0.5])] {
            let (u, v) = basis(facing);
            let map = Textures::packed(&[sphere(16, |d| d.map(|c| c * 0.5 + 0.5))], &[]);
            let light = Light::point([0.0; 3], [1.0; 3], 1.0).textured(0, facing);
            for d in &map.map.texels {
                let [x, y, z] = d.map(|c| c * 2.0 - 1.0);
                let way = unit([0, 1, 2].map(|k| x * u[k] + y * v[k] + z * facing[k]));
                assert_eq!(map.numbered(0, coordinates(&light, way)), Some(*d), "facing {facing:?} along {way:?}");
            }
        }
    }

    /// A cone 90 degrees from side to side is lit along its middle and 40 degrees off it, dark 50
    /// off it and behind; with a softness of 30 degrees, half way in it is half lit (the smooth
    /// step's middle).
    #[test]
    fn a_cone_is_lit_within_its_angle() {
        let map = |softness: f32| Textures::packed(&[cone(256, 90f32.to_radians(), softness.to_radians())], &[]);
        let light = Light::point([0.0; 3], [1.0; 3], 1.0).textured(0, [0.0, -1.0, 0.0]);
        let off = |t: &Textures, degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            t.numbered(0, coordinates(&light, [s, -c, 0.0])).expect("a texel")[1]
        };
        let hard = map(0.0);
        assert_eq!([0.0, 40.0, 50.0, 90.0, 180.0].map(|d| off(&hard, d)), [1.0, 1.0, 0.0, 0.0, 0.0]);
        let soft = map(30.0);
        assert_eq!([0.0, 10.0, 50.0].map(|d| off(&soft, d)), [1.0, 1.0, 0.0]);
        assert!((off(&soft, 30.0) - 0.5).abs() < 0.05, "{}", off(&soft, 30.0));
    }

    #[test]
    #[should_panic(expected = "an ambient light has no direction")]
    fn an_ambient_light_is_refused_a_texture() {
        let _ = Light::ambient([1.0; 3], 1.0).textured(0, [0.0, 1.0, 0.0]);
    }
}
