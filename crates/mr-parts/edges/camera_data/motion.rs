//! The motion of a view's camera ([`Motion`]): the moment the view is of and, from it, the terms of
//! the camera's motion, by which alone its readers put the camera at another moment
//! ([`View::camera_at`]; [`camera_at_wgsl`] in WGSL).
//!
//! A term is a derivative by time, the first in units a second, the next a second squared: of the
//! eye's place along x, y and z, and of the angles the direction looked in has turned by, about the
//! upright axis (from x towards z) and up. A view holds [`MOST`]; how many its readers follow is the
//! view's knob `motion_terms` ([`TERMS`]), and whoever gives views fits that many
//! to the views it gave before ([`tell`]). All 0, as where nobody says any: the camera stands still.
//!
//! The moment is of a clock of the view's own, in microseconds, going round after 71 minutes: only
//! what lies between two moments means anything, within half of that. While the camera stands and is
//! told to, the clock stands too, so that a view of nothing new is the same value.
use super::View;
use mr_core::math::{Vec3, add, dot, scale, sub};
use mr_core::{Field, InputKnob, KnobDecl, Number};

/// The terms a view holds.
pub(crate) const MOST: usize = 3;

/// How many terms of its motion the readers of the view follow.
pub(super) const TERMS: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "motion_terms",
        default: Some(1.0),
        doc: "How many terms of the camera's motion are told and followed: its velocity, its acceleration and the change of that; 0: none, every move is a jump.",
        range: Some((0.0, MOST as f64)),
        step: 1.0,
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: true,
    widens: false,
};

/// How many terms a node made with `k` follows ([`TERMS`]; WGSL: `$knob.motion_terms`).
#[allow(dead_code)]
pub(crate) fn terms(k: &mr_core::Knobs) -> usize {
    k.recompiled(TERMS.knob.name).expect("a view reaches every node instance following its motion") as usize
}

/// The motion of a view's camera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// The view's moment, in microseconds.
    pub moment: u32,
    /// Each term: of the eye's x, y and z, of the angle about the upright axis and of that up.
    pub terms: [[f32; 5]; MOST],
}

/// The words of its stored form: the moment, then term by term.
pub(super) const WORDS: usize = 1 + 5 * MOST;

/// Its fields by name.
pub(super) const NAMES: [&str; WORDS] = [
    "moment", "dx1", "dy1", "dz1", "dyaw1", "dpitch1", "dx2", "dy2", "dz2", "dyaw2", "dpitch2", "dx3", "dy3", "dz3", "dyaw3", "dpitch3",
];

/// Its fields, the first at word `at`.
pub(super) const fn fields(at: usize) -> [Field; WORDS] {
    let mut all = [Field { name: "moment", word: at, number: Number::U32 }; WORDS];
    let mut i = 1;
    while i < WORDS {
        all[i] = Field { name: NAMES[i], word: at + i, number: Number::F32 };
        i += 1;
    }
    all
}

/// Its fields in WGSL, among a `View`'s.
macro_rules! fields_wgsl {
    () => {
        ", moment: u32, dx1: f32, dy1: f32, dz1: f32, dyaw1: f32, dpitch1: f32, dx2: f32, dy2: f32, dz2: f32, dyaw2: f32, dpitch2: f32, dx3: f32, dy3: f32, dz3: f32, dyaw3: f32, dpitch3: f32"
    };
}
pub(super) use fields_wgsl;

impl Motion {
    pub(super) fn words(&self) -> Vec<u32> {
        [self.moment].into_iter().chain(self.terms.iter().flatten().map(|f| f.to_bits())).collect()
    }

    pub(super) fn of(words: &[u32]) -> Motion {
        Motion { moment: words[0], terms: std::array::from_fn(|k| std::array::from_fn(|c| f32::from_bits(words[1 + 5 * k + c]))) }
    }
}

/// The word of term `k`'s angle up, of a motion's words.
pub(super) const fn pitch(k: usize) -> usize {
    1 + 5 * k + 4
}

/// `look` turned about the upright axis by `yaw` and up by `pitch`, its length kept; one straight up
/// or down faces along x.
fn turned(look: Vec3, yaw: f32, pitch: f32) -> Vec3 {
    let flat = (look[0] * look[0] + look[2] * look[2]).sqrt();
    let faces = if flat > 0.0 { [look[0] / flat, look[2] / flat] } else { [1.0, 0.0] };
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    let ahead = flat * cp - look[1] * sp;
    [ahead * (faces[0] * cy - faces[1] * sy), look[1] * cp + flat * sp, ahead * (faces[0] * sy + faces[1] * cy)]
}

