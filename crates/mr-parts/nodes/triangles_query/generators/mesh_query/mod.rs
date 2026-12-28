//! The reference query over triangles: each triangle in turn, in `f64`, its plane met where the
//! ray's distance to it along the plane's normal runs out, the point kept if the ray passes on
//! the inner side of all three edges (decided exactly, [`triangles::sides`]); the nearest
//! kept. Slow by design and simple enough to trust.
//! It covers its type's corner cases ([`triangles_query::EDGE`], [`reference::OVERLAP`],
//! [`reference::PLANE`], [`triangles_query::START`]) by knobs of their names; of the answers a free
//! case allows it gives the one of knob `rank`.
//! As the reference it may be given instances: it then tries each triangle of each copy, placed as
//! it is reached ([`instances::each`]). The generator takes none; its hits hold their place in the
//! texture map too, by what the triangles' corners hold ([`mapped`]).
mod known;
pub mod mapped;
#[cfg(test)]
#[path = "../../tests/mesh_query.rs"]
mod tests;

use crate::edges::{
    the_world::meshes::instances,
    ray_query::{self, Finds, Hit, Members, Reach},
    the_world::meshes::triangles::{self, Triangle, reference::{self, Rules}},
};
use crate::nodes::triangles_query;
use crate::nodes::triangles_query::{In, Out};
use mr_core::{Case, Covers, Node, Ray};

pub struct Mesh {
    triangles: triangles::Value,
    /// Its copies' placings; none: the mesh once, in place.
    instances: Option<instances::Value>,
    rules: Rules,
    /// How far past a hit the point naming its cell is taken.
    behind: f64,
}

impl Finds for Mesh {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let (o, d) = (ray.origin.map(f64::from), ray.dir.map(f64::from));
        let hit = |t, n, facing, i, tri: &Triangle| {
            let hit = Hit::of(none, t as f32, ray_query::cell_behind64(o, d, t, reference::into(n, facing), self.behind), tri.material);
            hit.orientation(|| triangles::orientation(n, facing))
                .with::<ray_query::Weights>(|| reference::weights_of(tri, i, o, d, t).into())
                .with::<ray_query::Exit>(|| t as f32)
        };
        let copies = self.instances.as_ref().map(|i| &i[..]);
        let set = instances::each(&self.triangles, copies, |i, t| t.moved(|p| instances::placed(i, p)));
        reference::nearest(set, ray, None, reach, &self.rules, hit, ray_query::allow_all)
    }
}

pub struct NodeInstance {
    /// How corner cases are decided.
    rules: Rules,
    behind: f64,
}

impl NodeInstance {
    fn of(k: &mr_core::Knobs) -> NodeInstance {
        let rules = Rules::of(k, "triangles_at_one_distance", ray_query::RANK.knob).starting(k.get("ray_starts_on_triangle"));
        NodeInstance { rules, behind: k.get("behind") }
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its query, over the mesh's copies where `instances` places some.
    #[function(gives = Out::query)]
    #[inline]
    pub fn query(&self, triangles: &triangles::Value, instances: Option<&instances::Value>) -> Mesh {
        if let Some(why) = instances.and_then(|i| instances::unnamed(i.len(), triangles.len(), 1 << 32)) {
            mr_core::refuse(why);
        }
        Mesh { triangles: triangles.narrowed(0), instances: instances.cloned(), rules: self.rules, behind: self.behind }
    }
}

/// The cases it covers.
const CASES: [Case; 4] = [triangles_query::EDGE, reference::OVERLAP, reference::PLANE, triangles_query::START];

/// The reference, as the node of its node type declares it: taking instances too.
pub fn reference() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![triangles::port(In::triangles), instances::port(In::instances).optional()],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION).gives(ray_query::WEIGHTS).gives(ray_query::EXIT)],
        knobs: vec![
            triangles_query::EDGE.knob(0.0),
            reference::OVERLAP.knob(0.0),
            reference::PLANE.knob(0.0),
            triangles_query::START.knob(0.0),
            ray_query::rank_knob(0.0),
            ray_query::behind_knob(ray_query::BEHIND as f64),
        ],
        known: mr_core::known_maker(known::of_copies),
        cases: mr_core::Cases {
            covers: CASES.map(Covers::of).to_vec(),
            rank: Some(ray_query::RANK),
            ..Default::default()
        },
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance::of(k))))
    })
}

/// The generator's node: the reference's, its hits mapped.
pub struct Mapping(NodeInstance);

#[mr_macros::functions]
impl Mapping {
    /// The reference's query of a mesh in place, each hit holding its place in the texture map.
    #[function(gives = Out::query)]
    #[inline]
    pub fn query(&self, triangles: &triangles::Value) -> mapped::Exact<Mesh> {
        mapped::Exact::of(self.0.query(triangles, None), Some(triangles), None)
    }
}

/// The generator the type lists: the reference itself (of a mesh in place), each hit's place in the
/// texture map given as the reference of that gives it, so that the known answers of the two vouch
/// for what it feeds.
pub fn node() -> Node {
    let of = reference();
    let mapped = [ray_query::MAPPED, ray_query::STRETCH, ray_query::STEPS];
    Mapping::node("scalar", Node {
        inputs: vec![triangles::port(In::triangles).reads(triangles::COORDINATES)],
        outputs: of.outputs.iter().cloned().map(|query| mapped.iter().fold(query, |q, part| q.gives(part))).collect(),
        functions: vec![],
        code: vec![],
        known: mr_core::known_maker(Vec::new),
        new: mr_core::instance_maker(|k| {
            // Asked for: built code is handed the parts its node asks for alone.
            k.holds(In::triangles, triangles::COORDINATES);
            Box::new(Mapping(NodeInstance::of(k)))
        }),
        ..of
    })
}
