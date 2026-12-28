//! A type's ways into a raw stream and back (`mr_core::Way`), and the generic node instances
//! `write` and
//! `read` calling them; and a way a pipeline gives one of them (`mr_core::choice`): picked by a
//! named setting as a stated one is, no other node nor the library changed by it.
use mr_core::scoring::Bench;
use std::ops::Range;
use std::sync::Arc;

use mr_core::pipeline::{AppliesTo as _, BuildsIn as _, Part as _, Settings};
use mr_core::{
    BuiltPipeline, Category, Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Knobs, Library,
    Mode, Options, OutputRole, Port, CompiledPipeline, Stored, Pipeline, Way, Why,
};
use mr_core::pipeline::generic::{Read, Write};
use mr_parts::parts::ChangesVolume;

mr_core::roles! { out { numbers } }

mr_core::parts! { Planted { PlantedNumbers = "planted_numbers" } }

/// Numbers, a type of this test's own: whole ones, its elements.
type Numbers = Arc<Vec<u32>>;

/// Numbers as bytes, each added `more` modulo 2^32 and that taken off again; those missing are 7.
struct Shifted;

impl Way for Shifted {
    const NAME: &'static str = "shifted";
    const KNOBS: &'static [KnobDecl] =
        &[KnobDecl { name: "more", default: Some(1.0), doc: "what is added to each number", range: Some((0.0, 9.0)), step: 1.0, ..KnobDecl::NONE }];
    type Value = Numbers;
    fn write(v: &Numbers, k: &Knobs) -> Vec<u8> {
        v.iter().flat_map(|n| n.wrapping_add(k.get("more") as u32).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], k: &Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b).wrapping_sub(k.get("more") as u32)).collect()))
    }
    fn read_lacking(bytes: &[u8], missing: &[Range<usize>], k: &Knobs) -> Result<Numbers, String> {
        let end = missing.last().map_or(0, |m| m.end).max(bytes.len());
        let there = |at: usize| at < bytes.len() && !missing.iter().any(|m| m.contains(&at));
        let number = |at: usize| (at..at + 4).all(there).then(|| Shifted::read(&bytes[at..at + 4], k).map(|v| v[0]));
        (0..end).step_by(4).map(|at| number(at).unwrap_or(Ok(7))).collect::<Result<Vec<_>, _>>().map(Arc::new)
    }
}

/// Numbers as their low bytes: breaks every one from 256, and says it loses nothing.
struct Broken;

impl Way for Broken {
    const NAME: &'static str = "broken";
    const KNOBS: &'static [KnobDecl] = &[KnobDecl {
        name: "low",
        default: Some(0.0),
        doc: "whether the low bytes alone are written",
        modes: &[Mode { value: 0.0, name: "all" }, Mode { value: 1.0, name: "low" }],
        ..KnobDecl::NONE
    }];
    type Value = Numbers;
    fn write(v: &Numbers, k: &Knobs) -> Vec<u8> {
        let kept = if k.get("low") == 1.0 { 0xff } else { u32::MAX };
        v.iter().flat_map(|n| (n & kept).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], _: &Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect()))
    }
}

fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Numbers>().expect("numbers").to_vec();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Numbers) as mr_core::Value;
    Port::of::<Numbers>(name).category(Category::new("planted numbers", "Whole numbers.")).stored(Stored::new(1, up, down))
}

struct Gives(Vec<u32>);

impl DynInstance for Gives {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::numbers, Arc::new(self.0.clone()) as Numbers);
    }
}

/// What the planted source gives.
const GIVEN: [u32; 4] = [3, 1, 4_000_000_000, 5];

