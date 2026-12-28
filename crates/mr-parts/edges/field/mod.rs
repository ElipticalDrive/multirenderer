//! A field: one value per index of a grid, row by row, such as one per pixel of an image. Its
//! grid is the one its writer states (from a size, see `size`); the value holds only the
//! values. One generic type: each value type makes a distinct edge type (`Field<Rgb>` and
//! `Field<u32>` never bind to each other), and what is written here is written once for all
//! of them.
pub use crate::divide;
pub mod knobs;
pub mod focus;
pub(crate) mod history;
pub mod map;
pub use crate::mean;
pub mod window;

use std::sync::Arc;

use crate::bands::{BANDS, Interleaved, bands};
use crate::image::{Rgb, Rgb8, Seen};
use mr_core::{Across, Category, Cells, Element, Family, Io, Parts, Port, Role, Split, Stored, split::joined};

#[derive(Clone, Debug, PartialEq)]
pub struct Field<T> {
    /// Row by row from the top left.
    pub values: Vec<T>,
}

impl<T> Field<T> {
    /// What a function over a grid writes in the call `io` sees: `f` called for each index of
    /// the cells it covers ([`mr_core::Io::places`]). Its values are those cells' only; the
    /// system joins the shares of a split node into the whole grid.
    pub(crate) fn from_fn(io: &Io, mut f: impl FnMut([u32; 2]) -> T) -> Field<T> {
        let mut values = Vec::with_capacity(io.count());
        io.places().for_each(|px| values.push(f(px)));
        Field { values }
    }
}

/// What a field edge of value type `T` carries.
pub type Value<T> = Arc<Field<T>>;

/// What is asked over a field's edge: the value of each cell.
pub trait Each<E> {
    /// The value at the caller's own cell: asked once, called per cell in any order.
    fn own(&self) -> impl Fn([u32; 2]) -> E + Sync;
}

/// A finished field read by its cells, over the grid of the call reading it.
pub struct Read<'a, E> {
    values: &'a [E],
    width: usize,
}

impl<E: Copy + Sync> Each<E> for Read<'_, E> {
    #[inline]
    fn own(&self) -> impl Fn([u32; 2]) -> E + Sync {
        move |px| self.values[px[1] as usize * self.width + px[0] as usize]
    }
}

impl<E: Copy + Send + Sync + 'static> crate::formed::Taken for Value<E> {
    type As<'a> = Read<'a, E>;
    #[inline]
    fn taken<'a>(io: &'a Io, v: &'a Value<E>) -> Read<'a, E> {
        Read { values: &v.values, width: io.extent[0] as usize }
    }
}

/// A closure run over every cell of the grid a call covers, into a buffer.
impl<E, C: Fn([u32; 2]) -> E> crate::formed::Given<C> for Value<E> {
    #[inline]
    fn made(io: &Io, closure: C) -> Value<E> {
        Arc::new(Field::from_fn(io, closure))
    }
}

/// The one cell `0` of a field, where its reader runs inside the loop of its writer: the value
/// its writer made for the cell both are at.
pub struct Cell<'a, E>(&'a E);

impl<E: Copy + Sync> Each<E> for Cell<'_, E> {
    #[inline]
    fn own(&self) -> impl Fn([u32; 2]) -> E + Sync {
        move |_| *self.0
    }
}

/// The field asked at the cell holding `e`, for scalar code built together.
#[inline]
pub fn own<E>(e: &E) -> Cell<'_, E> {
    Cell(e)
}

/// What a field is, of whatever elements.
const FIELD: Category = Category::new("field", "One value per cell of a grid, row by row.");

