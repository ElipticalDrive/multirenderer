//! Faces drawn into the screen by the GPU's rasteriser: each face is drawn over the pixels the
//! camera bounds it to, every pixel's ray is met with the face exactly, and the nearest hit per
//! pixel wins (a scatter). Back faces are skipped. Nothing hit: `Hit::MISS`.
use crate::edges::{
    camera::{self, Camera},
    camera_data,
    faces::{self, Face},
    field,
    ray_query::{self, Hit, Members},
};
use crate::formed::Items;
use crate::nodes::face_hits::{In, Out};
use mr_core::{InputRole, Nearest, Node};

struct NodeInstance;

/// The cover of a face (pixels the camera bounds it to) and its exact meet at one pixel.
const WGSL: &str = concat!("
fn $self.plane(face: Face) -> vec4<f32> {
    let normal = vec3<i32>(face.nx, face.ny, face.nz);
    var a = 0u;
    if (normal.y != 0) { a = 1u; } else if (normal.z != 0) { a = 2u; }
    let n = f32(normal[a]);
    return vec4<f32>(f32(a), n, f32(vec3<i32>(face.cx, face.cy, face.cz)[a] + select(0, 1, n > 0.0)), 0.0);
}

fn $self.hits_cover(faces: Face) -> vec4<u32> {
    let p = $self.plane(faces);
    let a = u32(p.x);
    var lo = vec3<f32>(vec3<i32>(faces.cx, faces.cy, faces.cz));
    var hi = lo + vec3<f32>(1.0);
    lo[a] = p.z;
    hi[a] = p.z;
    return $camera.bounds(lo, hi, $call.extent);
}

fn $self.hits_at(faces: Face, px: vec2<u32>) {
    let screen = $call.extent;
    let cell = vec3<i32>(faces.cx, faces.cy, faces.cz);
    let p = $self.plane(faces);
    let a = u32(p.x);
    let b = (a + 1u) % 3u;
    let c = (a + 2u) % 3u;
    let n = p.y;
    let plane = p.z;
    let lo = vec3<f32>(cell);
    let ray = $camera.ray(px, screen);
    let d = ray.dir[a];
    if (d * n >= 0.0) { return; }
    let t = (plane - ray.origin[a]) / d;
    if (!(t >= 0.0 && t <= f32($knob.view_reach))) { return; }
    // Within the square, by products (the edge type's test, its sign known: -n).
    let w = -n * (plane - ray.origin[a]);
    let pb = w * ray.dir[b];
    let pc = w * ray.dir[c];
    let e = -n * d;
    if (!(pb >= (lo[b] - ray.origin[b]) * e && pb <= (lo[b] + 1.0 - ray.origin[b]) * e)) { return; }
    if (!(pc >= (lo[c] - ray.origin[c]) * e && pc <= (lo[c] + 1.0 - ray.origin[c]) * e)) { return; }
    var h: $type.hits;
    h.t = t; h.cx = cell.x; h.cy = cell.y; h.cz = cell.z; h.material = faces.material;
$holds hits.orientation
    h.nx = f32(faces.nx); h.ny = f32(faces.ny); h.nz = f32(faces.nz);
$end
", ray_query::placed_wgsl!("h"), "
    $scatter.hits(px.y * screen.x + px.x, t, h);
}
");

#[mr_macros::functions]
impl NodeInstance {
    /// Each face drawn by the rasteriser.
    #[function(gives = Out::hits)]
    fn hits<O: Members>(
        &self,
        held: O,
        extent: [u32; 2],
        camera: impl Camera,
        faces: impl Items<Face>,
    ) -> impl Fn(usize, &mut Nearest<Hit<O>>);
}

pub fn node() -> Node {
    let hits = ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).gives(ray_query::ORIENTATION));
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), faces::port(In::faces), camera_data::port(In::view)],
        outputs: vec![hits.sized(In::view.extent(&camera_data::PIXELS))],
        code: vec![("wgsl", WGSL)],
        // A GPU rounds the camera's ray, so one meeting an edge exactly falls on either side of it.
        cases: mr_core::Cases { keeps: vec![mr_core::Keeps { case: "ray_through_cell_edge", mode: "either_side", ..Default::default() }], ..Default::default() },
        ..Node::new(mr_core::instance_maker(|k| {
            // Read by its text: asked here, so that a change of it makes the node anew.
            camera_data::far(k);
            Box::new(NodeInstance)
        }))
    })
}
