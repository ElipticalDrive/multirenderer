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

/// Made without some of its features, the node gives the answers of the rest: a share one number
/// without coloured shadows.
#[test]
fn without_coloured_shadows_a_share_is_one_number() {
    let c = node();
    let new = c.new.clone();
    let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: vec!["coloured_shadows"], ..k.clone() })), ..c };
    for k in known::grey() {
        mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("{e}"));
    }
}
