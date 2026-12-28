use crate::checks::nodes::light_shares::generators::sampled_shares::known;
use super::*;
use crate::edges::light_reach;

/// What stands 1200 away shadows a point where the lights reach 2000.
#[test]
fn a_light_reaches_as_far_as_it_is_asked_to() {
    let c = reference();
    let farther = |k| crate::held_tests::asking(&c, k, "light_reach", light_reach::held(2000.0));
    mr_core::known::run(&c, &farther(known::far(0.0))).unwrap_or_else(|e| panic!("{e}"));
    assert!(mr_core::known::run(&c, &farther(known::far(1.0))).is_err());
}

/// Made without some of its features, the node gives the answers of the rest: each set's its
/// own (those with every feature are the ones it is trusted by).
#[test]
fn each_feature_left_out_gives_its_answers() {
    let sets: [(&[&'static str], _); 4] = [
        (&["extent"], known::answers()),
        (&["coloured_shadows"], known::answers()),
        (&["textures"], known::untextured()),
        (&["transparency", "coloured_shadows"], known::opaque()),
    ];
    for (without, answers) in sets {
        let c = reference();
        let new = c.new.clone();
        let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: without.to_vec(), ..k.clone() })), ..c };
        for k in answers {
            mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("without {without:?}: {e}"));
        }
    }
}
