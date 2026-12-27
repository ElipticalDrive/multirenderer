//! The light arriving at a point of a surface from other surfaces and past them from the sky, per
//! colour, by whatever technique finds it: what the surface, whatever its own colour, gives back
//! times that colour, beside the light it takes from the lights and the sky's side. An open
//! function, asked at any point (already off the face it lies on) with the orientation of the
//! surface there.
use std::sync::Arc;

use crate::featured::LIGHT_ARRIVING;
use crate::indirect::Indirect;
use crate::passed;
use mr_core::{
    ApiType, Category, Difference, EdgeFn, Element, ElementPart, Field, Io, Number, OutputRole, Port, Role,
    TypePart, math::rounding_steps,
};

/// [`crate::featured::BOUNCES`] as a member of the set of features a node is made with.
pub struct Bounced;

impl ElementPart for Bounced {
    const PART: TypePart = crate::featured::part(crate::featured::BOUNCES);
    type Value = ();
    const NONE: () = ();
}

/// What an edge of arriving light answers, as a provider writes it.
pub trait Arriving {
    /// The light arriving at `p` off a surface oriented `n`, per colour, for pixel `px` (what a
    /// technique drawing its rays draws them by).
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3];
}

/// [`Arriving`] as code of every API gives and calls it.
const FUNCTIONS: &[EdgeFn] = &[EdgeFn::closure("arriving", &[("p", passed::TRIPLE), ("n", passed::TRIPLE), ("px", passed::PIXEL)], passed::TRIPLE)];

/// What an edge of arriving light carries.
pub type Value = Arc<dyn Arriving + Send + Sync>;

/// A reference to one is asked (code built together holds its providers' values so).
impl<T: Arriving + ?Sized> Arriving for &T {
    #[inline]
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        (**self).arriving(p, n, px)
    }
}

/// Its dynamic form: each call counted.
impl<T: Arriving> Arriving for Indirect<T> {
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        self.tick();
        self.0.arriving(p, n, px)
    }
}

/// The light carried, as its dynamic form (scalar code calling it at run time).
#[inline]
pub fn open(v: &Value) -> &(dyn Arriving + Send + Sync + 'static) {
    &**v
}

/// Hands `v`, a provider's own value (what its element function makes), over on output `port` as
/// its dynamic form.
#[inline]
pub fn put<T: Arriving + Send + Sync + 'static>(io: &mut Io, port: impl OutputRole, v: T) {
    io.write::<Value>(port, Arc::new(Indirect(v, io.open_calls().clone())));
}

/// A port carrying the light arriving from other surfaces. It states no empty value: light nobody
/// finds is not none, so it is never carried late.
pub fn port(role: impl Role) -> Port {
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
        .code("scalar", concat!(module_path!(), "::{open}"))
        .functions(FUNCTIONS)
        .category(Category::new("arriving light", "Asked at a point of a surface, the light arriving there from other surfaces.").carrying(&[LIGHT_ARRIVING]))
        .generators(&["told_arriving"])
}

/// What a reader was answered at one point, stored (for probes comparing them).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample(pub [f32; 3]);

impl Element for Sample {
    const CATEGORY: Category = Category::new("sampled arriving light", "The light said to arrive at one point.");
    const WORDS: usize = 3;
    const FIELDS: &'static [Field] = &[
        Field { name: "r", word: 0, number: Number::F32 },
        Field { name: "g", word: 1, number: Number::F32 },
        Field { name: "b", word: 2, number: Number::F32 },
    ];
    const TYPES: &'static [ApiType] = &[ApiType { api: "wgsl", name: "ArrivingSample", decls: "struct ArrivingSample { r: f32, g: f32, b: f32 }\n" }];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        out.extend(self.0.map(f32::to_bits));
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        Sample([w[0], w[1], w[2]].map(f32::from_bits))
    }
    /// The furthest of its colours, in its rounding steps.
    const MEASURE: Option<fn(&Self, &Self) -> Vec<Difference>> = Some(|a, b| {
        let differ = a.0.into_iter().zip(b.0).filter(|(x, y)| x.to_bits() != y.to_bits());
        differ.map(|(x, y)| rounding_steps(x, y)).max().map(|s| Difference { kind: "arriving", steps: Some(s) }).into_iter().collect()
    });
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port).grid_of::<Sample>()
}

/// The generators this type supplies: components making its values for the checks of its
/// readers (and for tests stating structures), one directory each under `generators/`, found and
/// listed in the library by the build as the components are.
pub mod generators {
    include!(concat!(env!("OUT_DIR"), "/generators/arriving_light.rs"));
}
