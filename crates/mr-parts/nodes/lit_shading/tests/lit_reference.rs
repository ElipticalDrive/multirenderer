use super::*;

/// Made without some of its features, the node gives the answers of the rest: each set's its own
/// (those with every feature are the ones it is trusted by).
#[test]
fn each_feature_left_out_gives_its_answers() {
    let without = [
        ("transparency", known::opaque()), ("coloured_shadows", known::grey()), ("lighting", known::unlit()),
        ("media_between_surfaces", known::clear()),
    ];
    for (without, answers) in without {
        let c = node();
        let new = c.new.clone();
        let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: vec![without], ..k.clone() })), ..c };
        for k in answers {
            mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("without {without}: {e}"));
        }
    }
}
