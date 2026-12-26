//! Hits of a view at every pixel, of which those at half of the pixels count as not cast. In a
//! structure's reference the node casting half of the rays is replaced by its own type's reference,
//! which casts at every pixel, and this type's reference keeps every hit: the two together give
//! the hits cast at every pixel. A technique's pixels hold their neighbours' hits, which lie along
//! the neighbours' rays, so it takes the camera of the hits it is given and gives the camera of
//! those it gives ([`Lent`]).
//!
//! What its components share: their node and run, which says of each pixel whose hit it is given
//! ([`Fills`]), their declarations ([`keeper`], [`lender`]), which pixels are cast, and the nearest
//! of a pixel's cast neighbours.
use std::marker::PhantomData;
use std::ops::Deref;

use crate::edges::{
    camera::{self, Camera, lent::{Casts, Lent}},
    camera_data, field,
    ray_query::{self, Full, Hit, laid},
};
use mr_core::known::{Expect, Frame, Known, given};
use mr_core::{Access, Component, Domain, DynNode, Extent, FnDecl, Io, MetaField, Out, Read, Write};

mr_core::node_type! {
    HitsFilled: "Hits of a view at every pixel, from hits of which those at the pixels of odd x + y (one colour of a checkerboard) count as not cast: a technique must not read them, whatever they hold. Ideal: at every pixel the hit cast there.";
    takes { hits: ray_query::laid::Value, view: camera_data::View }
    may_need { camera: camera::Value }
    gives { hits: ray_query::laid::Value }
    may_give { camera: camera::Value }
    of { hits: [hits] }
    form: &[MetaField::IS_COMPARED],
}

/// How a component of the type fills.
pub trait Fills: 'static {
    /// The pixel whose hit pixel `px` of a `screen` is given, of the hits `hits` cast there (an
    /// index outside them a miss): itself or one beside it.
    fn whose<S: Copy, H: laid::Indexed<S> + ?Sized>(hits: &H, px: [u32; 2], screen: [u32; 2]) -> [u32; 2];
}

/// The node of a component filling by `F`.
pub struct Node<F> {
    /// The parts its output's hits hold.
    held: mr_core::PartBits,
    fills: PhantomData<fn() -> F>,
}

/// The hit pixel `px` of a `screen` is given, of the hits `hits`, for scalar code built together and
/// the node's own `call` alike.
#[inline]
pub fn filled<F: Fills, S: Copy, H: laid::Indexed<S> + ?Sized>(_: &Node<F>, px: [u32; 2], screen: [u32; 2], hits: &H) -> Hit<S> {
    let [x, y] = F::whose(hits, px, screen);
    hits.hit((y * screen[0] + x) as usize)
}

/// The camera of the hits given, `cam` that of the hits `hits`, for scalar code built together (the
/// camera compiled in where the build gives it as its provider's own value) and the node's own
/// `call` alike.
#[inline]
pub fn camera<F: Fills, S, H, C: Camera>(_: &Node<F>, hits: H, cam: C) -> Lent<C, Chosen<F, S, H>> {
    Lent { cam, casts: Chosen { hits, fills: PhantomData } }
}

/// The pixels whose hits the pixels are given by `F` of the hits `hits`, holding `S`. Of a frame of
/// another size than theirs, each its own.
pub struct Chosen<F, S, H> {
    hits: H,
    fills: PhantomData<fn() -> (F, S)>,
}

impl<F: Fills, S: Copy, H: Deref<Target: laid::Indexed<S>>> Casts for Chosen<F, S, H> {
    #[inline]
    fn cast_for(&self, px: [u32; 2], screen: [u32; 2]) -> [u32; 2] {
        let of = laid::Indexed::count(&*self.hits) == screen[0] as usize * screen[1] as usize;
        if of { F::whose(&*self.hits, px, screen) } else { px }
    }
}

impl<F: Fills> DynNode for Node<F> {
    fn call(&mut self, f: usize, io: &mut Io) {
        let hits = io.input::<laid::Value>(0).clone();
        if f == 0 {
            laid::run(io, self.held, |px, screen, _| filled(self, px, screen, &*hits));
        } else {
            let cam = io.input::<camera::Value>(2).clone();
            camera::give(io, 1, camera(self, hits, cam));
        }
    }
}

/// The element functions of a component filling by `$fills`, as its code names them
/// ([`filling_code`](crate::nodes::hits_filled::filling_code)): of its own node, one per set of
/// parts its hits hold.
macro_rules! filling {
    ($fills:ty) => {
        /// Its node.
        pub type Node = $crate::nodes::hits_filled::Node<$fills>;
        pub use $crate::nodes::hits_filled::filled;
        $crate::edges::ray_query::holdings!(filled<>(node: &Node, px: [u32; 2], screen: [u32; 2],
            hits: &[$crate::edges::ray_query::Hit<O>]) -> $crate::edges::ray_query::Hit<O>);
        impl<I: mr_core::Set, O: mr_core::Set> holds::Holds<I, O> {
            /// The camera of its hits.
            #[inline]
            pub fn camera(node: &Node, hits: &[$crate::edges::ray_query::Hit<O>], cam: impl $crate::edges::camera::Camera) -> impl $crate::edges::camera::Camera {
                $crate::nodes::hits_filled::camera(node, hits, cam)
            }
        }
    };
}
pub(crate) use filling;

