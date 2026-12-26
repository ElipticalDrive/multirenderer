//! A heightfield march: steps a ray column by column through a heightfield's (x, z) bounds
//! (Amanatides and Woo in the plane) and stops at the first column whose solid span the ray
//! meets while over it. One ray per call, any camera. It hits what a walk stepping cell by cell
//! would: the faces of columns and the ends of their spans are crossed in the order met, of
//! those met at once in the one order ([`crate::crossing`]), and each column and span holds
//! `[lo, hi)` per axis.
use crate::{
    edges::{
        heightfield::{self, Heightfield},
        ray_query::{self, Rules},
    },
    nodes::height_query::march::{March, Unknown},
};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, Io, Out, Read, Write};

/// The march ([`March`], nothing known of what lies ahead) in WGSL.
const WGSL: &str = "
// The cell on an axis (origin `o`, direction `d`, its faces' place `a`) once the faces crossed before
// the crossing of place `by` at `t` are, from cell `first` on; by < 0: that cell.
fn $self.reached(o: f32, d: f32, a: i32, t: f32, by: i32, first: i32) -> i32 {
    if (by < 0 || d == 0.0) { return first; }
    let up = d > 0.0;
    let step = select(-1, 1, up);
    var c = i32(floor(o + d * t));
    loop {
        if ((c - first) * step <= 0) { break; }
        let tx = (f32(c + select(1, 0, up)) - o) / d;
        if (tx < t || (tx == t && a < by)) { break; }
        c -= step;
    }
    if ((c - first) * step < 0) { c = first; }
    loop {
        let tx = (f32(c + select(0, 1, up)) - o) / d;
        if (!(tx < t || (tx == t && a < by))) { break; }
        c += step;
    }
    return c;
}

// Whether the crossing at t of place a comes before another.
fn $self.before(t: f32, a: i32, u: f32, b: i32) -> bool {
    return t < u || (t == u && a < b);
}

fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {
    var miss: $type.query;
    let lo = $heightfield.bounds_min();
    let hi = $heightfield.bounds_max();
    if (any(hi <= lo)) { return miss; }
    let o = vec2<f32>(ray.origin.x, ray.origin.z);
    let d = vec2<f32>(ray.dir.x, ray.dir.z);
    let lof = vec2<f32>(lo);
    let hif = vec2<f32>(hi);
    var t = tmin;
    var t_out = tmax;
    var axis = -1;
    let place = crossing_places(ray.dir > vec3<f32>(0.0));
    // The place of what the ray crossed into this column (negative at the start).
    var by = -1;
    for (var a = 0; a < 2; a++) {
        let under = o[a] < lof[a];
        let over = o[a] >= hif[a];
        if (select(under, over, d[a] > 0.0) || (d[a] == 0.0 && over)) { return miss; }
        if (d[a] == 0.0) { continue; }
        let near = (select(hif[a], lof[a], d[a] > 0.0) - o[a]) / d[a];
        let far = (select(lof[a], hif[a], d[a] > 0.0) - o[a]) / d[a];
        let later = $self.before(t, by, near, place[2 * a]);
        if (select(over, under, d[a] > 0.0) && later && (near > tmin || d[a] < 0.0)) { t = near; axis = a; by = place[2 * a]; }
        t_out = min(t_out, far);
    }
    if (!(t <= t_out)) { return miss; }
    let step = select(vec2<i32>(-1), vec2<i32>(1), d > vec2<f32>(0.0));
    // The cell on each axis where the ray is asked from: a face met just there is crossed going up,
    // not yet going down.
    var begun = vec3<i32>(floor(ray.origin));
    if (tmin > 0.0) {
        for (var a = 0; a < 3; a++) {
            begun[a] = $self.reached(ray.origin[a], ray.dir[a], place[a], tmin, select(0, CROSSING_AFTER, ray.dir[a] > 0.0), begun[a]);
        }
    }
    var cell: vec2<i32>;
$holds query.orientation
    var normal = vec3<i32>(0);
$end
    for (var a = 0; a < 2; a++) {
        if (axis == a) {
            cell[a] = select(hi[a] - 1, lo[a], step[a] > 0);
        } else {
            cell[a] = $self.reached(o[a], d[a], place[2 * a], t, by, begun[2 * a]);
        }
        if (cell[a] < lo[a] || cell[a] >= hi[a]) { return miss; }
    }
$holds query.orientation
    if (axis == 0) { normal.x = -step.x; }
$end
$holds query.orientation
    if (axis == 1) { normal.z = -step.y; }
$end
    let oy = ray.origin.y;
    let dy = ray.dir.y;
    let limit = (hi.x - lo.x) + (hi.y - lo.y) + 1;
    for (var n = 0; n < limit; n++) {
        var nx = FAR;
        var nz = FAR;
        if (d.x != 0.0) { nx = (f32(cell.x + select(0, 1, step.x > 0)) - o.x) / d.x; }
        if (d.y != 0.0) { nz = (f32(cell.y + select(0, 1, step.y > 0)) - o.y) / d.y; }
        let i = select(1, 0, $self.before(nx, place.x, nz, place.z));
        let leave = select(nz, nx, i == 0);
        let c = $heightfield.column(cell.x, cell.y);
        if (c.material != 0u) {
            let b = f32(c.bottom);
            let top = f32(c.top) + 1.0;
            let inside = begun.y >= c.bottom && begun.y <= c.top;
            let ahead = inside || (dy != 0.0 && (begun.y < c.bottom) == (dy > 0.0));
            var y0 = FAR;
            var y1 = FAR;
            if (dy != 0.0) {
                y0 = (select(top, b, dy > 0.0) - oy) / dy;
                y1 = (select(b, top, dy > 0.0) - oy) / dy;
            }
            let within = by >= 0 && $self.before(t, by, y1, place.y) && (inside || !$self.before(t, by, y0, place.y));
            if (ahead && (within || (by < 0 && inside))) {
                let y = clamp($self.reached(oy, dy, place.y, t, by, begun.y), c.bottom, c.top);
                var h: $type.query;
                h.t = t; h.cx = cell.x; h.cy = y; h.cz = cell.y; h.material = c.material;
$holds query.orientation
                h.nx = f32(normal.x); h.ny = f32(normal.y); h.nz = f32(normal.z);
$end
                return h;
            }
            let met = $self.before(y0, place.y, leave, place[2 * i]) && (by < 0 || $self.before(t, by, y0, place.y));
            if (ahead && !inside && y0 <= t_out && met) {
                let y = select(c.top, c.bottom, dy > 0.0);
                var h: $type.query;
                h.t = y0; h.cx = cell.x; h.cy = y; h.cz = cell.y; h.material = c.material;
$holds query.orientation
                h.nx = 0.0; h.ny = select(1.0, -1.0, dy > 0.0); h.nz = 0.0;
$end
                return h;
            }
        }
        t = select(nz, nx, i == 0);
        cell[i] += step[i];
        if (t > t_out || cell[i] < lo[i] || cell[i] >= hi[i]) { return miss; }
$holds query.orientation
        normal = vec3<i32>(0);
$end
$holds query.orientation
        if (i == 0) { normal.x = -step.x; } else { normal.z = -step.y; }
$end
        by = place[2 * i];
    }
    return miss;
}
";

/// The node.
pub struct Node;

/// Its query, for scalar code built together (the heightfield compiled in where the build gives
/// it as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn cast<H: Heightfield>(_: &Node, heightfield: H) -> March<H, Unknown> {
    March::over(heightfield, Unknown)
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let field: &heightfield::Value = io.input(0);
        ray_query::put(io, 0, cast(self, field.clone()));
    }
}

pub type Is<'s> = crate::nodes::height_query::HeightQuery<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![heightfield::port("heightfield").code("wgsl", crate::crossing::WGSL)],
        outputs: vec![ray_query::port("query").gives(ray_query::ORIENTATION)],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::Calls }],
            writes: vec![Write::Output { port: 0, how: Out::Callable }],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{cast}"))],
        meta: &[("is", "technique")],
        // It hits what a walk stepping face by face through the columns' cells does; in wgsl, of
        // faces met at once, by the one the device's division rounds nearer.
        cases: Rules::stepping(),
        loss: ray_query::DIVIDED,
        ..Component::new(
            "Steps column by column through the heightfield to the first solid span the ray meets.",
            mr_core::node_maker(|_| Box::new(Node)),
        )
    }
}
