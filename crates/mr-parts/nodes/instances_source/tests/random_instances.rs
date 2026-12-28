use super::*;

/// Whole ones lie in their region, turned ones among them; the others do not.
#[test]
fn whole_ones_place_cells_on_cells() {
    let made = |whole| (0..8).map(|run| (0..6).map(|k| NodeInstance { seed: 1, count: 6, range: 8, whole, run }.instance(k)).collect()).map(|l| Arc::new(l) as instances::Value).collect::<Vec<_>>();
    let inside = |l: &instances::Value| instances::WHOLE.contains(&(Box::new(l.clone()) as mr_core::Value));
    assert!(made(true).iter().all(inside) && !made(false).iter().any(inside));
    assert!(made(true).iter().flat_map(|l| l.iter()).filter(|i| i.m[0][0] == 0.0).count() > 10);
}
