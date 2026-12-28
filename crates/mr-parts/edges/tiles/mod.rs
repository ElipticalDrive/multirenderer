//! A set of screen tiles: rectangles of pixels `[x0, x1) x [y0, y1)`, none empty.
use mr_core::{ApiType, Category, DataCheck, Element, Field, Number, Port, Role};

use crate::list;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

impl Tile {
    /// Its pixels, one past the last in each direction.
    pub fn size(&self) -> [u32; 2] {
        [self.x1 - self.x0, self.y1 - self.y0]
    }
    /// Its quarters (halves for a tile one pixel wide or high), none empty: split at the middle,
    /// rounded up, in x and in y.
    pub(crate) fn quarters(&self) -> impl Iterator<Item = Tile> {
        let (xm, ym) = ((self.x0 + self.x1).div_ceil(2), (self.y0 + self.y1).div_ceil(2));
        let t = *self;
        [(t.x0, xm), (xm, t.x1)]
            .into_iter()
            .flat_map(move |(x0, x1)| [(t.y0, ym), (ym, t.y1)].map(|(y0, y1)| Tile { x0, y0, x1, y1 }))
            .filter(|q| q.x0 < q.x1 && q.y0 < q.y1)
    }
}

/// What a tiles edge carries: this frame's (or round's) set.
pub type Value = list::Value<Tile>;

const WGSL: &str = "struct Tile { x0: u32, y0: u32, x1: u32, y1: u32 }\n";

impl Element for Tile {
    const CATEGORY: Category = Category::new(
        "tiles",
        "Rectangles of the frame's points, none empty.",
    );
    const WORDS: usize = 4;
    const CHECKS: &'static [DataCheck] = &[DataCheck::of::<Value>("filled", |_, words| {
        let empty = words.as_chunks::<4>().0.iter().position(|t| t[0] >= t[2] || t[1] >= t[3])?;
        Some(format!("tile {empty} holds no point"))
    })];
    /// A tile's rectangle: `x0 y0` its first pixel, `x1 y1` one past the last.
    const FIELDS: &'static [Field] = &[
        Field { name: "x0", word: 0, number: Number::U32 },
        Field { name: "y0", word: 1, number: Number::U32 },
        Field { name: "x1", word: 2, number: Number::U32 },
        Field { name: "y1", word: 3, number: Number::U32 },
    ];
    const TYPES: &'static [ApiType] = &[ApiType { api: "wgsl", name: "Tile", decls: WGSL }];
    /// The whole frame cut up, and only the tiles still to ask, some of the frame left out.
    const GENERATORS: &'static [&'static str] = &["frame_tiles"];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        out.extend([self.x0, self.y0, self.x1, self.y1]);
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        Tile { x0: w[0], y0: w[1], x1: w[2], y1: w[3] }
    }
}

/// A port carrying tiles: a [`list`] of them.
pub fn port(role: impl Role) -> Port {
    list::port::<Tile>(role).code("scalar", list::CODE)
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}

/// The generators this type supplies: components making its values for the checks of its
/// readers (and for tests stating structures), one directory each under `generators/`, found and
/// listed in the library by the build as the components are.
pub mod generators {
    include!(concat!(env!("OUT_DIR"), "/generators/tiles.rs"));
}