/// The library with a source of numbers whose type states the ways `port` does.
fn library(port: fn(&'static str) -> Port) -> Bench {
    let mut lib = mr_testing::library();
    lib.nodes_mut().push((Planted::PlantedNumbers.name(), mr_core::node_maker(move || source(port))));
    lib
}

/// A source of numbers whose type states the ways `port` does.
fn source(port: fn(&'static str) -> Port) -> Node {
    Node {
        outputs: vec![port("numbers")],
        functions: vec![FnDecl { writes: vec![Out::numbers.write(mr_core::Out::One)], apis: vec!["scalar"], ..FnDecl::new("give", Domain::Once) }],
        doc: "Gives numbers.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Gives(GIVEN.to_vec()))))
    }
}

fn both(name: &'static str) -> Port {
    numbers(name).streams::<Shifted>().streams::<Broken>()
}

#[test]
fn every_way_of_every_type_gives_its_values_back() {
    let all = mr_core::scoring::way_round_trips(&mr_testing::library());
    let failed: Vec<_> = all.iter().filter(|(_, _, r)| !matches!(r, Ok(n) if *n > 0)).collect();
    assert!(all.len() > 1 && failed.is_empty(), "{} ways; failed: {failed:#?}", all.len());
    // A way a type states of its own is among them, beside the one its stored form gives.
    assert!(all.iter().any(|(ty, way, _)| *way != mr_core::stream::STORED && all.iter().any(|(t, w, _)| t == ty && w != way)), "{all:?}");
}

#[test]
fn a_way_breaking_a_value_is_caught_by_its_name() {
    let tried = mr_core::scoring::way_round_trips(&library(both));
    let planted: Vec<_> = tried.iter().filter(|(ty, _, _)| ty == "planted numbers").collect();
    assert_eq!(planted.iter().map(|p| p.1).collect::<Vec<_>>(), ["stored", "shifted", "broken"]);
    let wrong: Vec<_> = tried.iter().filter(|(_, _, r)| r.is_err()).map(|(ty, way, r)| (ty.as_str(), *way, r.as_ref().unwrap_err())).collect();
    assert!(wrong.len() == 1 && (wrong[0].0, wrong[0].1) == ("planted numbers", "broken"), "{wrong:?}");
    // At the value of the way's knob that breaks it, not at its default.
    assert!(wrong[0].2.contains("low 1") && wrong[0].2.contains("loses nothing"), "{wrong:?}");
}

fn knobs(values: &[(&'static str, f64)]) -> Knobs {
    Knobs { values: values.to_vec(), ..Knobs::default() }
}

#[test]
fn a_stream_of_another_header_or_cut_short_is_refused_saying_which() {
    let port = both("value");
    let ways = port.ways();
    let [stored, shifted, broken] = &ways[..] else { panic!("{ways:?}") };
    let (one, all) = (knobs(&[("more", 1.0)]), knobs(&[("low", 0.0)]));
    let value: mr_core::Value = Box::new(Arc::new(GIVEN.to_vec()) as Numbers);
    let stream = shifted.write(&port, &value, &one);
    let read = |v: Result<mr_core::Value, String>| v.map(|v| v.downcast_ref::<Numbers>().unwrap().to_vec());
    assert_eq!(read(shifted.read(&port, stream.bytes(), &[], &one)).unwrap(), GIVEN);
    let refused = |r: Result<mr_core::Value, String>, says: &str| {
        let why = read(r).expect_err(says);
        assert!(why.contains(says), "{why}");
    };
    let other = mr_core::stream::port("value");
    refused(other.ways()[0].read(&other, stream.bytes(), &[], &one), "is of `planted numbers`, and `raw stream` is to be read");
    refused(broken.read(&port, stream.bytes(), &[], &all), "by the way `shifted`, and is to be read by `broken`");
    refused(shifted.read(&port, stream.bytes(), &[], &knobs(&[("more", 2.0)])), "at `more` 1, and is to be read at `more` 2");
    refused(shifted.read(&port, &[9; 40], &[], &one), "begins with no header");
    // Cut anywhere: in its header, and after it where the way takes no missing pieces.
    let kept = stored.write(&port, &value, &one);
    for len in 0..kept.bytes().len() {
        refused(stored.read(&port, &kept.bytes()[..len], &[], &one), "cut short");
    }
    let longer = [kept.bytes(), &[0; 4]].concat();
    refused(stored.read(&port, &longer, &[], &one), "goes on");
    // One stating what it makes of missing pieces makes it, of those within and of the end.
    let len = stream.bytes().len();
    assert_eq!(read(shifted.read(&port, &stream.bytes()[..len - 2], &[], &one)).unwrap(), [3, 1, 4_000_000_000, 7]);
    let gap = len - 12..len - 11;
    assert_eq!(read(shifted.read(&port, stream.bytes(), std::slice::from_ref(&gap), &one)).unwrap(), [3, 7, 4_000_000_000, 5]);
}

/// Numbers written by `way` and read back by `back`, each a mode of the knob or its number.
fn through(way: &str, back: &str) -> Pipeline {
    let s = Pipeline::default();
    let source = s.add(Planted::PlantedNumbers).named("source");
    let written = s.add(Write).named("written").knob("way", way);
    written.value(source.out(Out::numbers));
    let read = s.add(Read).named("read").of("planted numbers").knob("way", back);
    read.stream(written.stream);
    s.output(read.value).named("o");
    s
}

fn compiled(g: &BuiltPipeline, lib: &Library) -> CompiledPipeline {
    CompiledPipeline::compile_with(g, lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}\n{g}"))
}

fn run(p: &mut CompiledPipeline) -> Result<Vec<u32>, String> {
    p.next_stored().map(|mut o| o.remove(0).1.to_vec()).map_err(|f| f.to_string())
}

#[test]
fn a_generic_node_writes_and_reads_any_type_by_the_way_its_knob_names() {
    // The library as it stands: the numbers have the one way of their stored form alone.
    let plain = library(numbers);
    assert_eq!(run(&mut compiled(&through("stored", "stored").built_in(&plain).unwrap(), &plain)).unwrap(), GIVEN);
    assert!(through("shifted", "stored").built_in(&plain).unwrap_err().contains("(stored = 0)"));

    // A type stating more: they are modes of the knob, and their knobs the node's own.
    let lib = library(both);
    let g = through("shifted", "shifted").built_in(&lib).unwrap();
    let instance = |id: &str| mr_core::split::node_of(&g, &lib, id).unwrap();
    for id in ["written", "read"] {
        let c = instance(id);
        assert_eq!(c.knobs.iter().map(|k| k.name).collect::<Vec<_>>(), ["way", "more", "low"]);
        assert_eq!(c.knobs[0].modes.iter().map(|m| m.name).collect::<Vec<_>>(), ["stored", "shifted", "broken"]);
    }
    let mut p = compiled(&g, &lib);
    assert_eq!(run(&mut p).unwrap(), GIVEN);
    // Set as any node's: before it is compiled by a setting's words, and live, on both.
    let mut set = g.clone();
    Settings::parse(["written.more=4", "read.more=4", "read.way=broken"]).unwrap().apply(&mut set, &lib, &[]).unwrap();
    assert_eq!(set.instances[2].knobs.iter().find(|k| k.0 == "way").unwrap().1, 2.0);
    let unknown = Settings::parse(["read.axis=1"]).unwrap().apply(&mut set, &lib, &[]).unwrap_err();
    assert!(unknown.contains("has no knob `axis`"), "{unknown}");
    for instance in ["written", "read"] {
        let way = p.knob_value(instance, "way", "stored").unwrap();
        p.set_knob(instance, "way", way).unwrap();
    }
    assert_eq!(run(&mut p).unwrap(), GIVEN);
    // Read by another way than it was written by: the run fails, saying which.
    p.set_knob("read", "way", 1.0).unwrap();
    let why = run(&mut p).unwrap_err();
    assert!(why.contains("by the way `stored`, and is to be read by `shifted`"), "{why}");
}

#[test]
fn a_generic_node_with_no_type_or_way_is_refused_by_name() {
    let lib = library(both);
    let refused = |s: &Pipeline, why: Why, at: &str, named: &str| {
        let all = CompiledPipeline::refused(&s.built().unwrap(), &lib, Options::default());
        assert!(all.iter().any(|e| *e == (why, at) && e.reason.contains(named)), "{why:?} at {at}: {all:?}");
    };
    let s = Pipeline::default();
    let source = s.add(Planted::PlantedNumbers).named("source");
    s.add(Write).named("unbound");
    let written = s.add(Write).named("written").of("planted numbers");
    written.value(source.out(Out::numbers));
    let read = s.add(Read).named("untold");
    read.stream(written.stream);
    let other = s.add(Read).named("unknown").of("no such type");
    other.stream(written.stream);
    let world = s.add(Write).named("world_written");
    world.value(s.input("world"));
    let given = s.add(Write).named("volume_written");
    given.value(s.add(ChangesVolume::DenseGrid).named("grid").volume);
    s.output(written.stream);
    refused(&s, Why::MissingInput, "unbound", "`value`");
    refused(&s, Why::Unknown, "untold", "`of`");
    refused(&s, Why::Unknown, "unknown", "`no such type`");
    refused(&s, Why::Conflict, "written", "`planted numbers`");
    refused(&s, Why::Part, "world_written", "`world`");
    refused(&s, Why::Part, "volume_written", "");
}

/// Numbers, the bits of each turned by `by`: a way of a pipeline's own.
struct Turned;

impl Way for Turned {
    const NAME: &'static str = "turned";
    const KNOBS: &'static [KnobDecl] =
        &[KnobDecl { name: "by", default: Some(1.0), doc: "how many bits each number is turned", range: Some((0.0, 31.0)), step: 1.0, ..KnobDecl::NONE }];
    type Value = Numbers;
    fn write(v: &Numbers, k: &Knobs) -> Vec<u8> {
        v.iter().flat_map(|n| n.rotate_left(k.get("by") as u32).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], k: &Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b).rotate_right(k.get("by") as u32)).collect()))
    }
}

