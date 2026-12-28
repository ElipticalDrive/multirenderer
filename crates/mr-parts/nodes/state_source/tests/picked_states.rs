use super::*;

#[test]
fn a_check_meets_every_state() {
    picked::holds(&states());
    assert!(states().iter().all(|(why, s)| s.state().is_some() || *why == "nothing stated"));
}
