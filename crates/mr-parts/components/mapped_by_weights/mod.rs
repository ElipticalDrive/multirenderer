//! A mesh's query whose hits hold their place in the texture map, found from the weights the hit
//! holds: the corners' coordinates weighted by them ([`triangles::mapped`]) in `f32`, only where a
//! reader reads the place; and where one reads them, how far they go per unit of the world along the
//! triangle as the instance of its copy, where one does, turns and scales its edges: at most
//! ([`triangles::stretch`]), or along the ray's way over it and across ([`triangles::steps`]).
//! The same in WGSL. Without the feature `mesh_textures` the query as it
//! is.
use crate::edges::{
    the_world::meshes::instances::{self, Instance},
    ray_query::{self, Finds, Hit, Mapped, Members, Reach, Steps, Stretch, Weighed, Weights},
    the_world::meshes::triangles::{self, Cornered, meet::sub},
};
use crate::nodes::mapped_query::{self, Mesh};
use crate::spot::InPicture;
use crate::nodes::mapped_query::{In, Out};
use mr_core::{Component, DynNode, Io, Ray};

/// The query of `inner`, over `mesh` (none without the feature).
pub struct Mapping<Q> {
    inner: Q,
    mesh: Option<Mesh>,
}

/// What the corners of the triangle of `mesh` of the id `id` hold and its two edges, where it shows a
/// picture; else the place of a hit on it.
#[inline]
fn shown(mesh: &Mesh, id: u32) -> Result<(Cornered, [[f32; 3]; 2]), InPicture> {
    let edges = |t: &triangles::Triangle| [sub(t.corners[1], t.corners[0]), sub(t.corners[2], t.corners[0])];
    let turned = |i: &Instance, e: [f32; 3]| i.m.map(|[x, y, z, _]| x * e[0] + y * e[1] + z * e[2]);
    let there = mesh.hit(id, edges, turned).ok_or(InPicture::NONE)?;
    if there.0.picture == 0 { Err(InPicture::PLAIN) } else { Ok(there) }
}

impl<Q: Finds> Finds for Mapping<Q> {
    #[inline]
    fn find<S: Members>(&self, ray: &Ray, reach: Reach, none: S) -> Option<Hit<S>> {
        match &self.mesh {
            Some(mesh) if mapped_query::asked(none) => {
                let h = self.inner.find(ray, reach, ray_query::with_weights(none))?;
                let Weighed(w, id) = h.part::<Weights>();
                let h = h.kept_in(none);
                Some(match shown(mesh, id) {
                    Err(place) => h.with::<Mapped>(|| place),
                    Ok((Cornered { picture, at }, [e1, e2])) => h
                        .with::<Mapped>(|| InPicture { picture: picture + 1, at: triangles::mapped(at, w) })
                        .with::<Stretch>(|| triangles::stretch(e1, e2, at))
                        .with::<Steps>(|| triangles::steps(e1, e2, at, ray.dir)),
                })
            }
            _ => self.inner.find(ray, reach, none),
        }
    }
}

/// The same in WGSL.
const WGSL: &str = "
$with mesh_textures
// a - b of two products, 0 where they round to the same number: a device may fuse one of them into
// the difference, which then is what rounding took of it, and edges on one line had an area.
fn $self.apart(a: f32, b: f32) -> f32 { return select(a - b, 0.0, bitcast<u32>(a) == bitcast<u32>(b)); }
fn $self.crossed(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return vec3<f32>($self.apart(a.y * b.z, a.z * b.y), $self.apart(a.z * b.x, a.x * b.z), $self.apart(a.x * b.y, a.y * b.x));
}
$holds query.stretch
// How far u and v each go at most per unit of the world along the triangle of edges e1 and e2,
// going up by d1 and d2 along them (triangles::stretch).
fn $self.stretch(e1: vec3<f32>, e2: vec3<f32>, d1: vec2<f32>, d2: vec2<f32>) -> vec2<f32> {
    let area = length($self.crossed(e1, e2));
    if (area == 0.0) { return vec2<f32>(0.0); }
    return vec2<f32>(length(d1.x * e2 - d2.x * e1), length(d1.y * e2 - d2.y * e1)) / area;
}
$end
$holds query.steps
// How far u and v go there per unit of the world along the way a ray of direction dir goes over the
// triangle, and across it (triangles::steps).
fn $self.steps(e1: vec3<f32>, e2: vec3<f32>, d1: vec2<f32>, d2: vec2<f32>, dir: vec3<f32>) -> vec4<f32> {
    let up = $self.crossed(e1, e2);
    let area = length(up);
    if (area == 0.0) { return vec4<f32>(0.0); }
    let n = up / area;
    var across = $self.crossed(n, dir);
    if (length(across) == 0.0) { across = $self.crossed(n, e1); }
    across = across / length(across);
    let way = cross(across, n);
    let gu = (d1.x * e2 - d2.x * e1) / area;
    let gv = (d1.y * e2 - d2.y * e1) / area;
    return vec4<f32>(dot(gu, across), dot(gv, across), -dot(gu, way), -dot(gv, way));
}
$end
$end
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    let h = $inner.cast(ray, tmin, tmax);
    var out = $as.query.inner(h);
