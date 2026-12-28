//! The sides of a cell, numbered once for whoever needs them: hits' places on their faces, the
//! pictures on a material's sides; and where a ray meets one, decided once for whoever asks.

/// The side of a cell a surface of orientation `n` looks most towards: 0 to 5 for +x, -x, +y,
/// -y, +z, -z (the axis of its largest coordinate, of equal ones the first, by its sign); all
/// zero (a ray starting inside a cell) as facing up (+y).
#[inline]
pub fn side(n: [f32; 3]) -> usize {
    if n == [0.0; 3] {
        return 2;
    }
    let mut axis = 0;
    for a in 1..3 {
        if n[a].abs() > n[axis].abs() {
            axis = a;
        }
    }
    2 * axis + usize::from(n[axis] < 0.0)
}

/// How far the way `w` in the world goes across `side` of a cell and down it, as seen from outside
/// (what `ray_query::place` measures a place by). The same in WGSL: `levels_across`, of the levels.
pub fn across(side: usize, [x, y, z]: [f64; 3]) -> [f64; 2] {
    match side {
        0 => [-z, -y],
        1 => [z, -y],
        2 => [x, z],
        3 => [x, -z],
        4 => [x, -y],
        _ => [-x, -y],
    }
}

/// Where the ray from `o` along `d` meets the unit square that is the side of `cell` facing
/// `normal` (one axis, plus or minus one), from its front, if it does: t >= 0, edges included.
/// Whether the point met is within the square is decided by products of distances
/// ([`within`]), so of two squares sharing an edge one is met by every ray through it.
pub fn meet(cell: [i32; 3], normal: [i8; 3], o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let a = normal.iter().position(|&n| n != 0).expect("a side has a normal");
    let s = normal[a] as f32;
    if d[a] * s >= 0.0 {
        return None;
    }
    let plane = cell[a] as f32 + if s > 0.0 { 1.0 } else { 0.0 };
    let t = (plane - o[a]) / d[a];
    if t < 0.0 {
        return None;
    }
    let lo = cell.map(|c| c as f32);
    let inside = (0..3)
        .filter(|&b| b != a)
        .all(|b| within(plane - o[a], d[a], lo[b] - o[b], lo[b] + 1.0 - o[b], d[b]));
    inside.then_some(t)
}

/// Whether, where the ray has gone `w` along axis a (its direction there `da`), it has gone
/// between `lo` and `hi` (both included) along axis b (`db` there): `lo <= w / da * db <= hi`
/// by products alone, so the squares on either side of an edge (each the other's `w` and bound)
/// compare the same two products, and not both find the ray past it.
#[inline]
pub fn within(w: f32, da: f32, lo: f32, hi: f32, db: f32) -> bool {
    let s = da.signum();
    let p = s * (w * db);
    p >= s * (lo * da) && p <= s * (hi * da)
}

/// Orders sides of cells of equal t for references and probes: by cell (z, y, x), then normal.
pub fn tie_key(cell: [i32; 3], normal: [i8; 3]) -> ([i32; 3], [i8; 3]) {
    ([cell[2], cell[1], cell[0]], normal)
}

/// [`side`] in WGSL, `ray_query_side(n)`: declared by every ray query port (its WGSL draws on
/// it) and by any other port whose readers need it (a picture per side).
pub const WGSL: &str = "
// The side a surface of orientation n looks most towards, 0 to 5 (ray_query::side).
fn ray_query_side(n: vec3<f32>) -> u32 {
    if (all(n == vec3<f32>(0.0))) { return 2u; }
    let a = abs(n);
    var axis = 0u;
    if (a.y > a.x) { axis = 1u; }
    if (a.z > a[axis]) { axis = 2u; }
    return 2u * axis + select(0u, 1u, n[axis] < 0.0);
}

";
