//! What the references of cameras share, written once for them to draw on: vectors in `f64`
//! ([`sub`], [`dot`], [`cross`], [`unit`]), a camera's axes aimed from the eye at the target with y up
//! ([`aimed`]).
pub use crate::through::{V, cross, dot, sub};

pub fn unit(a: V) -> V {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|x| x / l)
}

/// A camera's eye and the three axes of its view.
pub(crate) struct Axes {
    pub eye: V,
    pub forward: V,
    pub right: V,
    pub up: V,
}

/// The axes of a camera looking from `eye` at `target`, y up: right is forward × up.
pub(crate) fn aimed(eye: [f32; 3], target: [f32; 3]) -> Axes {
    let eye = eye.map(f64::from);
    let forward = unit(sub(target.map(f64::from), eye));
    let right = unit(cross(forward, [0.0, 1.0, 0.0]));
    Axes { eye, forward, right, up: cross(right, forward) }
}