/// The source's numbers written and read back by nodes given the way [`Turned`], and what is read
/// written once more by a node given none.
fn turned() -> Pipeline {
    let s = Pipeline::default();
    let source = s.add(Planted::PlantedNumbers).named("source");
    let written = s.add(Write).named("written").choice(mr_core::way::<Turned>());
    written.value(source.out(Out::numbers));
    let read = s.add(Read).named("read").of("planted numbers").choice(mr_core::way::<Turned>());
    read.stream(written.stream);
    let again = s.add(Write).named("again");
    again.value(read.value);
    s.output(read.value).named("o");
    s.output(written.stream).named("bytes");
    s.output(again.stream).named("more");
    s
}

#[test]
fn a_pipelines_own_way_is_chosen_by_a_named_setting_and_read_back() {
    let plain = library(both);
    let mut a = turned().assembled(plain.clone().into_library()).unwrap();
    let outputs = |p: &mut CompiledPipeline| -> Vec<Vec<u32>> { p.next_stored().unwrap().into_iter().map(|o| o.1.to_vec()).collect() };
    // Given and not chosen: every value is what it is with the stated ways alone.
    let stated = outputs(&mut compiled(&a.pipeline, &a.library));
    assert_eq!(stated[0], GIVEN);
    assert_eq!(stated[1], stated[2]);

    let set = |a: &mut mr_core::pipeline::Assembled, words: &[&str]| Settings::parse(words.iter().copied()).unwrap().apply(&mut a.pipeline, &a.library, &[]);
    set(&mut a, &["written.way=turned", "read.way=turned", "written.by=5", "read.by=5"]).unwrap();
    let mut p = compiled(&a.pipeline, &a.library);
    let own = outputs(&mut p);
    assert_eq!(own[0], GIVEN);
    assert!(own[1] != stated[1] && own[1].ends_with(&GIVEN.map(|n| n.rotate_left(5))), "{own:?}");
    // Live too, and read by another setting than it was written by it fails as a stated one does.
    p.set_knob("read", "by", 6.0).unwrap();
    let why = run(&mut p).unwrap_err();
    assert!(why.contains("at `by` 5, and is to be read at `by` 6"), "{why}");

    // It is a mode of the nodes it is given, its knobs theirs; the node reading what one gives has
    // the ways the type states, as every node of a pipeline giving none.
    let knobs = |g: &BuiltPipeline, lib: &Library, id: &str| mr_core::split::node_of(g, lib, id).unwrap().knobs;
    for id in ["written", "read"] {
        let k = knobs(&a.pipeline, &a.library, id);
        assert_eq!(k.iter().map(|k| k.name).collect::<Vec<_>>(), ["way", "more", "low", "by"]);
        assert_eq!(k[0].modes.iter().map(|m| m.name).collect::<Vec<_>>(), ["stored", "shifted", "broken", "turned"]);
    }
    let without = through("stored", "stored").built_in(&plain).unwrap();
    assert_eq!(knobs(&a.pipeline, &a.library, "again"), knobs(&without, &plain, "written"));
    let refused = set(&mut a, &["again.way=turned"]).unwrap_err();
    assert!(refused.contains("(stored = 0, shifted = 1, broken = 2)"), "{refused}");

    // The library's own parts and their code are what they were.
    let names = |lib: &Library| lib.nodes().iter().map(|c| c.0).collect::<Vec<_>>();
    assert_eq!(names(&a.library), names(&plain));
    assert!(a.library.nodes().iter().zip(plain.nodes()).all(|(a, b)| Arc::ptr_eq(&a.1, &b.1)));
    assert_eq!(a.library.code(), plain.code());
}

