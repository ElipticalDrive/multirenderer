//! The query through a tree over items ([`crate::tree_mesh`]): its hits, the one body of every node
//! whose tree a rule builds. A hit names the cell just behind its point along the
//! ray (how far, the edge type says: [`super::BEHIND`]), and where asked the item's orientation.
use super::{Exit, Finds, Hit, Members, Weights, cell_behind};
#[cfg(test)]
use crate::tree_mesh::{Corners, NodeInstance};
use crate::tree_mesh::{Items, Meets, Mesh, Walk};
use crate::reach::Reach;
use mr_core::Ray;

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

/// Through the tree `build` builds with the knobs `knobs` the query answers as trying
/// every item in turn does, over random items ([`Items::random`]) and random rays (through
/// corners and in planes).
#[cfg(test)]
pub(crate) fn answers_as_every_item_tried<I: Items, T: Walk>(build: fn(&[Corners], &mr_core::Knobs) -> T, knobs: &mr_core::Knobs) {
    use super::{Full, RayQuery, Set};
    use mr_seeded::next;
    let mut s = 11u64;
    let mut met = 0;
    for round in 0..400 {
        let mut r = |m: u32| next(&mut s) % m;
        let items = I::random(&mut r);
        let mut instance = NodeInstance::<I, T>::new(build, knobs, 0, super::BEHIND);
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