/// A port carrying fields of `T`; stored, an array of `T`'s element, row by row. Scalar code
/// built together reads it with [`at`] and [`len`] and writes it with [`collect`] and
/// [`scattered`].
pub fn port<T: Element>(role: impl Role) -> Port {
    Port::of::<Value<T>>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back().category(FIELD.of(const { &T::CATEGORY })).code("scalar", concat!(module_path!(), "::{at, len, collect, scattered, own}")).stored(Stored {
        types: T::TYPES,
        shared: T::SHARED,
        measure: mr_core::measure_of::<T>(),
        fields: T::FIELDS,
        checks: Some(T::CHECKS),
        form: T::FORM.map(|knobs| mr_core::Form { name: T::SHARED.unwrap_or(std::any::type_name::<T>()), apply: form::<T>, knobs, lacks: T::FORM_LACKS, leaves: T::FORM_LEAVES }),
        combine: T::COMBINE,
        ..Stored::new(T::WORDS, upload::<T>, download::<T>)
    }).splits::<Field<T>>().splits::<Interleaved<Field<T>>>().generators(T::GENERATORS)
}

/// How a field divides: in [`bands`], or its rows dealt out in turn ([`Interleaved`]). A piece
/// reads any distance into its neighbours: the piece a cell lies in answers for it.
impl<T: Element> Split for Field<T> {
    const NAME: &'static str = BANDS;
    type Value = Value<T>;
    type Piece = Value<T>;
    const REACH: Across = Across::Anywhere;
    fn count(v: &Value<T>) -> usize {
        v.values.len()
    }
    fn shares(extent: [u32; 2], members: usize) -> Vec<Cells> {
        bands(extent, members)
    }
    fn piece(v: &Value<T>, cells: &Cells) -> Value<T> {
        Arc::new(Field { values: cells.of(&v.values, 1).flat_map(copies).collect() })
    }
    fn join(pieces: Vec<(Cells, Value<T>)>, _: Option<Value<T>>) -> Value<T> {
        let own = |piece| Arc::try_unwrap(piece).map_or_else(|held: Value<T>| copies(&held.values).collect(), |own| own.values);
        Arc::new(Field { values: joined(pieces.into_iter().map(|(cells, p)| (cells, own(p))).collect(), 1) })
    }
}

/// The elements `of` again, each through its words.
fn copies<T: Element>(of: &[T]) -> impl Iterator<Item = T> {
    let mut words = Vec::with_capacity(T::WORDS);
    of.iter().map(move |e| {
        words.clear();
        e.write(&mut words);
        T::read(&words)
    })
}

/// The port of the fields of family `F`'s elements holding the parts set in `held` (the family's
/// own: [`Family::port`]), stating them.
fn parted_variant<F: Family>(held: mr_core::PartBits) -> Port {
    F::port(held).category(FIELD.of(const { &F::CATEGORY })).parts(Parts { parts: F::PARTS, variant: mr_core::variant(parted_variant::<F>), stated: &[], members: false, input_knobs: &[] })
}

/// A port carrying fields of the elements of family `F` (as declared: holding no part): each
/// edge's value holds the parts its readers read ([`mr_core::Parts`]), its elements those of `F`
/// holding them.
pub(crate) fn parted<F: Family>(role: impl Role) -> Port {
    Port { name: role.name(), ..parted_variant::<F>(0) }
}

/// The value at index `i` of `values`, a field's, at any index: past their end the default, a
/// field read so being handed over as it is, of whatever size (a late one, one written over
/// another grid). The scalar side of `$any.PORT(i)` in WGSL.
#[inline]
pub fn any<T: Copy + Default>(values: &[T], i: usize) -> T {
    values.get(i).copied().unwrap_or_default()
}

/// The value of the pixel `d` away from `px` in an image `size` large, the pixel clamped to
/// the image (a border pixel repeats outward), read by [`any`]. The scalar side of
/// `clamped_px` in WGSL.
#[inline]
pub fn clamped_at<T: Copy + Default>(values: &[T], px: [u32; 2], d: [i32; 2], size: [u32; 2]) -> T {
    any(values, clamped_index(px, d, size))
}

/// The index of the pixel [`clamped_at`] reads.
#[inline]
fn clamped_index(px: [u32; 2], d: [i32; 2], size: [u32; 2]) -> usize {
    let near = |p: u32, d: i32, n: u32| (p as i32 + d).clamp(0, n as i32 - 1) as u32;
    let (x, y) = (near(px[0], d[0], size[0]), near(px[1], d[1], size[1]));
    (y * size[0] + x) as usize
}

