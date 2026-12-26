//! The one order in which a ray passes planes across the axes that it meets at one distance (it
//! meets an edge or a corner), the same for blocks and for cells stepped through.

/// The place in that order, 0 to 5, of a plane across axis `a`, the ray going `up` along it or down: x,
/// y, z of those it moves down, then z, y, x of those it moves up, as the ray moved aside by less than
/// any number does (most along x, least along z). So what it enters by several faces at once it
/// comes into by the last of them, the one of least normal.
#[inline]
pub const fn place(a: usize, up: bool) -> usize {
    if up { 5 - a } else { a }
}

/// A place after every plane's; before every one is 0, no plane's place being less.
pub const AFTER: usize = 6;

/// The axis across which a ray from `o` along `d` comes into the box from `lo` to `hi`, which it meets
/// from outside: that of the last of the planes it comes in by. None where it moves along no axis.
/// The box alone tells it, however it was found.
#[inline]
pub fn into(o: [f32; 3], d: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> Option<usize> {
    let met = |a: usize| ((if d[a] > 0.0 { lo[a] } else { hi[a] } - o[a]) / d[a], place(a, d[a] > 0.0));
    let later = |x: &(f32, usize), y: &(f32, usize)| x.0.total_cmp(&y.0).then_with(|| x.1.cmp(&y.1));
    (0..3).filter(|&a| d[a] != 0.0).max_by(|&x, &y| later(&met(x), &met(y)))
}

/// The same in WGSL, of the three axes at once: `crossing_places(up)`; `crossing_into(o, d, lo, hi)`,
/// -1 for none; and what a walk's every step asks, `crossing_first(t, up)`, which of three planes met at the distances `t` is passed first, with
/// `crossing_passed(t, up)` it draws on. These two say the order by its short form: of two planes
/// met at once that across the lower axis is passed first where the ray moves down along it, else last.
/// Declared by the ports of whoever draws on it.
pub const WGSL: &str = "
// The places of planes across x, y and z in the order a ray passes those it meets at one t (crossing::place).
fn crossing_places(up: vec3<bool>) -> vec3<i32> {
    return select(vec3<i32>(0, 1, 2), vec3<i32>(5, 4, 3), up);
}
const CROSSING_AFTER: i32 = 6;
// The axis across which a ray comes into a box it meets from outside (crossing::into).
fn crossing_into(o: vec3<f32>, d: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> i32 {
    let place = crossing_places(d > vec3<f32>(0.0));
    var axis = -1;
    var last = 0.0;
    for (var a = 0; a < 3; a++) {
        if (d[a] == 0.0) { continue; }
        let met = (select(hi[a], lo[a], d[a] > 0.0) - o[a]) / d[a];
        if (axis < 0 || met > last || (met == last && place[a] > place[axis])) { last = met; axis = a; }
    }
    return axis;
}
// Of planes across x, y and z met at t, none before 0, the ray going up (1) or down (0) along each: a
// number for each, no more than the bits of a later axis's t where it is passed before that plane.
fn crossing_passed(t: vec3<f32>, up: vec3<i32>) -> vec3<i32> {
    return bitcast<vec3<i32>>(t) + up;
}
// The axis of the one passed first.
fn crossing_first(t: vec3<f32>, up: vec3<i32>) -> i32 {
    let bits = bitcast<vec3<i32>>(t);
    let passed = crossing_passed(t, up);
    let y = bits.y < passed.x;
    return select(select(0, 1, y), 2, bits.z < select(passed.x, passed.y, y));
}
";

/// The short form the WGSL steps by is the order of the places.
#[test]
fn of_two_planes_the_lower_axis_s_is_first_where_the_ray_moves_down_along_it() {
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        for ups in [[false, false], [false, true], [true, false], [true, true]] {
            assert_eq!(place(a, ups[0]) < place(b, ups[1]), !ups[0], "{a} and {b}, up {ups:?}");
        }
    }
}
