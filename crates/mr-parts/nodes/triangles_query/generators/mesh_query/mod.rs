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
use mr_core::{
    Access, Case, Node, Covers, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, Ray,
};

mr_core::roles! { in { triangles, instances } out { query } }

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

/// Its query, for scalar code built together and its node's own `call` alike.
#[inline]
pub fn query(instance: &NodeInstance, triangles: &triangles::Value) -> Mesh {
    of_copies::query(instance, triangles, None)
}

/// The query of the one given instances.
pub mod of_copies {
    use super::{Mesh, NodeInstance, instances, triangles};

    /// As [`super::query`], over the mesh's copies where `instances` places some.
    #[inline]
    pub fn query(instance: &NodeInstance, triangles: &triangles::Value, instances: Option<&instances::Value>) -> Mesh {
        if let Some(why) = instances.and_then(|i| instances::unnamed(i.len(), triangles.len(), 1 << 32)) {
            mr_core::refuse(why);
        }
        Mesh { triangles: triangles.clone(), instances: instances.cloned(), rules: instance.rules, behind: instance.behind }
    }
}

pub struct NodeInstance {
    /// How corner cases are decided.
    rules: Rules,
    /// Whether it may be given instances.
    placing: bool,
    behind: f64,
}

impl NodeInstance {
    fn of(k: &mr_core::Knobs, placing: bool) -> NodeInstance {
        let rules = Rules::of(k, "triangles_at_one_distance", ray_query::RANK.knob).starting(k.get("ray_starts_on_triangle"));
        NodeInstance { rules, placing, behind: k.get("behind") }
    }
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let tris = &triangles::input(io, In::triangles);
        let copies = if self.placing { io.read_if::<instances::Value>(In::instances).cloned() } else { None };
        ray_query::put(io, Out::query, of_copies::query(self, tris, copies.as_ref()));
    }
}

/// The reference, as the node of its node type declares it: taking instances too.
pub fn reference() -> Node {
    Node {
        inputs: vec![triangles::port(In::triangles), instances::port(In::instances).optional()],
        code: vec![("scalar", concat!(module_path!(), "::of_copies::{query}"))],
        known: mr_core::known_maker(known::of_copies),
        ..declared(true)
    }
}

/// The cases it covers.
const CASES: [Case; 4] = [triangles_query::EDGE, reference::OVERLAP, reference::PLANE, triangles_query::START];

/// The query over a mesh in place; `placing`: reading instances too.
fn declared(placing: bool) -> Node {
    Node {
        inputs: vec![triangles::port(In::triangles)],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION).gives(ray_query::WEIGHTS).gives(ray_query::EXIT)],
        knobs: vec![
            triangles_query::EDGE.knob(0.0),
            reference::OVERLAP.knob(0.0),
            reference::PLANE.knob(0.0),
            triangles_query::START.knob(0.0),
            ray_query::rank_knob(0.0),
            ray_query::behind_knob(ray_query::BEHIND as f64),
        ],
        functions: vec![FnDecl {
            reads: [In::triangles, In::instances][..=usize::from(placing)].iter().map(|role| role.read(Access::AtAny)).collect(),
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("query", Domain::Open)
        }],
        code: vec![("scalar", concat!(module_path!(), "::{query}"))],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases {
            covers: CASES.map(Covers::of).to_vec(),
            rank: Some(ray_query::RANK),
            ..Default::default()
        },
        ..Node::new(mr_core::instance_maker(move |k| Box::new(NodeInstance::of(k, placing))))
    }
}

/// The generator's node: the reference's, its hits mapped.
pub struct Mapping(NodeInstance);

impl DynInstance for Mapping {
    fn call(&mut self, _: usize, io: &mut Io) {
        let query = mapped::query(self, io.read::<triangles::Value>(In::triangles));
        ray_query::put(io, Out::query, query);
    }
}

/// The generator the type lists: the reference itself (of a mesh in place), each hit's place in the
/// texture map given as the reference of that gives it, so that the known answers of the two vouch
/// for what it feeds.
pub fn node() -> Node {
    let of = declared(false);
    let mapped = [ray_query::MAPPED, ray_query::STRETCH, ray_query::STEPS];
    Node {
        inputs: vec![triangles::port(In::triangles).reads(triangles::COORDINATES)],
        outputs: of.outputs.iter().cloned().map(|query| mapped.iter().fold(query, |q, part| q.gives(part))).collect(),
        code: vec![("scalar", concat!(module_path!(), "::mapped::{query}"))],
        known: mr_core::known_maker(Vec::new),
        new: mr_core::instance_maker(|k| {
            // Asked for: built code is handed the parts its node asks for alone.
            k.holds(In::triangles, triangles::COORDINATES);
            Box::new(Mapping(NodeInstance::of(k, false)))
        }),
        ..of
    }
}
