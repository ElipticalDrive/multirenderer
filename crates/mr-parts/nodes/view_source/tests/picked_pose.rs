use super::*;

/// A check meets every view, none looking straight up or down; an output of odd sides gives
/// them all in their region.
#[test]
fn a_check_meets_every_view() {
    let views = poses::picked(33, 33);
    picked::holds(&views);
    for (why, v) in &views {
        assert!(camera_data::ODD.contains(&(Box::new(*v) as mr_core::Value)), "{why}: not of an odd size");
        assert!((v.target[0] - v.eye[0]).hypot(v.target[2] - v.eye[2]) >= 1.0, "{why}: straight up or down");
    }
}
