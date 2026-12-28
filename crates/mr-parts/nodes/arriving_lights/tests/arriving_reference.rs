use crate::checks::nodes::arriving_lights::references::arriving_reference::known;
use super::*;
use crate::edges::light_reach;

/// The truth goes as far as the lights reach: a lid 100 away is met at 1000, not at 50.
#[test]
fn the_truth_reaches_as_far_as_the_lights() {
    let c = node();
    let near = |k| crate::held_tests::asking(&c, k, "light_reach", light_reach::held(50.0));
    let [met, past] = [true, false].map(|met| move || known::lid(met));
    assert!(mr_core::known::run(&c, &met()).is_ok() && mr_core::known::run(&c, &past()).is_err());
    assert!(mr_core::known::run(&c, &near(past())).is_ok() && mr_core::known::run(&c, &near(met())).is_err());
}
