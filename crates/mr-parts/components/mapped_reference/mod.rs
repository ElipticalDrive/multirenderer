//! The reference of a mesh's query whose hits hold their place in the texture map, in `f64` from the
//! `f32` numbers the hit and the mesh hold: of a hit of weights w1, w2 on a triangle whose corners
//! have the coordinates a, b, c in its picture, `(1 - w1 - w2) a + w1 b + w2 c`, and how far they go
//! per unit of the world along it where its copy is placed, at most ([`reference::stretch`]) or along
//! the ray's way over it and across ([`reference::steps`]). A triangle naming no picture: a place
//! showing none; a hit on no triangle states none.
mod known;

use crate::edges::{
    instances::{self, Instance},
    ray_query::{self, Finds, Hit, Mapped, Members, Reach, Steps, Stretch, Weighed, Weights},
    triangles::{self, Triangle, reference},
};
use crate::nodes::mapped_query::{self, Mesh};
use crate::spot::{InPicture, Strides};
use mr_core::{Component, DynNode, Io, Ray};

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

impl<Q: Finds> Finds for Exact<Q> {
    fn find<S: Members>(&self, ray: &Ray, reach: Reach, none: S) -> Option<Hit<S>> {
        let Some(mesh) = self.mesh.as_ref().filter(|_| mapped_query::asked(none)) else { return self.inner.find(ray, reach, none) };
        let h = self.inner.find(ray, reach, ray_query::with_weights(none))?;
        let (place, most, way) = placed(mesh, h.part::<Weights>(), ray.dir);
        Some(h.kept_in(none).with::<Mapped>(|| place).with::<Stretch>(|| most).with::<Steps>(|| way))
    }
}

/// The node: the features it is made with, and whether it is given what the mesh's corners hold.
pub struct Node {
    features: mr_core::Chosen<holds::Features>,
    textured: bool,
}

/// Its query, for scalar code built together (`inner` compiled in where the build gives it as its
/// provider's own value) and its node's own `call` alike.
#[inline]
pub fn cast<Q: Finds, F: Members>(
    _: &Node, inner: Q, triangles: Option<&triangles::Value>, instances: Option<&instances::Value>, f: F,
) -> Exact<Q> {
    let triangles = if f.holds::<ray_query::MeshTextured>() { triangles } else { None };
    Exact { inner, mesh: triangles.map(|t| Mesh::of(t, instances)) }
}
crate::featured::featured!(cast<Q: Finds>(node: &Node, inner: Q, triangles: Option<&triangles::Value>,
    instances: Option<&instances::Value>) -> Exact<Q>;
    [mesh_textures: ray_query::MeshTextured]; open);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (triangles, instances) = mapped_query::mesh(io, self.textured);
        let query = cast(self, ray_query::input(io, 0), triangles, instances, self.features);
        ray_query::put(io, 0, query);
    }
}

pub type Is<'s> = crate::nodes::mapped_query::MappedQuery<'s>;

pub fn component() -> Component {
    crate::featured::by_view(Component {
        inputs: mapped_query::ports(),
        outputs: vec![mapped_query::query()],
        functions: vec![mapped_query::function(vec!["scalar"])],
        code: vec![("scalar", crate::featured::featured_code!("cast"; [mesh_textures]))],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        ..Component::new(
            "Reference: a mesh's query, each hit's place in the texture map weighed in f64 from what its triangle's corners hold.",
            mr_core::node_maker(|k| Box::new(Node { features: mr_core::made_with::<holds::Features>(k), textured: mapped_query::holds_corners(k) })),
        )
    })
}
