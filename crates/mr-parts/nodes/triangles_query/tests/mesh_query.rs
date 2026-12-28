//! Case `point_on_triangle_edge` left free is free of each ray, with planted triangle queries.
use crate::edges::{
    ray_query::{
        self, Finds, Hit, Members, Reach,
        mixed::{Resolve, free_of_each_ray, like, resolved},
    },
    the_world::meshes::triangles,
};
use mr_core::{Node, DynInstance, Knobs, Ray};

use triangles::reference::{V, cross, dot, sub};

mr_core::roles! { in { triangles: triangles::Value } out { query: ray_query::Value } }

/// Triangles met by one of two rules of their edges, closed or open, per ray.
struct Edges(triangles::Value, Resolve);

impl Edges {
    /// The nearest triangle (of equal ones the first) met by `ray`, its edges its own if `hit`.
    fn nearest<O: Members>(&self, ray: &Ray, reach: Reach, closed: bool, none: O) -> Option<Hit<O>> {
        let (o, d) = (ray.origin.map(f64::from), ray.dir.map(f64::from));
        let mut best: Option<(f64, V, bool, u16, usize)> = None;
        for (i, tri) in self.0.iter().enumerate() {
            let [a, b, c] = tri.corners.map(|p| p.map(f64::from));
            let n = cross(sub(b, a), sub(c, a));
            let towards = dot(n, d);
            let t = dot(n, sub(a, o)) / towards;
            if towards == 0.0 || t < 0.0 || !reach.holds(t as f32) || best.is_some_and(|b| b.0 <= t) {
                continue;
            }
            let p = [0, 1, 2].map(|k| o[k] + t * d[k]);
            let inside = |(from, to)| {
                let side = dot(cross(sub(to, from), sub(p, from)), n);
                side > 0.0 || (closed && side == 0.0)
            };
            if [(a, b), (b, c), (c, a)].into_iter().all(inside) {
                best = Some((t, n, towards < 0.0, tri.material, i));
            }
        }
        best.map(|(t, n, facing, m, i)| {
            let weights = || triangles::reference::weights_of(&self.0[i], i as u32, o, d, t);
            Hit::of(none, t as f32, ray_query::cell_behind64(o, d, t, triangles::reference::into(n, facing), ray_query::BEHIND.into()), m).orientation(|| triangles::orientation(n, facing)).with::<ray_query::Weights>(|| weights().into()).with::<ray_query::Exit>(|| t as f32)
        })
    }
}

impl Finds for Edges {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        resolved(self.1, ray, |mode| self.nearest(ray, reach, mode == 0, none))
    }
}

/// A node giving [`Edges`]; how their contact is resolved.
struct NodeInstance(Resolve);

#[mr_macros::functions]
impl NodeInstance {
    #[function(gives = Out::query)]
    fn query(&self, triangles: &triangles::Value) -> Edges {
        Edges(triangles.narrowed(0), self.0)
    }
}

fn mixed(_: &Knobs) -> Box<dyn DynInstance> {
    Box::new(NodeInstance(Resolve::Mixed))
}

fn off(_: &Knobs) -> Box<dyn DynInstance> {
    Box::new(NodeInstance(Resolve::Off))
}

fn planted(new: fn(&Knobs) -> Box<dyn DynInstance>, mode: &'static str) -> Node {
    let of = super::reference();
    // Over a mesh in place.
    let own = Node { inputs: of.inputs[..1].to_vec(), functions: vec![], code: vec![], known: mr_core::known_maker(super::known::answers), ..of };
    like(NodeInstance::node("scalar", own), new, "point_on_triangle_edge", mode)
}

#[test]
fn a_free_edge_allows_each_ray_its_own_mode_and_no_answer_of_none() {
    free_of_each_ray::<crate::nodes::triangles_query::TrianglesQuery<'static>>(|| planted(mixed, "hit_or_missed"), [|| planted(mixed, "hit"), || planted(mixed, "missed")], || planted(off, "hit_or_missed"));
}

/// Given copies it answers every ray as over the triangles of a mesh listing them copy by copy,
/// its hits' ids theirs, over the meshes and lists the types' own generators make, each of the
/// one's with each of the other's.
#[test]
fn over_copies_placed_it_answers_as_over_the_copies_listed() {
    use crate::edges::{ray_query::{Full, RayQuery}, the_world::meshes::instances};
    use mr_core::known::call;
    let lib = crate::library();
    let made = lib.made();
    let one = |mut out: Vec<Option<mr_core::Value>>| out.remove(0).expect("given");
    let from = |generator: &str, seed: u32| {
        let mut c = made.part(generator).expect("listed").node.clone();
        c.knobs.iter_mut().filter(|k| k.name == "seed").for_each(|k| k.default = Some(f64::from(seed)));
        one(call(&c, &[]).unwrap())
    };
    let asked = super::reference();
    let query = |mesh: &mr_core::Value, list: Option<&mr_core::Value>| {
        let v = one(call(&asked, &[Some(mesh), list]).unwrap());
        v.downcast_ref::<ray_query::Value>().expect("a query").clone()
    };
    let (mut met, mut s) = (0, 5u64);
    let pairs = triangles::port(mr_core::PortRole::UNNAMED).generators.iter().flat_map(|m| instances::port(mr_core::PortRole::UNNAMED).generators.iter().map(move |l| (*m, *l)));
    for (meshes, lists) in pairs {
        for seed in 0..12 {
            let (mesh, list) = (from(meshes, seed), from(lists, seed));
            let (m, l) = (mesh.downcast_ref::<triangles::Value>().expect("a mesh"), list.downcast_ref::<instances::Value>().expect("copies"));
            let copies = instances::each(m, Some(l), |i, t| t.moved(|p| instances::placed(i, p)));
            let listed: mr_core::Value = Box::new(m.remade(copies.collect()));
            let (a, b) = (query(&mesh, Some(&list)), query(&listed, None));
            for _ in 0..1000 {
                let mut point = |by: f32| [0; 3].map(|_| (mr_seeded::unit(&mut s) - 0.5) * by);
                let asked = Ray { origin: point(60.0), dir: point(1.0) };
                let (ours, theirs): (Option<Hit<Full>>, Option<Hit<Full>>) = (a.cast(&asked, 1000.0.into()), b.cast(&asked, 1000.0.into()));
                assert_eq!(ours, theirs, "{meshes}, {lists}, seed {seed}, {asked:?}");
                met += u32::from(ours.is_some());
            }
        }
    }
    assert!(met > 500, "only {met} rays met");
}
