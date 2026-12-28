use super::*;

#[test]
fn a_check_meets_every_list_and_every_number_is_finite() {
    picked::holds(&lists());
    assert!(lists().iter().all(|(_, l)| l.iter().all(|i| i.m.iter().flatten().all(|v| v.is_finite()))));
}

/// Those whose copies place cells on cells, some with copies, are met whole within the region.
#[test]
fn a_check_meets_every_whole_list_of_the_region() {
    let whole = picked::inside(lists(), &instances::WHOLE);
    picked::holds(&whole);
    assert!(whole.len() < lists().len() && whole.iter().any(|(_, l)| !l.is_empty()));
}