/// Another way of the name `turned`, one of a name a type states, one naming a knob another way
/// has, and one of values of another type.
macro_rules! ways {
    ($($is:ident $name:literal of $value:ty, $knob:literal;)*) => {$(
        struct $is;
        impl Way for $is {
            const NAME: &'static str = $name;
            const KNOBS: &'static [KnobDecl] = &[KnobDecl { name: $knob, default: Some(0.0), doc: "nothing", ..KnobDecl::NONE }];
            type Value = $value;
            fn write(_: &$value, _: &Knobs) -> Vec<u8> {
                vec![]
            }
            fn read(_: &[u8], _: &Knobs) -> Result<$value, String> {
                Ok(Default::default())
            }
        }
    )*};
}
ways! {
    TurnedAgain "turned" of Numbers, "other";
    ShiftedAgain "shifted" of Numbers, "other";
    SameKnob "same_knob" of Numbers, "more";
    OfText "of_text" of String, "other";
}

#[test]
fn a_choice_that_cannot_be_given_is_refused_by_name() {
    let lib = library(both);
    let given = |choices: Vec<mr_core::Choice>, numbers: bool| {
        let s = Pipeline::default();
        let source = s.add(Planted::PlantedNumbers).named("source");
        if numbers {
            let instance = s.add(Planted::PlantedNumbers).named("instance");
            choices.into_iter().for_each(|c| _ = instance.choice(c));
            s.output(instance.out(Out::numbers)).named("o");
        } else {
            let instance = s.add(Write).named("instance");
            choices.into_iter().for_each(|c| _ = instance.choice(c));
            instance.value(source.out(Out::numbers));
            s.output(instance.stream).named("o");
        }
        let a = s.assembled(lib.clone().into_library()).unwrap();
        CompiledPipeline::refused(&a.pipeline, &a.library, Options::default())
    };
    let way = mr_core::way::<Turned>;
    assert!(given(vec![way()], false).is_empty());
    let cases = [
        (vec![mr_core::way::<ShiftedAgain>()], false, Why::Twice, "the way `shifted`"),
        (vec![way(), mr_core::way::<TurnedAgain>()], false, Why::Twice, "the way `turned`"),
        (vec![mr_core::way::<SameKnob>()], false, Why::Twice, "`more`"),
        (vec![mr_core::way::<OfText>()], false, Why::TypeMismatch, "`planted numbers`"),
        (vec![way()], true, Why::Conflict, "the way `turned`"),
    ];
    for (choices, numbers, why, named) in cases {
        let all = given(choices, numbers);
        assert!(all.len() == 1 && all[0] == (why, "instance") && all[0].reason.contains(named), "{why:?}, {named}: {all:?}");
    }
    // Compiled with a library not holding it.
    let a = turned().assembled(lib.clone().into_library()).unwrap();
    let all = CompiledPipeline::refused(&a.pipeline, &lib, Options::default());
    assert!(all.iter().any(|e| *e == (Why::Unknown, "written") && e.reason.contains("`way turned`")), "{all:?}");
}