impl View {
    /// Where the camera stands at the moment `at` by the first `terms` terms of its motion: the
    /// eye, and from it to the point looked at.
    pub fn camera_at(&self, at: u32, terms: usize) -> [Vec3; 2] {
        let t = at.wrapping_sub(self.motion.moment) as i32 as f32 * 1e-6;
        let mut by = [0.0; 5];
        for k in (0..terms.min(MOST)).rev() {
            by = std::array::from_fn(|c| (by[c] + self.motion.terms[k][c]) * (t / (k + 1) as f32));
        }
        [add(self.eye, [by[0], by[1], by[2]]), turned(sub(self.target, self.eye), by[3], by[4])]
    }

    /// How far, in units of distance, this view's camera, put at the moment of `then` by `terms`
    /// terms of its motion, stands from `then`'s: the eye, or the point one unit before it,
    /// whichever is further off.
    pub fn off(&self, then: &View, terms: usize) -> f32 {
        let [eye, look] = self.camera_at(then.motion.moment, terms);
        let ahead = |v: Vec3| scale(v, 1.0 / dot(v, v).sqrt());
        let moved = sub(eye, then.eye);
        let before = add(moved, sub(ahead(look), ahead(sub(then.target, then.eye))));
        dot(moved, moved).max(dot(before, before)).sqrt()
    }
}

/// [`View::camera_at`] and [`View::off`] in WGSL, of the node including them: `$self.off(VIEW, then)`,
/// `VIEW` written by [`moving_wgsl`] and `then` the eye, the point looked at and the moment of the view
/// before. The terms followed are those the view's knob says.
#[allow(unused_macros)]
macro_rules! camera_at_wgsl {
    () => {
        "
fn $self.turned(look: vec3<f32>, yaw: f32, pitch: f32) -> vec3<f32> {
    let flat = sqrt(look.x * look.x + look.z * look.z);
    var faces = vec2<f32>(1.0, 0.0);
    if (flat > 0.0) { faces = vec2<f32>(look.x / flat, look.z / flat); }
    let ahead = flat * cos(pitch) - look.y * sin(pitch);
    return vec3<f32>(ahead * (faces.x * cos(yaw) - faces.y * sin(yaw)), look.y * cos(pitch) + flat * sin(pitch), ahead * (faces.x * sin(yaw) + faces.y * cos(yaw)));
}
fn $self.camera_at(eye: vec3<f32>, look: vec3<f32>, moment: u32, moved: array<vec3<f32>, 3>, turns: array<vec2<f32>, 3>, at: u32) -> array<vec3<f32>, 2> {
    let t = f32(bitcast<i32>(at - moment)) * 1e-6;
    var m = moved;
    var a = turns;
    var by = vec3<f32>(0.0);
    var turn = vec2<f32>(0.0);
    for (var k = u32($knob.motion_terms); k > 0u; k -= 1u) {
        by = (by + m[k - 1u]) * (t / f32(k));
        turn = (turn + a[k - 1u]) * (t / f32(k));
    }
    return array<vec3<f32>, 2>(eye + by, $self.turned(look, turn.x, turn.y));
}
fn $self.off(eye: vec3<f32>, look: vec3<f32>, moment: u32, moved: array<vec3<f32>, 3>, turns: array<vec2<f32>, 3>, eye_then: vec3<f32>, target_then: vec3<f32>, then: u32) -> f32 {
    let at = $self.camera_at(eye, look, moment, moved, turns, then);
    let gone = at[0] - eye_then;
    let seen = target_then - eye_then;
    let ahead = gone + (at[1] * (1.0 / sqrt(dot(at[1], at[1]))) - seen * (1.0 / sqrt(dot(seen, seen))));
    return sqrt(max(dot(gone, gone), dot(ahead, ahead)));
}
"
    };
}
#[allow(unused_imports)]
pub(crate) use camera_at_wgsl;

