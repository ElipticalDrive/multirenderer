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

/// Of the views a run gives, the second and the fourth lead back to the one before, the third does
/// not; and the first of every run leads back to the first of all.
#[test]
fn a_run_meets_a_motion_told_and_a_jump() {
    let views = poses::picked(33, 33);
    for i in 1..views.len() {
        let place = i % mr_core::scoring::Sampling::RUNS;
        let off = views[i].1.off(&views[if place == 0 { 0 } else { i - 1 }].1, 1);
        assert!(if place == 2 { off > 1.0 } else { off < 1e-3 }, "{}: {off} off", views[i].0);
    }
}
