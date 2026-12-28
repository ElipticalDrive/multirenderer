//! The query through a tree over items ([`crate::tree_mesh`]), the one body of every node
//! whose tree a rule builds: its hits, its node instance's calls and the node, given the items'
//! port, the family's code and the rule. A hit names the cell just behind its point along the
//! ray (how far, the edge type says: [`super::BEHIND`]), and where asked the item's orientation.
use super::{
    EXIT, Exit, Finds, Hit, Members, ORIENTATION, WEIGHTS, Weights, cell_behind, held_out, port, put,
};
use crate::tree_mesh::{Corners, Items, Meets, Mesh, NodeInstance, Rule, Walk};
use crate::reach::Reach;
use mr_core::{
    Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, KnobDecl, OutputRole, Port, Ray,
    Read, Write,
};

mr_core::roles! { out { query } }

impl<I: Items, T: Walk> Finds for Mesh<I, T> {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        hit(&self.items, ray, self.behind, self.nearest(ray.origin, ray.dir, reach), none).map(thin)
    }
}

/// Hit `h` given where the ray leaves what it hit: at its `t`, a triangle having no thickness.
#[inline]
pub fn thin<O: Members>(h: Hit<O>) -> Hit<O> {
    h.with::<Exit>(|| h.t)
}

/// The hit of a ray on the item of `items` met (t, its index, the side; [`Nearest`]): its cell
/// `behind` past it, its material and, where asked, its orientation and the item's weights.
///
/// [`Nearest`]: crate::tree_mesh::Nearest
#[inline]
pub fn hit<I: Meets, O: Members>(
    items: &I,
    ray: &Ray,
    behind: f32,
    met: Option<(f32, u32, bool)>,
    none: O,
) -> Option<Hit<O>> {
    let (t, i, facing) = met?;
    let n = items.orientation(i, facing);
    let hit = Hit::of(none, t, cell_behind(ray, t, n, behind), items.material(i)).orientation(|| n);
    Some(hit.with::<Weights>(|| items.weights(i, ray.origin, ray.dir).into()))
}

impl<I: Items, T: Walk> DynInstance for NodeInstance<I, T> {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.update(&I::input(io));
        } else {
            put(io, Out::query, self.query());
        }
    }
    fn words_version(&self) -> u64 {
        self.version
    }
    fn words(&self) -> Vec<Vec<u32>> {
        NodeInstance::words(self)
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.take(I::read(&words[0]));
    }
}

/// The node `doc` reading items `I` on the port `items`, with the code of its family
/// (its walk in WGSL, the path of its scalar query), its tree built by `rule`.
pub fn node<I: Items, T: Walk>(
    items: Port,
    family: (&'static str, &'static str),
    rule: Rule<T>,
) -> Node {
    let build = rule.build;
    declared(vec![items], family, rule.knobs, I::LOSS, move |k| Box::new(instance::<I, T>(build, k)))
}

/// The node made with the knobs `k` whose tree over items `I` `build` builds.
pub fn instance<I: Items, T: Walk>(build: fn(&[Corners], &mr_core::Knobs) -> T, k: &mr_core::Knobs) -> NodeInstance<I, T> {
    NodeInstance::new(build, k, held_out(k, Out::query), super::BEHIND)
}

