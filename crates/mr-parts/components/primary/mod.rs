//! Primary rays: for every pixel, asks a ray query along the camera's ray. Its hits give the
//! place on the face themselves (`ray_query::place`, from the hit's orientation), so every
//! query giving the orientation gives it through them.
use crate::edges::{
    camera_data,
    camera::{self, Camera},
    field,
    ray_query::{self, Finds, Hit, Members, Reach, laid},
};
use crate::nodes::query_hits::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole};

/// The function per pixel.
#[inline]
fn hit<C: Camera + ?Sized, I: Members, O: Members, Q: Finds + ?Sized>(
    cam: &C,
    query: &Q,
    px: [u32; 2],
    screen: [u32; 2],
    tmax: f32,
    sets: (I, O),
) -> Hit<O> {
    ray_query::cast_placed(query, &cam.ray(px, screen), Reach::to(tmax), sets)
}

const WGSL: &str = concat!("
fn $self.hits(px: vec2<u32>, screen: vec2<u32>) -> $type.hits {
    let ray = $camera.ray(px, screen);
    let h = $query.cast(ray, 0.0, f32($knob.view_reach));
    var out = $as.hits.query(h);
", ray_query::placed_wgsl!(), "
    return out;
}
");

pub struct Node {
    tmax: f32,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// `hits` per pixel, for scalar code built together (one function per holding of its query
/// and its hits, so the build names the types: [`holds`]); generic over the camera and the
/// query, so either is compiled in where the build gives it as its provider's own value.
#[inline]
pub fn hits<I: Members, O: Members, C: Camera + ?Sized, Q: Finds + ?Sized>(
    node: &Node,
    px: [u32; 2],
    extent: [u32; 2],
    cam: &C,
    query: &Q,
    sets: (I, O),
) -> Hit<O> {
    hit(cam, query, px, extent, node.tmax, sets)
}
ray_query::holdings!(hits<C: Camera, Q: Finds>(node: &Node, px: [u32; 2], extent: [u32; 2], cam: &C,
    query: &Q) -> Hit<O>; sets);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let cam = io.read::<camera::Value>(In::camera).clone();
        let query = ray_query::input(io, In::query);
        laid::run(io, Out::hits, self.held, |px, screen, held| {
            hit(&*cam, &query, px, screen, self.tmax, (held, held))
        });
    }
}

pub type Is<'s> = crate::nodes::query_hits::QueryHits<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![camera::port(In::camera), ray_query::port(In::query), camera_data::port(In::view)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query))],
        functions: vec![FnDecl {
            reads: vec![In::camera.read(Access::Calls), In::query.read(Access::Calls)],
            writes: vec![Out::hits.write(mr_core::Out::One)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("hits", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![
            ("wgsl", WGSL),
            ("scalar", ray_query::holdings_code!("hits", "hits", "query")),
        ],
        tested: mr_core::tested_by(crate::parts::QueryHits::PixelRays),
        cases: mr_core::Cases { keeps: camera::AS_ROUNDED.to_vec(), ..Default::default() },
        // More than casters meeting cells alone (`ray_query::CAST_ON_DEVICE`): over triangles the
        // query's distance rounds further, and the hit's place with it.
        loss: mr_core::Loss::Rounding(&[("gpu", 832)]),
        ..Component::new(
            "The first hit along the camera's ray through each pixel.",
            mr_core::node_maker(|k| Box::new(Node { tmax: camera_data::far(k), held: ray_query::held_out(k, Out::hits) })),
        )
    }
}
