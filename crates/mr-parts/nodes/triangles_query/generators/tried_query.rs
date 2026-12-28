//! Rays against every triangle of a mesh, brute force (Möller and Trumbore: the ray's
//! barycentric coordinates in each triangle, edges included, decided before any division; where
//! one is within its rounding of an edge, decided exactly by [`triangles::sides`]), the nearest
//! kept by the computed t, of equal ones the first listed (so of triangles met at one distance
//! any, as t rounds). A hit names the cell just behind its point along the ray (how far, the knob
//! `behind`), and where asked the triangle's orientation as the edge type of triangles states it. The triangles are kept as the node's state, given to the
//! device as words.
use crate::edges::{
    ray_query::{self, Finds, Hit, Members, Reach},
    the_world::meshes::triangles::{self, kept::Kept},
};
use crate::tree_mesh::Nearest;
use crate::nodes::triangles_query::{In, Out};
use mr_core::{Node, Ray};

/// The triangles, and how far past a hit the point naming its cell is taken.
pub struct Mesh(triangles::Value, f32);

impl Finds for Mesh {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let mut best = Nearest::default();
        for i in 0..self.0.len() as u32 {
            best.offer(&self.0, i, ray.origin, ray.dir, reach);
        }
        ray_query::trees::hit(&self.0, ray, self.1, best.0, none).map(ray_query::trees::thin)
    }
}

/// The same in WGSL. Binding 0: the triangles, ten words each (their stored form).
const WGSL: &str = concat!(
    "
@group(0) @binding($bind.0) var<storage, read_write> $self.tris: array<u32>;

",
    crate::edges::the_world::meshes::triangles::corner_wgsl!(),
    "
",
    crate::edges::the_world::meshes::triangles::meet_wgsl!(),
    "
",
    crate::edges::the_world::meshes::triangles::hit_wgsl!(),
    "
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    var best = -1;
    var bt = 0.0;
    var facing = false;
    let o = ray.origin;
    let d = ray.dir;
    let count = $len.0 / 10u;
    for (var k = 0u; k < count; k++) {
        _ = triangle_offer(k, $self.meet(k, o, d, tmin, tmax), &best, &bt, &facing);
    }
    var miss: $type.query;
    if (best < 0) { return miss; }
    return $self.hit(u32(best), ray, bt, facing, f32($knob.behind));
}

"
);

#[derive(Default)]
pub struct NodeInstance {
    kept: Kept,
    /// How far past a hit the point naming its cell is taken.
    behind: f32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The triangles kept, new only where they are others.
    #[function(afresh)]
    fn update(&mut self, triangles: &triangles::Value) {
        self.kept.take(&triangles.narrowed(0));
    }
    /// Its query: the triangles it was given last.
    #[function(gives = Out::query)]
    #[inline]
    pub fn query(&self) -> Mesh {
        Mesh(self.kept.tris.clone(), self.behind)
    }
    #[state]
    fn words_version(&self) -> u64 {
        self.kept.version
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.kept.words()]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.kept.take_words(&words[0]);
    }
}

/// The declaration of the technique `triangle_query` (a node of its own, in `nodes/`),
/// made here once for it and for this type's generator [`node`].
pub fn technique() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![triangles::port(In::triangles)],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION).gives(ray_query::WEIGHTS).gives(ray_query::EXIT)],
        knobs: vec![ray_query::behind_knob(ray_query::BEHIND as f64)],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases {
            // Of triangles met at one distance the one whose computed t rounds lower is hit (of
            // equal ones the first listed).
            keeps: [("point_on_triangle_edge", "hit"), ("triangles_at_one_distance", "any_of_them"), ("ray_in_triangle_plane", "missed"), ("ray_starts_on_triangle", "hit")].map(|(case, mode)| mr_core::Keeps { case, mode, ..Default::default() }).to_vec(),
            ..Default::default()
        },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { behind: k.get("behind") as f32, ..NodeInstance::default() })),
        )
    })
}

/// The generator of queries over triangles with code on every device, for the checks of what reads
/// the parts such queries alone give where the reference has no code (a GPU): the technique
/// `triangle_query` itself ([`technique`]), whose own check against its reference vouches for it.
pub fn node() -> Node {
    technique()
}
