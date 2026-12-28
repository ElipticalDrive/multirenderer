use super::*;

#[test]
fn a_check_meets_every_sky_each_number_from_0_to_1() {
    picked::holds(&lights());
    assert!(lights().iter().all(|(_, l)| l.sky.iter().chain(&l.sides).all(|c| (0.0..=1.0).contains(c))));
}