/// The code naming the functions [`filling`] makes.
macro_rules! filling_code {
    () => {
        $crate::edges::ray_query::holdings_code!("filled", [; "camera"], "hits")
    };
}
pub(crate) use filling_code;

/// A component of this type stating itself as `doc`, giving hits alone, those `F` says of the hits
/// it reads as `how` says, in the API `api`.
pub fn keeper<F: Fills>(doc: &'static str, how: Access, api: &'static str) -> Component {
    let make = |k: &mr_core::Knobs| -> Box<dyn DynNode> { Box::new(Node::<F> { held: ray_query::held_out(k, 0), fills: PhantomData }) };
    Component {
        inputs: vec![field::parted::<ray_query::Hits>("hits"), camera_data::port("view")],
        outputs: vec![field::parted::<ray_query::Hits>("hits").carries("hits")],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how }],
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: vec![api],
            ..FnDecl::new("filled", Domain::Grid(Extent { input: 1, shape: &camera_data::PIXELS }))
        }],
        ..Component::new(doc, mr_core::node_maker(make))
    }
}

/// A component of this type stating itself as `doc`, whose pixels `F` gives their neighbours' hits,
/// with the camera of the rays those lie along, in the API `api`, its code there `code`
/// ([`filling_code`]).
pub fn lender<F: Fills>(doc: &'static str, (api, code): (&'static str, &'static str)) -> Component {
    let mut c = keeper::<F>(doc, Access::AtAny, api);
    c.inputs.push(camera::port("camera"));
    c.outputs.push(camera::port("camera"));
    c.functions.push(FnDecl {
        reads: vec![Read::Input { input: 0, how: Access::AtAny }, Read::Input { input: 2, how: Access::Calls }],
        writes: vec![Write::Output { port: 1, how: Out::Callable }],
        apis: vec![api],
        ..FnDecl::new("camera", Domain::Open)
    });
    Component { code: vec![(api, code)], meta: &[("is", "technique")], loss: mr_core::Loss::Design, ..c }
}

/// Whether pixel `px` is cast: x + y even.
#[inline]
pub fn cast(px: [u32; 2]) -> bool {
    (px[0] + px[1]).is_multiple_of(2)
}

/// Whether `a` is nearer the eye than `b`: a hit before a miss, then the smaller t.
#[inline]
pub fn nearer<S>(a: &Hit<S>, b: &Hit<S>) -> bool {
    a.material != 0 && (b.material == 0 || a.t < b.t)
}

/// The pixel whose hit is the nearest of the neighbours of pixel `px` inside a `screen` whose hits
/// are `hits`: the first of left, above, right and below among equally near ones; `px` itself if
/// there is none.
#[inline]
pub fn nearest<S: Copy, H: laid::Indexed<S> + ?Sized>(hits: &H, px: [u32; 2], screen: [u32; 2]) -> [u32; 2] {
    let [x, y] = px;
    let mut best: Option<(Hit<S>, [u32; 2])> = None;
    let mut take = |[x, y]: [u32; 2]| {
        let h = hits.hit((y * screen[0] + x) as usize);
        if best.is_none_or(|(b, _)| nearer(&h, &b)) {
            best = Some((h, [x, y]));
        }
    };
    if x > 0 {
        take([x - 1, y]);
    }
    if y > 0 {
        take([x, y - 1]);
    }
    if x + 1 < screen[0] {
        take([x + 1, y]);
    }
    if y + 1 < screen[1] {
        take([x, y + 1]);
    }
    best.map_or(px, |(_, at)| at)
}

/// A known answer of a [`lender`], stated by the pixel whose hit each pixel of a frame `w` wide and `h`
/// high is given, `from`, of its hits `hits`: that hit it gives, and of the camera, a ray of its own
/// for each pixel, that pixel's ray.
pub(crate) fn known(name: &'static str, [w, h]: [u32; 2], hits: Vec<Hit<Full>>, from: Vec<usize>) -> Known {
    let ray = |i: usize| mr_core::Ray { origin: [i as f32, 0.0, 0.0], dir: [0.0, 0.0, 1.0] };
    let filled: Vec<Hit<Full>> = from.iter().map(|&i| hits[i]).collect();
    let cam = std::sync::Arc::new(camera::Rays((0..hits.len()).map(ray).collect())) as camera::Value;
    let lent = Expect::asked(move |cam: &camera::Value| {
        let of = |i: usize| cam.ray([i as u32 % w, i as u32 / w], [w, h]).ray;
        let wrong = from.iter().enumerate().filter(|&(i, &k)| of(i) != ray(k));
        wrong.map(|(i, &k)| format!("pixel {i}'s ray is {:?}, not pixel {k}'s", of(i))).collect()
    });
    let inputs = vec![given(laid::of(&hits)), given(camera_data::View { w, h, ..camera_data::View::EMPTY }), given(cam)];
    Known { name, at: vec![], frames: vec![Frame { inputs, expect: vec![Some(Expect::stored(laid::of(&filled))), Some(lent)] }] }
}