/// The WGSL of [`clamped_at`] over a colour field read at any index, its input port named
/// `$port`: `fn $self.at(px, dx, dy, screen) -> vec3<f32>`, the colour `dx`, `dy` away from `px`
/// clamped to the image, black past the field's end.
macro_rules! clamped_wgsl {
    ($port:literal) => {
        concat!(
            "fn $self.at(px: vec2<u32>, dx: i32, dy: i32, screen: vec2<u32>) -> vec3<f32> {\n",
            "    let q = clamped_px(px, vec2<i32>(dx, dy), screen);\n",
            "    let c = $any.", $port, "(q.y * screen.x + q.x);\n",
            "    return vec3<f32>(c.x, c.y, c.z);\n",
            "}\n"
        )
    };
}
pub(crate) use clamped_wgsl;

/// The family's luma weights of red, green and blue.
const LUMA: [f32; 3] = [0.299, 0.587, 0.114];

/// The luma of colour `c`, 0.299 r + 0.587 g + 0.114 b ([`LUMA`]), added in this order.
/// The scalar side of [`luma_wgsl!`].
#[inline]
pub(crate) fn luma(c: crate::image::Rgb) -> f32 {
    LUMA[0] * c[0] + LUMA[1] * c[1] + LUMA[2] * c[2]
}

/// The WGSL of [`luma`] at a pixel of a colour field read at any index, its input port named
/// `$port`: `fn $self.luma(px, dx, dy, screen) -> f32`, the luma of `$self.at` (with
/// [`clamped_wgsl!`]).
macro_rules! luma_wgsl {
    ($port:literal) => {
        concat!(
            $crate::edges::field::clamped_wgsl!($port),
            "fn $self.luma(px: vec2<u32>, dx: i32, dy: i32, screen: vec2<u32>) -> f32 {\n",
            "    let c = $self.at(px, dx, dy, screen);\n",
            "    return 0.299 * c.x + 0.587 * c.y + 0.114 * c.z;\n",
            "}\n"
        )
    };
}
pub(crate) use luma_wgsl;

/// The whole luma level of colour `c`: `floor(255 luma)` held to 0 ..= 255. The scalar side of
/// [`level_wgsl!`].
#[inline]
pub fn level(c: crate::image::Rgb) -> i32 {
    (luma(c) * 255.0).floor().clamp(0.0, 255.0) as i32
}

/// The value at index `i` of a whole grid's field.
#[inline]
pub fn at<T>(v: &Value<T>, i: usize) -> &T {
    &v.values[i]
}

/// Its number of values.
#[inline]
pub fn len<T>(v: &Value<T>) -> usize {
    v.values.len()
}

/// A scatter's field over a grid of `extent`: at each index what `f` says landed there, else
/// the element of zero words (what a device's cleared grid reads as).
#[inline]
pub fn scattered<T: Element>(extent: [u32; 2], mut f: impl FnMut(u32) -> Option<T>) -> Value<T> {
    let zero = vec![0; T::WORDS];
    let n = extent[0] * extent[1];
    Arc::new(Field { values: (0..n).map(|k| f(k).unwrap_or_else(|| T::read(&zero))).collect() })
}

/// The field of `values`, one per index written, in order.
#[inline]
pub fn collect<T>(values: Vec<T>) -> Value<T> {
    Arc::new(Field { values })
}

/// Every value of the field `v` in the form of `T` ([`mr_core::Element::FORM`]), by `code`, an
/// API's code of it putting one element in the form; in place where nothing else holds it.
fn form<T: Element>(v: &mut mr_core::Value, knobs: &[f64], code: mr_core::NativeForm) {
    let v = v.downcast_mut::<Value<T>>().expect("a field of its type");
    let formed = |mut e: T| {
        code(&mut e, knobs);
        e
    };
    match Arc::get_mut(v) {
        Some(f) => f.values = std::mem::take(&mut f.values).into_iter().map(formed).collect(),
        None => {
            *v = Arc::new(Field { values: copies(&v.values).map(formed).collect() });
        }
    }
}

