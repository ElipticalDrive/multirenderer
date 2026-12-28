use crate::checks::nodes::direct_lights::references::direct_reference::known;
use super::*;

/// Made without coloured shadows, a share is one number.
#[test]
fn without_coloured_shadows_a_share_is_one_number() {
    let c = node();
    let new = c.new.clone();
    let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: vec![COLOURED_SHADOWS.name], ..k.clone() })), ..c };
    for k in known::grey() {
        mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("{e}"));
    }
}