$with mesh_textures
$holds query.mapped
$else
$holds query.stretch
$else
$holds query.steps
$else
    // Nobody asks what the corners hold.
    return out;
$end
$end
$end
    if (h.id != 0u && $count.triangles != 0u) {
        let tri = $any.triangles((h.id - 1u) % $count.triangles);
$holds query.mapped
        out.tex = tri.tex + 1u;
$end
        if (tri.tex != 0u) {
            let a = vec2<f32>(tri.au, tri.av);
            let d1 = vec2<f32>(tri.bu, tri.bv) - a;
            let d2 = vec2<f32>(tri.cu, tri.cv) - a;
$holds query.mapped
            let at = a + h.w1 * d1 + h.w2 * d2;
            out.tu = at.x;
            out.tv = at.y;
$end
            let corner = vec3<f32>(tri.ax, tri.ay, tri.az);
            var e1 = vec3<f32>(tri.bx, tri.by, tri.bz) - corner;
            var e2 = vec3<f32>(tri.cx, tri.cy, tri.cz) - corner;
            let copy = (h.id - 1u) / $count.triangles;
            if (copy < $count.instances) {
                let i = $any.instances(copy);
                let x = vec3<f32>(i.m00, i.m10, i.m20);
                let y = vec3<f32>(i.m01, i.m11, i.m21);
                let z = vec3<f32>(i.m02, i.m12, i.m22);
                e1 = e1.x * x + e1.y * y + e1.z * z;
                e2 = e2.x * x + e2.y * y + e2.z * z;
            }
$holds query.stretch
            let s = $self.stretch(e1, e2, d1, d2);
            out.su = s.x;
            out.sv = s.y;
$end
$holds query.steps
            let w = $self.steps(e1, e2, d1, d2, ray.dir);
            out.lu = w.x;
            out.lv = w.y;
            out.wu = w.z;
            out.wv = w.w;
$end
        }
    }
$end
    return out;
}
";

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
) -> Mapping<Q> {
    let triangles = if f.holds::<ray_query::MeshTextured>() { triangles } else { None };
    Mapping { inner, mesh: triangles.map(|t| Mesh::of(t, instances)) }
}
crate::featured::featured!(cast<Q: Finds>(node: &Node, inner: Q, triangles: Option<&triangles::Value>,
    instances: Option<&instances::Value>) -> Mapping<Q>;
    [mesh_textures: ray_query::MeshTextured]; open);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (triangles, instances) = mapped_query::mesh(io, self.textured);
        let query = cast(self, ray_query::input(io, In::inner), triangles, instances, self.features);
        ray_query::put(io, Out::query, query);
    }
}

pub type Is<'s> = crate::nodes::mapped_query::MappedQuery<'s>;

pub fn component() -> Component {
    crate::featured::by_view(Component {
        inputs: mapped_query::ports(),
        outputs: vec![mapped_query::query()],
        own: mapped_query::own(),
        functions: vec![mapped_query::function(vec!["scalar", "wgsl"])],
        code: vec![("wgsl", WGSL), ("scalar", crate::featured::featured_code!("cast"; [mesh_textures]))],
        tested: mr_core::tested_by(crate::parts::MappedQuery::MappedReference),
        // On the CPU the place's sum in f32 alone. On a GPU the query it asks rounds there too: the
        // distance by 2931 steps seen on NVIDIA, the place following its weights by 730.
        loss: mr_core::Loss::Rounding(&[("cpu", 10), ("gpu", 2931)]),
        ..Component::new(
            "A mesh's query, each hit's place in the texture map the coordinates its triangle's corners hold weighted by the hit's weights, going as far per unit of the world as the triangle does where its copy is placed.",
            mr_core::node_maker(|k| Box::new(Node { features: mr_core::made_with::<holds::Features>(k), textured: mapped_query::holds_corners(k) })),
        )
    })
}