/// The node `doc` reading `inputs` when they change and answering from what `make` then
/// holds of them, with its code (its walk in WGSL, the path of its scalar query), its `knobs`
/// and its `loss`: what every query through a
/// tree declares.
pub fn declared(
    inputs: Vec<Port>,
    (wgsl, scalar): (&'static str, &'static str),
    knobs: Vec<KnobDecl>,
    loss: mr_core::Loss,
    make: impl Fn(&mr_core::Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static,
) -> Node {
    let reads = inputs.iter().map(|port| port.role().read(Access::AtAny)).collect();
    Node {
        inputs,
        outputs: vec![port(Out::query).gives(ORIENTATION).gives(WEIGHTS).gives(EXIT)],
        knobs,
        functions: vec![
            FnDecl {
                reads,
                writes: vec![Write::State],
                apis: vec!["scalar"],
                ..FnDecl::new("update", Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Out::query.write(mr_core::Out::Callable)],
                apis: vec!["scalar", "wgsl"],
                ..FnDecl::new("query", Domain::Open)
            },
        ],
        code: vec![("wgsl", wgsl), ("scalar", scalar)],
        cases: mr_core::Cases {
            // Of items met at one distance the one whose computed t rounds lower is hit (of
            // equal ones the first listed).
            keeps: [("point_on_triangle_edge", "hit"), ("triangles_at_one_distance", "any_of_them"), ("ray_in_triangle_plane", "missed"), ("ray_starts_on_triangle", "hit")]
                .map(|(case, mode)| mr_core::Keeps { case, mode, ..Default::default() })
                .to_vec(),
            ..Default::default()
        },
        loss,
        ..Node::new(mr_core::instance_maker(make))
    }
}

/// The hit of a ray trying every one of `count` items in turn, the nearest kept by the computed t (of equal ones
/// the first listed): what a query through any tree answers.
#[cfg(test)]
pub(crate) fn every_item_tried<I: Meets, O: Members>(
    items: &I,
    count: usize,
    ray: &Ray,
    reach: Reach,
    behind: f32,
    none: O,
) -> Option<Hit<O>> {
    let mut want: Option<(f32, u32, bool)> = None;
    for i in 0..count as u32 {
        if let Some((t, facing)) = items.meet(i, ray.origin, ray.dir, reach)
            && want.is_none_or(|(bt, ..)| t < bt)
        {
            want = Some((t, i, facing));
        }
    }
    hit(items, ray, behind, want, none)
}

/// A random ray on a coarse grid (through corners and in planes of items on one), one in four
/// along no more than two axes; none where it would go nowhere.
#[cfg(test)]
pub(crate) fn random_ray(r: &mut dyn FnMut(u32) -> u32) -> Option<Ray> {
    let point = |r: &mut dyn FnMut(u32) -> u32| [0, 1, 2].map(|_| r(17) as f32 * 0.5 - 4.0);
    let origin = point(r).map(|x| x * 1.5);
    let mut dir = point(r).map(|x| x - 0.25 * r(2) as f32);
    if r(4) == 0 {
        dir[r(3) as usize] = 0.0;
    }
    (dir != [0.0; 3]).then_some(Ray { origin, dir })
}

/// The part of such a ray asked on: up to 1000, half of them from its origin, half from a distance on
/// a grid, before, at and behind what it meets.
#[cfg(test)]
pub(crate) fn random_reach(r: &mut impl FnMut(u32) -> u32) -> Reach {
    let from = if r(2) == 0 { 0.0 } else { r(64) as f32 / 32.0 };
    Reach { from, to: 1000.0 }
}

/// Through the tree `rule` builds (its knobs at their defaults) the query answers as trying
/// every item in turn does, over random items ([`Items::random`]) and random rays (through
/// corners and in planes).
#[cfg(test)]
pub(crate) fn answers_as_every_item_tried<I: Items, T: Walk>(rule: Rule<T>) {
    use super::{Full, RayQuery, Set};
    use mr_seeded::next;
    let build = rule.build;
    let c = node::<I, T>(Port::of::<I>("items"), ("", ""), rule);
    let knobs = mr_core::Knobs::checked(&c);
    let mut s = 11u64;
    let mut met = 0;
    for round in 0..400 {
        let mut r = |m: u32| next(&mut s) % m;
        let items = I::random(&mut r);
        let mut instance = NodeInstance::<I, T>::new(build, &knobs, 0, super::BEHIND);
        instance.take(items.clone());
        let mesh = instance.query();
        for _ in 0..200 {
            let Some(ray) = random_ray(&mut r) else { continue };
            let reach = random_reach(&mut r);
            let got: Option<Hit<Full>> = mesh.cast(&ray, reach);
            let want: Option<Hit<Full>> = every_item_tried(&items, items.corners().len(), &ray, reach, super::BEHIND, Full::NONE).map(thin);
            met += want.is_some() as u32;
            assert_eq!(got, want, "round {round}, ray {ray:?}, {reach:?}");
        }
    }
    assert!(met > 5000, "only {met} rays met");
}
