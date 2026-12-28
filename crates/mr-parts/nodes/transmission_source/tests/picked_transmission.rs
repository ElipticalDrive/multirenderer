use super::*;

#[test]
fn a_check_meets_every_list_each_share_from_0_to_1() {
    picked::holds(&lists());
    assert!(lists().iter().all(|(_, l)| l.iter().all(|t| (0.0..=1.0).contains(&t.share))));
}
