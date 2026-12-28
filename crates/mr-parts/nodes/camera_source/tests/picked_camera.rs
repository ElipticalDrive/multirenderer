use super::*;

/// A check meets every camera, and within a region, of each number a knob gives it, every one
/// that lies there: those level but for a slope where that much is allowed.
#[test]
fn a_check_meets_every_camera_and_every_one_of_each_region() {
    let level = |in_plane: f32| camera::level("in_plane").at(|_| in_plane.into());
    picked::holds(&views(&[]));
    picked::holds(&views(&[level(camera::IN_PLANE)]));
    picked::holds(&views(&[level(1e-3)]));
    picked::holds(&views(&[camera::BETWEEN]));
    assert!(views(&[level(1e-3)]).len() > views(&[level(camera::IN_PLANE)]).len());
}
