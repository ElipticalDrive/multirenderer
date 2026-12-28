//! A second part of hits, planted (compiled only with the feature `planted`, which the crate's
//! own tests turn on): [`Mark`], a word declared beside the orientation ([`super::declared`]),
//! given by one planted query ([`plane`]) and read by one planted reader ([`reader`]). No other
//! node names it: primary rays carry it from the query to their hits and face shading reads
//! the orientation beside it, unchanged. Not parts: in no list of the library; the tests below
//! add them.
use std::sync::atomic::{AtomicU64, Ordering};

use crate::reach::Reach;
use mr_core::{
    Access, Node, Domain, DynInstance, ElementPart, FnDecl, InputRole, Io, KnobDecl, Number,
    OutputRole, Ray, TypePart,
};

use super::{Asked, Finds, Full, Held, Hit, Members, RayQuery, Set};

mr_core::roles! { in { marked, rays, query } out { query, rays, met } }

/// The planted part's name.
pub const MARK: &str = "mark";

/// The mark a [`Plane`] gives its hits.
pub const GIVEN: u32 = 5;

/// Marks computed so far by [`Plane`]s.
pub static MARKS: AtomicU64 = AtomicU64::new(0);

/// A word on a hit, given on demand.
pub struct Mark;

impl ElementPart for Mark {
    const PART: TypePart = TypePart { name: MARK, doc: "a word planted by the tests", needs: &[] };
    type Value = u32;
    const NONE: u32 = 0;
    const FIELDS: &'static [(&'static str, Number)] = &[(MARK, Number::U32)];
    #[inline]
    fn write(v: &u32, out: &mut Vec<u32>) {
        out.push(*v);
    }
    #[inline]
    fn read(w: &[u32]) -> u32 {
        w[0]
    }
}

/// The plane y = 0 seen from above, material 1: hit by a ray going down from above it, its
/// orientation up and its mark [`GIVEN`] (counted in [`MARKS`]).
pub struct Plane;

impl Finds for Plane {
    fn find<S: Members>(&self, ray: &Ray, reach: Reach, none: S) -> Option<Hit<S>> {
        if !(ray.dir[1] < 0.0 && ray.origin[1] > 0.0) {
            return None;
        }
        let t = -ray.origin[1] / ray.dir[1];
        if !reach.holds(t) {
            return None;
        }
        let hit = Hit::of(none, t, super::cell_behind(ray, t, [0.0, 1.0, 0.0], super::BEHIND), 1).orientation(|| [0.0, 1.0, 0.0]);
        Some(hit.with::<Mark>(|| {
            MARKS.fetch_add(1, Ordering::Relaxed);
            GIVEN
        }))
    }
}

/// The plane's node.
pub struct PlaneInstance;

/// Its query, for scalar code built together and its node alike.
#[inline]
pub fn cast(_: &PlaneInstance) -> Plane {
    Plane
}

impl DynInstance for PlaneInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        super::put(io, Out::query, cast(self));
    }
}

const PLANE_WGSL: &str = "
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    var h: $type.query;
    if (!(ray.dir.y < 0.0 && ray.origin.y > 0.0)) { return h; }
    let t = -ray.origin.y / ray.dir.y;
    if (!(t >= tmin && t <= tmax)) { return h; }
    let cell = ray_query_cell_behind(ray, t, vec3<f32>(0.0, 1.0, 0.0), 1.0 / 1024.0);
    h.t = t; h.cx = cell.x; h.cy = cell.y; h.cz = cell.z; h.material = 1u;
$holds query.orientation
    h.nx = 0.0; h.ny = 1.0; h.nz = 0.0;
$end
$holds query.mark
    h.mark = 5u;
$end
    return h;
}
";

/// The planted query: the plane, giving the orientation and the mark.
pub fn plane() -> Node {
    Node {
        outputs: vec![super::port(Out::query).gives(super::ORIENTATION).gives(MARK)],
        functions: vec![FnDecl {
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("wgsl", PLANE_WGSL), ("scalar", concat!(module_path!(), "::{cast}"))],
        doc: "Planted: the plane y = 0, its hits marked.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(PlaneInstance)))
    }
}

/// The hits of a query that hold the mark [`GIVEN`] (asked of it beside what its reader asks), as
/// hits holding what the reader asks; the others missed.
struct Marked(Asked);

impl Finds for Marked {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let mark = Full::position::<Mark>().expect("the mark declared");
        let asked = Held::new(none.bits() | 1 << mark);
        self.0.find(ray, reach, asked).filter(|h| h.part::<Mark>() == GIVEN).map(|h| h.kept_in(none))
    }
}

/// The reader's node.
struct ReaderInstance;

impl DynInstance for ReaderInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let q = super::input(io, In::marked);
        super::put(io, Out::query, Marked(q));
    }
}

const READER_WGSL: &str = "
fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    let h = $marked.cast(ray, tmin, tmax);
    var miss: $type.query;
    if (h.mark != 5u) { return miss; }
    return $as.query.marked(h);
}
";

/// The planted reader: a query of the hits of the one it reads that hold the mark [`GIVEN`]
/// (carrying every other part).
pub fn reader() -> Node {
    Node {
        inputs: vec![super::port(In::marked).reads(MARK)],
        outputs: vec![super::port(Out::query).carries(In::marked)],
        functions: vec![FnDecl {
            reads: vec![In::marked.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("wgsl", READER_WGSL)],
        doc: "Planted: the hits of its query marked as the plane marks them.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(ReaderInstance)))
    }
}

/// Gives the batch of `count` rays [`crate::random::ray`] draws, starting and aimed within 24
/// cells of the origin.
struct BatchInstance(u32);

impl DynInstance for BatchInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let rays = (0..self.0).map(|i| crate::random::ray(i, 7, 24, false).0).collect();
        io.write::<super::batch::Value>(Out::rays, std::sync::Arc::new(rays));
    }
}

/// The planted batch of rays.
pub fn batch() -> Node {
    Node {
        outputs: vec![super::batch::port(Out::rays)],
        knobs: vec![KnobDecl { name: "count", default: Some(100.0), step: 1.0, ..Default::default() }],
        functions: vec![FnDecl {
            writes: vec![Out::rays.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("give", Domain::Once)
        }],
        doc: "Planted: a batch of rays.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(BatchInstance(k.get("count") as u32))))
    }
}

/// Casts every ray of its batch.
struct CastInstance;

impl DynInstance for CastInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let query = super::input(io, In::query);
        let met = |r: &Ray| {
            let h: Hit = query.cast(r, Reach::to(1000.0)).unwrap_or(Hit::MISS);
            Ray { origin: [h.t, h.material.into(), r.dir[0]], dir: h.cell.map(|c| c as f32) }
        };
        let met = io.read::<super::batch::Value>(In::rays).iter().map(met).collect();
        io.write::<super::batch::Value>(Out::met, std::sync::Arc::new(met));
    }
}

/// The planted caster of a batch, one call a ray; what each met is told as a ray: `t`, the
/// material and the ray's own `dx`, then the cell. `how`: how it says it reads the batch.
pub fn cast_batch(how: Access) -> Node {
    Node {
        inputs: vec![super::batch::port(In::rays), super::port(In::query)],
        outputs: vec![super::batch::port(Out::met)],
        functions: vec![FnDecl {
            reads: vec![In::rays.read(how), In::query.read(Access::Calls)],
            writes: vec![Out::met.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("cast", In::rays.items())
        }],
        doc: "Planted: what each ray of a batch meets.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(CastInstance)))
    }
}
