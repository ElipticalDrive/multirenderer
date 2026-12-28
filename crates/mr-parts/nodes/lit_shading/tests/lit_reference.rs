use crate::checks::nodes::lit_shading::references::lit_reference::known;
use super::*;

/// Made without some of its features, the node gives the answers of the rest: each set's its own
/// (those with every feature are the ones it is trusted by), an input there only with what is left out
/// not connected, as in a pipeline.
#[test]
fn each_feature_left_out_gives_its_answers() {
    let without = [
        ("transparency", known::opaque()), ("lighting", known::unlit()),
        ("media_between_surfaces", known::clear()),
    ];
    for (without, answers) in without {
        let c = node();
        let new = c.new.clone();
        let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: vec![without], ..k.clone() })), ..c };
        for mut k in answers {
            for run in &mut k.runs {
                run.inputs.iter_mut().zip(&c.inputs).filter(|(_, port)| !port.exists(|f| f != without)).for_each(|(input, _)| *input = None);
            }
            mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("without {without}: {e}"));
        }
    }
}
