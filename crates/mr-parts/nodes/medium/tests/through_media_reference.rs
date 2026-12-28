use crate::checks::nodes::medium::references::through_media_reference::known;
use super::*;
use crate::edges::media_reach;

/// Media are gathered as far as is asked: up to 4 from the eye.
#[test]
fn media_end_where_their_reach_does() {
    let c = node();
    let new = c.new.clone();
    let without = move |k: &mr_core::Knobs| {
        let held_in = k.held_in.iter().copied().filter(|(_, held)| *held != "media_between_surfaces").collect();
        new(&mr_core::Knobs { held_in, ..k.clone() })
    };
    let c = Node { new: mr_core::instance_maker(without), ..c };
    for k in known::near() {
        let k = crate::held_tests::asking(&c, k, "media_reach", media_reach::held(4.0));
        mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// Made for a view asking for less, the node gives the answers of the rest: without media between
/// surfaces it goes on through what lets light through, without transparency (whatever else is
/// asked) up to the first thing met.
#[test]
fn a_view_asking_for_less_is_answered_so() {
    for (left_out, answers) in [(&["media_between_surfaces"][..], known::through()), (&["transparency"], known::answers()), (&["transparency", "media_between_surfaces"], known::answers())] {
        let c = node();
        let new = c.new.clone();
        let asked = move |k: &mr_core::Knobs| {
            let held_in = k.held_in.iter().copied().filter(|(_, held)| !left_out.contains(held)).collect();
            new(&mr_core::Knobs { held_in, ..k.clone() })
        };
        let c = Node { new: mr_core::instance_maker(asked), ..c };
        for k in answers {
            mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("without {left_out:?}: {e}"));
        }
    }
}