fn upload<T: Element>(v: &mr_core::Value) -> Vec<u32> {
    let f = v.downcast_ref::<Value<T>>().expect("a field of its type");
    let mut out = Vec::with_capacity(f.values.len() * T::WORDS);
    f.values.iter().for_each(|e| e.write(&mut out));
    out
}

fn download<T: Element>(words: &[u32], reuse: Option<mr_core::Value>, _: mr_core::PartBits) -> mr_core::Value {
    let values = words.chunks_exact(T::WORDS).map(T::read);
    if let Some(mut old) = reuse
        && let Some(f) = old.downcast_mut::<Value<T>>().and_then(Arc::get_mut)
    {
        f.values.clear();
        f.values.extend(values);
        return old;
    }
    Box::new(Arc::new(Field { values: values.collect() }) as Value<T>)
}

/// What is seen of a field of colours of element `T` over a grid of `extent`, in its stored form:
/// each element's colour.
fn seen<T: Element + Into<Rgb>>(words: &[u32], [w, h]: [u32; 2]) -> Option<Seen<'_>> {
    let fills = words.len() == w as usize * h as usize * T::WORDS;
    let colours = words.chunks_exact(T::WORDS).map(|e| T::read(e).into());
    fills.then(|| Seen { w, h, colours: Box::new(colours) })
}

/// A colour's own red, green and blue: what [`seen`] gives of it.
const SHOWN: &[(&str, &str)] = &[(
    "wgsl",
    "fn shown(at: u32) -> vec3<f32> {\n    \
     return vec3<f32>(bitcast<f32>(words[at]), bitcast<f32>(words[at + 1u]), bitcast<f32>(words[at + 2u]));\n}\n",
)];

/// What [`seen`] gives of a colour of 8 bits, one word.
const SHOWN_8: &[(&str, &str)] = &[(
    "wgsl",
    "fn shown(at: u32) -> vec3<f32> {\n    \
     let w = words[at];\n    \
     return vec3<f32>(vec3<u32>(w, w >> 8u, w >> 16u) & vec3<u32>(255u)) / 255.0;\n}\n",
)];

/// The observer of the fields of `T`, showing one element by `code`.
fn observer<T: Element + Into<Rgb>>(code: &'static [(&'static str, &'static str)]) -> crate::Observer {
    crate::Observer { ty: std::any::TypeId::of::<Value<T>>(), seen: seen::<T>, code }
}

/// The type as declared here: of a colour. A field of an element of another edge type's is declared
/// by that type, which has it ([`crate::EdgeType::grid_of`]).
pub fn edge_type() -> crate::EdgeType {
    let observers = vec![observer::<Rgb>(SHOWN), observer::<Rgb8>(SHOWN_8)];
    crate::EdgeType { observers, ..crate::EdgeType::of(port::<Rgb>) }
}

impl crate::EdgeType {
    /// It, stating also grids of `T`, an element of its own.
    pub(crate) fn grid_of<T: Element>(self) -> crate::EdgeType {
        self.and(port::<T>(mr_core::PortRole::UNNAMED))
    }

    /// It, stating also grids of the elements of `F`, a family of its own.
    pub(crate) fn grid_of_family<F: Family>(self) -> crate::EdgeType {
        self.and(parted::<F>(mr_core::PortRole::UNNAMED))
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    /// Of packed words, red in the low byte, then green, then blue, each level over 255 in linear
    /// light; the high byte unseen; words not filling the grid are not seen.
    #[test]
    fn packed_words_are_seen_as_their_levels_of_linear_light() {
        let words = [0x0000_00ff, 0x00ff_8000, 0xab33_2211, 0];
        let colours: Vec<Rgb> = seen::<Rgb8>(&words, [2, 2]).expect("a filled grid").colours.collect();
        let of = |r: f32, g: f32, b: f32| Rgb([r / 255.0, g / 255.0, b / 255.0]);
        let stated = [of(255.0, 0.0, 0.0), of(0.0, 128.0, 255.0), of(17.0, 34.0, 51.0), of(0.0, 0.0, 0.0)];
        assert_eq!(colours, stated);
        assert!(seen::<Rgb8>(&words[..3], [2, 2]).is_none());
    }
}
