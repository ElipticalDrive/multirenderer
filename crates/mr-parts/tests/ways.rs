//! The tools' sizes are settings: the checker's `ways` (how many ways of providing one type it
//! tries) of its sampling, the sampler's size of pipeline. One way compares fewer
//! elements of a node with several providers of an input than the default, none more.
use mr_core::scoring::{Bench, Sampling, check};
use mr_core::{Meaning, MetaField, NodeType, node_maker, node_of, guard, meta};
use std::collections::BTreeMap;

fn total(name: &str, ways: usize) -> usize {
    let sampling = Sampling { seeds: vec![1], runs: 1, ways };
    check(&mr_testing::library(), name, &sampling).iter().filter_map(|s| s.outcome.as_ref().ok()).map(|i| i.total).sum()
}

#[test]
fn fewer_ways_compare_fewer_elements() {
    let lib = mr_parts::library();
    let mut fewer = None;
    for (name, _) in lib.nodes() {
        let (one, many) = (total(name, 1), total(name, Sampling::WAYS));
        assert!(one <= many, "{name}: one way {one}, the default {many}");
        if 0 < one && one < many {
            let two = total(name, 2);
            assert!(one <= two && two <= many, "{name}: {one} {two} {many}");
            fewer = Some(name);
            break;
        }
    }
    assert!(fewer.is_some(), "no node compares fewer elements with one way than with the default");
}

/// Per key of `name`'s check in `lib`, the elements compared: which ways fed it, by what they
/// compare.
fn keyed(lib: &Bench, name: &str) -> BTreeMap<String, usize> {
    let scores = check(lib, name, &Sampling { seeds: vec![1], runs: 1, ways: Sampling::WAYS });
    scores.iter().filter_map(|s| Some((guard::key(s), s.outcome.as_ref().ok()?.total))).collect()
}

/// What feeds a check is what is said to feed its inputs' types, whatever the library holds: with a node
/// type planted that gives a type many read (its reference first in the library), and a
/// generator of another type named nowhere, a technique reading both types keeps its keys and
/// what each compares. Named as feeding the type, the planted generator adds its runs and no key.
#[test]
fn a_part_added_feeds_no_check_until_it_is_named_so() {
    /// The planted node type.
    struct Planted;
    const NAME: &str = "depth_of_field";
    let lib = mr_testing::library();
    let made = lib.made();
    let consumer = lib.node(NAME).expect("listed");
    let colours = consumer.inputs.iter().position(|i| lib.feeds(i).contains(&"picked_colours")).expect("an input of colours");
    assert!(consumer.inputs.iter().any(|i| lib.feeds(i).contains(&"pixel_hits")), "an input of hits");

    let mut planted = lib.clone();
    let mut hits = made.part("pixel_rays").expect("a reference giving hits").node.clone();
    hits.inputs.retain(|i| i.name == "view");
    hits.functions.clear();
    hits.code.clear();
    planted.nodes_mut().insert(0, ("a_planted_reference", node_of::<Planted>(move || hits.clone())));
    planted.types_mut().push(("planted_hits", || {
        // The node type of hits of a query, taking the view alone.
        let types = mr_testing::library();
        let of = types.types().iter().find(|(n, _)| *n == "query_hits").expect("a node type").1();
        let view = *of.inputs.iter().find(|i| i.name == "view").expect("the view");
        NodeType { is: Some(std::any::TypeId::of::<Planted>()), inputs: vec![view], outputs: of.outputs, fields: &[MetaField::IS_COMPARED], ..Default::default() }
    }));
    let colour = made.part("picked_colours").expect("a generator").node.clone();
    planted.nodes_mut().insert(0, ("a_planted_generator", node_maker(move || colour.clone())));
    assert_eq!(meta::meaning(&planted, &planted.node("a_planted_reference").unwrap()), Some(Meaning::Reference));

    let before = keyed(&lib, NAME);
    assert!(!before.is_empty());
    assert_eq!(keyed(&planted, NAME), before);

    // Named so, it feeds: the planted library does differ.
    let colours = &consumer.inputs[colours];
    let by = [lib.feeds(colours), &["a_planted_generator"]].concat();
    let planted = planted.feeding(colours, &by);
    let listed = keyed(&planted, NAME);
    assert!(listed.keys().eq(before.keys()), "{listed:?} {before:?}");
    assert!(before.iter().all(|(k, n)| listed[k] > *n), "{listed:?} {before:?}");
}

/// The sampler's size of pipeline is a setting: the largest pipeline of many seeds grows with it,
/// and the default is the one `sample` makes.
#[test]
fn the_sampler_makes_pipelines_of_the_size_given() {
    use mr_core::sample::{INSTANCES, sample, sample_of};
    let lib = mr_testing::library();
    let largest = |instances: usize| (0..60u64).map(|seed| sample_of(&lib, seed, instances).instances.len()).max().unwrap();
    let (small, default, large) = (largest(2), largest(INSTANCES), largest(14));
    assert!(small < default && default < large, "{small} {default} {large}");
    for seed in 0..20 {
        assert_eq!(sample(&lib, seed), sample_of(&lib, seed, INSTANCES));
    }
}

/// How long a window's judgement covers is a setting of its pacing: runs are made at a rate wanted
/// are judged at once when it covers no time, and not within the default two seconds.
#[test]
fn a_window_judges_over_the_stretch_given() {
    use mr_parts::paced::Live;
    let judged = |stretch: f64| {
        let mut live = Live::new("g", None, Some(1000.0), None).unwrap().stretched(stretch);
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            live.asked();
            live.given();
        }
        live.judged().len()
    };
    assert!(judged(0.0) > 0, "no stretch: nothing judged");
    assert_eq!(judged(Live::STRETCH), 0, "the default stretch judged within a few milliseconds");
}