/// Numbers as their low bytes alone, saying it loses nothing: a pipeline's own way that breaks a
/// value.
struct Lossy;

impl Way for Lossy {
    const NAME: &'static str = "lossy";
    type Value = Numbers;
    fn write(v: &Numbers, _: &Knobs) -> Vec<u8> {
        v.iter().map(|n| *n as u8).collect()
    }
    fn read(bytes: &[u8], _: &Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.iter().map(|b| u32::from(*b)).collect()))
    }
}

/// The checks a pipeline's host makes of what it defines hold a way it gives a node to what the way
/// says of itself, picked by the node or not, and pass one that keeps it.
#[test]
fn a_pipelines_own_way_that_loses_what_it_says_it_keeps_is_caught_by_its_name() {
    let checked = |choice: mr_core::Choice| {
        let s = Pipeline::default();
        let source = s.add(Planted::PlantedNumbers).named("source");
        let instance = s.add(Write).named("instance").choice(choice);
        instance.value(source.out(Out::numbers));
        s.output(instance.stream).named("o");
        mr_testing::hosted::checks(&s.assembled(library(both).into_library()).unwrap(), &mr_core::scoring::Sampling::default())
    };
    let lossy = checked(mr_core::way::<Lossy>());
    assert!(lossy.failures.len() == 1 && ["`way lossy`", "`planted numbers`", "loses nothing"].iter().all(|w| lossy.failures[0].contains(w)), "{lossy:?}");
    let kept = checked(mr_core::way::<Turned>());
    assert!(kept.failures.is_empty() && kept.lines.len() == 1 && kept.lines[0].contains("`way turned`"), "{kept:?}");
    // One turning values of another type than its node's is held to nothing, and said.
    let other = checked(mr_core::way::<OfText>());
    assert!(other.failures.len() == 1 && other.failures[0].contains("`way of_text`"), "{other:?}");
}

