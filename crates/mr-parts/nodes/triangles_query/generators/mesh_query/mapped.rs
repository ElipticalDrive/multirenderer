//! The mesh a query's hits are on as reads of its texture map need it ([`Mesh`]: which triangle and
//! copy a hit names, what the corners hold), and the query whose hits hold their place in that map
//! ([`Exact`]), in `f64` from the `f32` numbers the hit and the mesh hold: of a hit of weights w1, w2
//! on a triangle whose corners have the coordinates a, b, c in its picture, `(1 - w1 - w2) a + w1 b +
//! w2 c`, and how far they go per unit of the world along it where its copy is placed, at most
//! ([`reference::stretch`]) or along the ray's way over it and across ([`reference::steps`]). A
//! triangle naming no picture: a place showing none; a hit on no triangle states none. What the
//! generator gives, and the reference of the node type that maps a mesh's hits.
use crate::edges::{
    the_world::meshes::instances::{self, Instance},
    ray_query::{self, Finds, Hit, Mapped, Members, Reach, Steps, Stretch, Weighed, Weights},
    the_world::meshes::triangles::{self, Coordinates, Cornered, Triangle, reference},
};
use crate::spot::{InPicture, Strides};
use mr_core::Ray;

/// Whether hits holding the parts `none` holds hold any of what [`Exact`] gives.
#[inline]
pub(crate) fn asked(none: impl Members) -> bool {
    none.holds::<Mapped>() || none.holds::<Stretch>() || none.holds::<Steps>()
}

/// The mesh hits are on: its triangles and where instances place its copies, if they do.
pub struct Mesh {
    triangles: triangles::Value,
    copies: Option<instances::Value>,
}

impl Mesh {
    #[inline]
    pub(crate) fn of(triangles: &triangles::Value, copies: Option<&instances::Value>) -> Mesh {
        Mesh { triangles: triangles.clone(), copies: copies.cloned() }
    }

    /// What the corners of the triangle a hit of the id `id` is on hold, and its two edges from the
    /// first corner as the instance of its copy turns and scales them, by `turned` (in place where
    /// none places it); none where it is on no triangle. Over copies of a mesh of n triangles the
    /// triangles are listed copy by copy ([`Weights`]): the id less one is n times the copy plus the
    /// triangle.
    #[inline]
    pub(crate) fn hit<N: Copy>(&self, id: u32, edges: impl Fn(&Triangle) -> [[N; 3]; 2], turned: impl Fn(&Instance, [N; 3]) -> [N; 3]) -> Option<(Cornered, [[N; 3]; 2])> {
        let k = (id as usize).checked_sub(1)?;
        let n = self.triangles.len();
        let own = k.checked_rem(n)?;
        let held = self.triangles.part::<Coordinates>(own);
        let edges = edges(&self.triangles[own]);
        let by = self.copies.as_ref().and_then(|c| c.get(k / n));
        Some((held, by.map_or(edges, |i| edges.map(|e| turned(i, e)))))
    }
}

/// The query of `inner`, over `mesh` (none without the feature).
pub struct Exact<Q> {
    inner: Q,
    mesh: Option<Mesh>,
}

/// The place in the texture map of a hit along `dir` on `mesh` weighing its corners so, how far its
/// coordinates go there at most, and by the ray's way.
fn placed(mesh: &Mesh, Weighed([w1, w2], id): Weighed, dir: [f32; 3]) -> (InPicture, [f32; 2], Strides) {
    let edges = |t: &Triangle| {
        let [a, b, c] = t.corners.map(|p| p.map(f64::from));
        [reference::sub(b, a), reference::sub(c, a)]
    };
    let turned = |i: &Instance, e: [f64; 3]| i.m.map(|row| (0..3).map(|c| f64::from(row[c]) * e[c]).sum());
    let Some((held, [e1, e2])) = mesh.hit(id, edges, turned) else { return (InPicture::NONE, [0.0; 2], Strides::NONE) };
    if held.picture == 0 {
        return (InPicture::PLAIN, [0.0; 2], Strides::NONE);
    }
    let at = held.at.map(|c| c.map(f64::from));
    let (w1, w2) = (f64::from(w1), f64::from(w2));
    let place = [0, 1].map(|i| ((1.0 - w1 - w2) * at[0][i] + w1 * at[1][i] + w2 * at[2][i]) as f32);
    let [along, across] = reference::steps(e1, e2, at, dir.map(f64::from)).map(|s| s.map(|x| x as f32));
    let most = reference::stretch(e1, e2, at).map(|s| s as f32);
    (InPicture { picture: held.picture + 1, at: place }, most, Strides { along, across })
}

impl<Q> Exact<Q> {
    /// The query of `inner` over the mesh of `triangles`, its copies placed by `instances`; without
    /// the mesh the query as it is.
    #[inline]
    pub fn of(inner: Q, triangles: Option<&triangles::Value>, instances: Option<&instances::Value>) -> Exact<Q> {
        Exact { inner, mesh: triangles.map(|t| Mesh::of(t, instances)) }
    }
}

impl<Q: Finds> Finds for Exact<Q> {
    fn find<S: Members>(&self, ray: &Ray, reach: Reach, none: S) -> Option<Hit<S>> {
        let Some(mesh) = self.mesh.as_ref().filter(|_| asked(none)) else { return self.inner.find(ray, reach, none) };
        let h = self.inner.find(ray, reach, ray_query::with_weights(none))?;
        let (place, most, way) = placed(mesh, h.part::<Weights>(), ray.dir);
        Some(h.kept_in(none).with::<Mapped>(|| place).with::<Stretch>(|| most).with::<Steps>(|| way))
    }
}

/// The generator's query, as [`super::query`], each hit holding its place in the texture map.
#[inline]
pub fn query(instance: &super::Mapping, triangles: &triangles::Value) -> Exact<super::Mesh> {
    Exact::of(super::query(&instance.0, triangles), Some(triangles), None)
}
