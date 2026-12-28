use super::*;

/// The truth goes as far as the view's lights reach: a lid 100 away is met at 1000, not at 50.
#[test]
fn the_truth_reaches_as_far_as_the_view_s_lights() {
    let c = node();
    let new = c.new.clone();
    let nearer = move |k: &mr_core::Knobs| {
        let recompiling = k.recompiling.iter().map(|&(n, v)| (n, if n == "light_reach" { 50.0 } else { v })).collect();
        new(&mr_core::Knobs { recompiling, ..k.clone() })
    };
    let near = Node { new: mr_core::instance_maker(nearer), ..c.clone() };
    let [met, past] = [true, false].map(known::lid);
    assert!(mr_core::known::run(&c, &met).is_ok() && mr_core::known::run(&c, &past).is_err());
    assert!(mr_core::known::run(&near, &past).is_ok() && mr_core::known::run(&near, &met).is_err());
}
