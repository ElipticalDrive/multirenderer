//! The library's declarations are made once and kept: what the checker asks of every node
//! (its node type, meaning, references, the library's refusals) makes no node again, so
//! its cost grows with the number of nodes, not with its square. Counted by
//! [`mr_core::Library::nodes_made`].
use mr_core::scoring::Bench;
use mr_core::{scoring, meta};

#[test]
fn the_checker_makes_each_node_once() {
    let lib = mr_parts::library();
    let n = lib.nodes().len();
    let before = lib.nodes_made();
    let made = lib.made();
    assert_eq!(lib.nodes_made() - before, n, "made once each");
    let before = lib.nodes_made();
    for p in &made.parts {
        let c = &p.node;
        assert_eq!(meta::type_of(&lib, c).map(|t| t.0), made.type_name(p), "{}", p.name);
        assert_eq!(meta::meaning(&lib, c), p.meaning, "{}", p.name);
        let _ = scoring::references_of(&lib, c);
        let _ = scoring::has_reference(&lib, c);
        let _ = meta::refusal(&lib, p.name, c);
    }
    assert!(meta::refused(&lib).is_empty());
    assert_eq!(meta::meanings(&lib).len(), n);
    let again = lib.nodes_made() - before;
    println!("{n} nodes: made {n} times, then {again} more while every one was asked about");
    assert_eq!(again, 0, "asking about every node made nodes again");
    // A copy holds them, also once its list changed: only what the list no longer has is gone.
    let mut copy = lib.clone();
    copy.nodes_mut().pop();
    let before = copy.nodes_made();
    assert_eq!(copy.made().parts.len(), n - 1);
    assert_eq!(copy.nodes_made() - before, 0);
}

/// A library of more nodes than a fixed table could hold, each that judges none copied twice
/// under its own name (a copy: a closure giving the original's declaration; a reference or a
/// probe copied would tie with its original, which the library refuses), is made and checked as
/// the small one: each declaration made once, every copy of the type and meaning of its original,
/// nothing refused, and a copied technique scored as its original is in the library itself.
#[test]
fn a_library_of_copies_is_checked_like_the_library() {
    let small = mr_testing::library();
    let mut lib = mr_testing::library();
    let judges = |c: &mr_core::Node| c.probes.is_some() || meta::meaning(&small, c) == Some(mr_core::Meaning::Reference);
    let copied: Vec<_> = small.nodes().iter().filter(|(_, make)| !judges(&make())).collect();
    for copy in 1..=2 {
        for (name, make) in &copied {
            let make = make.clone();
            let name: &'static str = format!("{name}_copy{copy}").leak();
            lib.nodes_mut().push((name, mr_core::node_maker(move || make())));
        }
    }
    let n = lib.nodes().len();
    assert!(copied.len() > 64 && n == small.nodes().len() + 2 * copied.len(), "{n} nodes, {} copied", copied.len());
    let before = lib.nodes_made();
    let made = lib.made();
    assert_eq!(lib.nodes_made() - before, n, "made once each");
    let original = |name: &str| name.split_once("_copy").map_or(name.to_string(), |(o, _)| o.to_string());
    for p in &made.parts {
        let o = made.parts.iter().find(|q| q.name == original(p.name)).unwrap();
        assert_eq!((made.type_name(p), p.meaning), (made.type_name(o), o.meaning), "{}", p.name);
    }
    assert_eq!(meta::refused(&lib), Vec::<String>::new());
    assert_eq!(meta::meanings(&lib).len(), n);
    let technique = small
        .nodes()
        .iter()
        .map(|(name, make)| (*name, make()))
        .find(|(_, c)| meta::meaning(&small, c) == Some(mr_core::Meaning::Compared) && scoring::has_reference(&small, c))
        .expect("a technique with a reference")
        .0;
    let sampling = scoring::Sampling { seeds: vec![1], runs: 2, ways: scoring::Sampling::WAYS };
    // Per placement the elements equal and their total, or why it was not scored.
    type Scored = Vec<(String, Result<(usize, usize), scoring::Unscored>)>;
    let scored = |lib: &Bench, name: &str| -> Scored {
        let scores = scoring::check(lib, name, &sampling);
        scores.into_iter().map(|s| (s.placement, s.outcome.map(|i| (i.equal, i.total)))).collect()
    };
    let own = scored(&small, technique);
    println!("{n} nodes; {technique}: {own:?}");
    assert!(own.iter().any(|(_, o)| o.is_ok()), "{technique} was scored nowhere");
    assert_eq!(scored(&lib, &format!("{technique}_copy2")), own);
}

/// Every node of the library is a value of its node type's enum, of the type its declaration
/// states; the value's text is its name, and resolves back to it. Text naming none is refused with
/// the nearest name there is.
#[test]
fn every_node_is_a_value_of_its_type_s_enum() {
    use mr_parts::parts::{NodeTypes, Nodes, Tone};
    let lib = mr_parts::library();
    let made = lib.made();
    for p in &made.parts {
        let value: Nodes = p.name.parse().unwrap();
        assert_eq!((value.name(), Some(value.of().name())), (p.name, made.type_name(p)));
        assert_eq!(Nodes::ALL.iter().filter(|n| **n == value).count(), 1, "{}", p.name);
    }
    let stems: std::collections::BTreeSet<_> = made.parts.iter().filter_map(|p| p.node.stem).collect();
    assert_eq!(Nodes::ALL.len(), made.parts.len() + stems.len());
    let types: Vec<&str> = NodeTypes::ALL.iter().map(|t| t.name()).collect();
    assert_eq!(types, lib.types().iter().map(|t| t.0).collect::<Vec<_>>());
    assert!(NodeTypes::ALL.iter().all(|t| t.name().parse() == Ok(*t)));
    assert_eq!("tone_curve".parse(), Ok(Nodes::Tone(Tone::ToneCurve)));
    assert_eq!(Nodes::Tone(Tone::ToneCurve).value(), "Tone::ToneCurve");
    assert_eq!("tone_curv".parse::<Nodes>(), Err("no node is named `tone_curv`; the nearest is `tone_curve`".into()));
    assert_eq!("tones".parse::<NodeTypes>(), Err("no node type is named `tones`; the nearest is `tone`".into()));
}