/// The checks a pipeline's host makes of what it defines hold the ways of an edge type that only
/// its own node carries to what each says of itself, by their names, and pass those that keep it.
#[test]
fn the_ways_of_an_edge_type_a_pipelines_own_node_carries_are_held_to_what_they_say() {
    let checked = |port: fn(&'static str) -> Port| {
        let s = Pipeline::default();
        let own = s.own_instance("own_numbers", move || source(port)).named("source");
        s.output(own.out(Out::numbers)).named("o");
        let checked = mr_testing::hosted::checks(&s.assembled(mr_parts::library()).unwrap(), &mr_core::scoring::Sampling::default());
        let of_the_type = |all: &[String]| all.iter().filter(|l| l.starts_with("`planted numbers`")).cloned().collect::<Vec<_>>();
        (of_the_type(&checked.failures), of_the_type(&checked.lines))
    };
    let (failures, lines) = checked(both);
    assert!(failures.len() == 1 && ["`broken`", "loses nothing"].iter().all(|w| failures[0].contains(w)), "{failures:?}");
    assert!(lines.len() == 2 && lines[0].contains("`stored`") && lines[1].contains("`shifted`"), "{lines:?}");
    let (failures, lines) = checked(|name| numbers(name).streams::<Shifted>());
    assert!(failures.is_empty() && lines.len() == 2, "{failures:?} {lines:?}");
}

/// A mode's name set on a node instance whose node is not known, by the pipeline or by a named
/// setting: the node instance is refused for that alone, whatever its knob is set to.
#[test]
fn a_node_of_no_known_type_set_by_a_modes_name_is_refused_for_the_type_alone() {
    let lib = library(both);
    let refused = |settings: &[&str], in_pipeline: bool| {
        let s = Pipeline::default();
        let source = s.add(Planted::PlantedNumbers).named("source");
        let written = s.add(Write).named("written").knob("way", "shifted");
        written.value(source.out(Out::numbers));
        let read = s.add(Read).named("read").of("no such type");
        let read = if in_pipeline { read.knob("way", "shifted") } else { read };
        read.stream(written.stream);
        s.output(read.value).named("o");
        let mut a = s.assembled(lib.clone().into_library()).unwrap_or_else(|e| panic!("{e}"));
        Settings::parse(settings.iter().copied()).unwrap().apply(&mut a.pipeline, &a.library, &[]).unwrap_or_else(|e| panic!("{e}"));
        CompiledPipeline::refused(&a.pipeline, &a.library, Options::default())
    };
    assert_eq!(refused(&[], true), [(Why::Unknown, "read")]);
    assert_eq!(refused(&["read.way=shifted"], false), [(Why::Unknown, "read")]);
}

/// [`Turned`] in all it declares, turning the other way.
struct TurnedBack;

impl Way for TurnedBack {
    const NAME: &'static str = Turned::NAME;
    const KNOBS: &'static [KnobDecl] = Turned::KNOBS;
    type Value = Numbers;
    fn write(v: &Numbers, k: &Knobs) -> Vec<u8> {
        v.iter().flat_map(|n| n.rotate_right(k.get("by") as u32).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], k: &Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b).rotate_left(k.get("by") as u32)).collect()))
    }
}

/// A pipeline giving the way `turned` run again giving another declared alike: the node is another,
/// and what runs is the way given last.
#[test]
fn a_node_given_another_way_of_the_same_name_is_made_anew() {
    let made = |choice: mr_core::Choice| {
        let s = Pipeline::default();
        let source = s.add(Planted::PlantedNumbers).named("source");
        let instance = s.add(Write).named("instance").choice(choice).knob("way", "turned");
        instance.value(source.out(Out::numbers));
        s.output(instance.stream).named("o");
        s.assembled(library(both).into_library()).unwrap()
    };
    let (one, other) = (made(mr_core::way::<Turned>()), made(mr_core::way::<TurnedBack>()));
    let mut p = CompiledPipeline::compile_with(&one.pipeline, &one.library, Options::default()).unwrap();
    assert!(run(&mut p).unwrap().ends_with(&GIVEN.map(|n| n.rotate_left(1))));
    p.take_pipeline_in(&other.pipeline, &other.library);
    p.finish_builds();
    let taken = run(&mut p).unwrap();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert!(taken.ends_with(&GIVEN.map(|n| n.rotate_right(1))), "{taken:?}");
}
