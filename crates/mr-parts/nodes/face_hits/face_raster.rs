//! Faces drawn into an image of the size given: each face is intersected exactly with the ray of
//! every pixel the camera bounds it to, and the nearest hit per pixel wins (a scatter). Back faces
//! are skipped. Nothing hit: `Hit::miss(gives)`.
use crate::edges::{
    camera::{self, Camera},
    faces::{self, Face},
    field,
    ray_query::{self, Hit, Members},
    camera_data,
    view_reach::{self, ViewReach},
};
use crate::formed::Items;
use crate::nodes::face_hits::{In, Out};
use mr_core::{HoldsParts, InputRole, Nearest, Node};

pub struct NodeInstance {
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// Where the ray through `px` meets `face` from its front, if within `tmax`.
#[inline]
fn meet<O: Members>(
    cam: &impl Camera,
    face: &Face,
    px: [u32; 2],
    screen: [u32; 2],
    tmax: f32,
    gives: O,
) -> Option<Hit<O>> {
    let a = face.axis();
    let n = face.normal[a] as f32;
    let ray = cam.ray(px, screen);
    let d = ray.dir[a];
    if d * n >= 0.0 {
        return None;
    }
    let plane = (face.cell[a] + (n > 0.0) as i32) as f32;
    let t = (plane - ray.origin[a]) / d;
    if !(0.0..=tmax).contains(&t) {
        return None;
    }
    for b in [(a + 1) % 3, (a + 2) % 3] {
        let lo = face.cell[b] as f32;
        if !crate::probe::within(plane - ray.origin[a], d, lo - ray.origin[b], lo + 1.0 - ray.origin[b], ray.dir[b]) {
            return None;
        }
    }
    Some(Hit::of(gives, t, face.cell, face.material).orientation(|| face.normal.map(f32::from)).placed(&ray))
}

/// The face's four corners.
fn corners(face: &Face) -> [[f32; 3]; 4] {
    let a = face.axis();
    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
    let base = face.cell.map(|v| v as f32);
    let plane = base[a] + (face.normal[a] > 0) as i32 as f32;
    [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]].map(|[u, v]| {
        let mut p = base;
        p[a] = plane;
        p[b] += u;
        p[c] += v;
        p
    })
}

/// The same in WGSL, one call per face.
const WGSL: &str = concat!("
fn $self.hits(faces: Face) {
    let screen = $call.extent;
    let cell = vec3<i32>(faces.cx, faces.cy, faces.cz);
    let normal = vec3<i32>(faces.nx, faces.ny, faces.nz);
    var a = 0u;
    if (normal.y != 0) { a = 1u; } else if (normal.z != 0) { a = 2u; }
    let b = (a + 1u) % 3u;
    let c = (a + 2u) % 3u;
    let n = f32(normal[a]);
    let plane = f32(cell[a] + select(0, 1, n > 0.0));
    var lo = vec3<f32>(cell);
    var hi = lo + vec3<f32>(1.0);
    lo[a] = plane;
    hi[a] = plane;
    let tmax = $view_reach.far();
    let r = $camera.bounds(lo, hi, screen);
    for (var y = r.y; y < r.w; y++) {
        for (var x = r.x; x < r.z; x++) {
            let ray = $camera.ray(vec2<u32>(x, y), screen);
            let d = ray.dir[a];
            if (d * n >= 0.0) { continue; }
            let t = (plane - ray.origin[a]) / d;
            if (!(t >= 0.0 && t <= tmax)) { continue; }
            // Within the square, by products (the edge type's test, its sign known: -n).
            let w = -n * (plane - ray.origin[a]);
            let pb = w * ray.dir[b];
            let pc = w * ray.dir[c];
            let e = -n * d;
            if (!(pb >= (lo[b] - ray.origin[b]) * e && pb <= (hi[b] - ray.origin[b]) * e)) { continue; }
            if (!(pc >= (lo[c] - ray.origin[c]) * e && pc <= (hi[c] - ray.origin[c]) * e)) { continue; }
            var h: $type.hits;
            h.t = t; h.cx = cell.x; h.cy = cell.y; h.cz = cell.z; h.material = faces.material;
$holds hits.orientation
            h.nx = f32(normal.x); h.ny = f32(normal.y); h.nz = f32(normal.z);
$end
", ray_query::placed_wgsl!("h"), "
            $scatter.hits(y * screen.x + x, t, h);
        }
    }
}
");

impl HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each face drawn: every pixel it is met through from its front, with the distance and the hit.
    #[inline]
    #[function(gives = Out::hits)]
    pub fn hits<O: Members>(
        &self,
        held: O,
        extent: [u32; 2],
        camera: impl Camera,
        faces: impl Items<Face>,
        view_reach: impl ViewReach,
    ) -> impl Fn(usize, &mut Nearest<Hit<O>>) {
        let (face, tmax) = (faces.own(), view_reach.far());
        move |i, hits| {
            let face = face(i);
            let [x0, y0, x1, y1] = camera.bounds(&corners(&face), extent);
            for px in (y0..y1).flat_map(|y| (x0..x1).map(move |x| [x, y])) {
                if let Some(hit) = meet(&camera, &face, px, extent, tmax, held) {
                    hits.put(px, hit.t, hit);
                }
            }
        }
    }
}

pub fn node() -> Node {
    let hits = ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).gives(ray_query::ORIENTATION));
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), faces::port(In::faces), camera_data::port(In::view), view_reach::port(In::view_reach)],
        outputs: vec![hits.sized(In::view.extent(&camera_data::PIXELS))],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: camera::AS_ROUNDED.to_vec(), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { held: ray_query::held_out(k, Out::hits) })),
        )
    })
}