/// The view named `$v` in WGSL as the first arguments of [`camera_at_wgsl`]'s functions.
#[allow(unused_macros)]
macro_rules! moving_wgsl {
    ($v:literal) => {
        concat!(
            "vec3<f32>(", $v, ".x, ", $v, ".y, ", $v, ".z), vec3<f32>(", $v, ".tx, ", $v, ".ty, ", $v, ".tz) - vec3<f32>(", $v, ".x, ", $v, ".y, ", $v, ".z), ",
            $v, ".moment, array<vec3<f32>, 3>(vec3<f32>(", $v, ".dx1, ", $v, ".dy1, ", $v, ".dz1), vec3<f32>(", $v, ".dx2, ", $v, ".dy2, ", $v, ".dz2), vec3<f32>(", $v, ".dx3, ", $v, ".dy3, ", $v, ".dz3)), ",
            "array<vec2<f32>, 3>(vec2<f32>(", $v, ".dyaw1, ", $v, ".dpitch1), vec2<f32>(", $v, ".dyaw2, ", $v, ".dpitch2), vec2<f32>(", $v, ".dyaw3, ", $v, ".dpitch3))"
        )
    };
}
#[allow(unused_imports)]
pub(crate) use moving_wgsl;

/// The eye of `v`, then the angles it looks at: about the upright axis from x towards z, and up.
fn place(v: &View) -> [f64; 5] {
    let d = [0, 1, 2].map(|k| f64::from(v.target[k]) - f64::from(v.eye[k]));
    let [x, y, z] = v.eye.map(f64::from);
    [x, y, z, d[2].atan2(d[0]), d[1].atan2(d[0].hypot(d[2]))]
}

/// Tells `view`, in its stored form, the motion that led to it ([`Motion::led`]),
/// the views `before` it in theirs.
pub(super) fn tell(view: &mut [u32], before: &[Vec<u32>], passed: u32, terms: usize, jumped: bool) {
    let before: Vec<View> = before.iter().map(|b| View::of(b)).collect();
    let led = Motion::led(&View::of(view), &before, passed, terms, jumped);
    view[super::PLACE..super::WORDS].copy_from_slice(&led.words());
}

impl Motion {
    /// The motion that led to `now`, given `passed` microseconds after the last, through the views
    /// `before` it (the newest first): that of as few terms as pass through the last `terms` of them,
    /// so that it leads back to each. None `before`: its clock begins, the camera standing.
    /// `jumped`: it was set where it is, not moved there, so it has no motion, and leads back to none
    /// of them.
    pub(crate) fn led(now: &View, before: &[View], passed: u32, terms: usize, jumped: bool) -> Motion {
        let mut motion = Motion::default();
        let Some(last) = before.first() else { return motion };
        let from = place(now);
        // The seconds from now to each view before, and how its place differs, an angle the short way.
        let mut points: Vec<(f64, [f64; 5])> = vec![];
        for then in before.iter().take(if jumped { 0 } else { terms.min(MOST) }) {
            let ago = f64::from(passed) + f64::from(last.motion.moment.wrapping_sub(then.motion.moment));
            let mut by = place(then);
            for c in 0..5 {
                by[c] -= from[c];
            }
            by[3] -= (by[3] / std::f64::consts::TAU).round() * std::f64::consts::TAU;
            points.push((-ago * 1e-6, by));
        }
        for c in 0..5 {
            let of: Vec<(f64, f64)> = points.iter().map(|p| (p.0, p.1[c])).collect();
            for (k, term) in through(&of).into_iter().enumerate() {
                motion.terms[k][c] = term as f32;
            }
        }
        let stands = motion.terms == Motion::default().terms && (now.eye, now.target) == (last.eye, last.target);
        motion.moment = last.motion.moment.wrapping_add(if stands { 0 } else { passed });
        motion
    }
}

/// The derivatives at 0, from the first on, of the polynomial of the least degree that is 0 there
/// and passes through `points` (each a place other than 0 and its value).
fn through(points: &[(f64, f64)]) -> Vec<f64> {
    let n = points.len();
    let at = |j: usize| if j == 0 { 0.0 } else { points[j - 1].0 };
    // Newton's divided differences over 0 and the points.
    let mut d: Vec<f64> = std::iter::once(0.0).chain(points.iter().map(|p| p.1)).collect();
    for k in 1..=n {
        for j in (k..=n).rev() {
            d[j] = (d[j] - d[j - 1]) / (at(j) - at(j - k));
        }
    }
    // Their sum by powers: `basis` is the product of the factors so far.
    let (mut sum, mut basis) = (vec![0.0; n + 1], vec![1.0]);
    for (k, d) in d.iter().enumerate().skip(1) {
        let mut next = vec![0.0; basis.len() + 1];
        for (p, b) in basis.iter().enumerate() {
            next[p + 1] += b;
            next[p] -= b * at(k - 1);
        }
        basis = next;
        basis.iter().enumerate().for_each(|(p, b)| sum[p] += d * b);
    }
    let mut factorial = 1.0;
    (1..=n)
        .map(|p| {
            factorial *= p as f64;
            sum[p] * factorial
        })
        .collect()
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
