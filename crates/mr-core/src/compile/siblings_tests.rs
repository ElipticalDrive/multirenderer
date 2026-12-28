//! What a pipeline naming a stem, or one of its siblings, is taken for or refused as, from
//! declarations alone: `word`, giving a word, has a sibling for each stand-in API ([`apis`]).
use super::{siblings::chosen, tests::{apis, num}, *};
use crate::{Access, Domain, FnDecl, Io, Library, Node, Out, Port, Read, Why, Write, pipeline::Pipeline};

crate::parts! {
    Planted { Word = "word", WordNative = "word_native", WordText = "word_text", Source = "source" }
}

struct Seven;
impl DynInstance for Seven {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put(0, 7u32);
    }
}

/// A node giving a word each of `inputs` may add to, with code for `api`.
fn word(api: &'static str, inputs: &[&'static str]) -> Node {
    Node {
        inputs: inputs.iter().map(|name| Port::of::<u32>(name).optional()).collect(),
        outputs: vec![num("out")],
        functions: vec![FnDecl {
            reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: vec![api],
            ..FnDecl::new("f", Domain::Once)
        }],
        code: if api == "text" { vec![("text", "")] } else { vec![] },
        ..Node::new(crate::instance_maker(|_| Box::new(Seven)))
    }
}

/// The library of `word`'s siblings, the one for `text` having the inputs `of_text`; and `source`.
fn library(of_text: &'static [&'static str]) -> Library {
    let sibling = |api, inputs| Node { api: Some(api), stem: Some("word"), ..word(api, inputs) };
    let nodes = vec![
        ("word_text", crate::node_maker(move || sibling("text", of_text))),
        ("word_native", crate::node_maker(move || sibling("native", &["bias"]))),
        ("source", crate::node_maker(|| word("native", &[]))),
    ];
    Library::new(nodes, vec![], apis())
}

/// `node` as `a` on the devices `on`, shown; its input `bias` read from a source where `biased`.
fn pipeline(node: Planted, on: &'static [&'static str], biased: bool) -> BuiltPipeline {
    let s = Pipeline::default();
    let a = s.add(node).named("a").within(s.unit(on).named("k")).on(if on.len() > 1 { on } else { &[] });
    if biased {
        a.read("bias", s.add(Planted::Source).named("x").out("out"));
    }
    s.output(a.out("out")).named("shown");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

fn refused(g: &BuiltPipeline, lib: &Library) -> Vec<Invalid> {
    CompiledPipeline::compile(g, lib).err().expect("refused")
}

/// The node `a` is taken for.
fn taken(g: &BuiltPipeline, lib: &Library) -> String {
    let (g, refused) = chosen(g, lib);
    assert!(refused.is_empty(), "{refused:?}");
    g.expect("a stem").instances.iter().find(|n| n.id == "a").expect("it").node.clone()
}

#[test]
fn a_stem_is_the_sibling_whose_api_its_place_reaches() {
    let lib = library(&["bias"]);
    assert_eq!(lib.siblings("word").iter().map(|c| c.api).collect::<Vec<_>>(), [Some("native"), Some("text")]);
    assert!(lib.siblings("word_text").is_empty() && lib.siblings("source").is_empty());
    assert_eq!(taken(&pipeline(Planted::Word, &["host"], true), &lib), "word_native");
    assert_eq!(taken(&pipeline(Planted::Word, &["dev"], true), &lib), "word_text");
    // Named itself a sibling is what it is, wherever it is put.
    assert!(chosen(&pipeline(Planted::WordText, &["host"], false), &lib).0.is_none());
    let mut p = CompiledPipeline::compile(&pipeline(Planted::Word, &["host"], false), &lib).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(p.next_values().expect("a run")[0].words[..], [7]);
}

#[test]
fn a_wired_port_the_sibling_run_lacks_is_refused_naming_both() {
    let lib = library(&[]);
    let e = refused(&pipeline(Planted::Word, &["dev"], true), &lib);
    let said = "`word` is run here by its sibling `word_text`, which has no input `bias`, as `word_native` has";
    assert!(e.iter().any(|e| *e == (Why::Unfit, "a.bias") && e.reason == said), "{e:?}");
    assert_eq!(e.iter().filter(|e| e.at == "a.bias").count(), 1, "said once: {e:?}");
    // Unwired it is nothing to the pipeline; and where the sibling run has it, it is read.
    assert_eq!(taken(&pipeline(Planted::Word, &["dev"], false), &lib), "word_text");
    assert_eq!(taken(&pipeline(Planted::Word, &["host"], true), &lib), "word_native");
}

#[test]
fn a_sibling_named_where_its_api_does_not_run_is_refused() {
    let lib = library(&["bias"]);
    for (node, on, api) in [(Planted::WordText, "host", "native"), (Planted::WordNative, "dev", "text")] {
        let e = refused(&pipeline(node, if on == "host" { &["host"] } else { &["dev"] }, false), &lib);
        assert!(e.iter().any(|e| e.why == Why::Unfit && e.reason.contains(on) && e.reason.contains(api)), "{e:?}");
    }
}

#[test]
fn siblings_that_differ_do_not_share_a_node_instance() {
    let e = refused(&pipeline(Planted::Word, &["host", "dev"], false), &library(&[]));
    let said = "is split over devices of several APIs, and its siblings cannot share it: `word_native` and `word_text` state other inputs, outputs or functions";
    assert!(e.iter().any(|e| *e == (Why::Unfit, "a") && e.reason == said), "{e:?}");
}

/// Counts its runs, its count its state's one word.
struct Counter(u32);
impl DynInstance for Counter {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.put(0, self.0);
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.0 = words[0][0];
    }
}

/// A running pipeline whose node instance goes over to another sibling: where both name one layout
/// of their state it goes on, else it begins.
#[test]
fn a_state_goes_on_in_the_sibling_naming_its_layout() {
    for layout in [Some("shared/count"), None] {
        let sibling = move |api: &'static str| {
            let mut c = Node { api: Some(api), stem: Some("word"), layout, ..word(api, &[]) };
            c.functions[0].reads.push(Read::State);
            c.functions[0].writes.push(Write::State);
            c.functions[0].pure = false;
            c.new = crate::instance_maker(|_| Box::new(Counter(0)));
            c
        };
        let mut both = apis();
        both.push(("also", apis().swap_remove(0).1));
        let nodes = vec![
            ("word_native", crate::node_maker(move || sibling("native"))),
            ("word_also", crate::node_maker(move || sibling("also"))),
        ];
        let lib = Library::new(nodes, vec![], both);
        let on = |api: &str| {
            let s = Pipeline::default();
            s.output(s.add(Planted::Word).named("a").api(api).out("out")).named("shown");
            s.built().unwrap_or_else(|e| panic!("{e}"))
        };
        let options = Options { deterministic: true, ..Options::default() };
        // The count may arrive a run after it was made: the empty value, 0, until then.
        let counts = |p: &mut CompiledPipeline| (0..4).map(|_| p.next_values().expect("a run")[0].words[0]).filter(|n| *n > 0).collect::<Vec<_>>();
        let mut p = CompiledPipeline::compile_with(&on("native"), &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
        let before = counts(&mut p);
        assert!(before.len() > 1 && before[0] == 1, "{before:?}");
        p.told_anew(&on("also"), vec![]).unwrap_or_else(|e| panic!("{e}"));
        let after = counts(&mut p);
        match layout {
            Some(_) => assert!(after[0] > before[before.len() - 1], "goes on: {before:?}, then {after:?}"),
            None => assert!(after.contains(&1), "begins: {before:?}, then {after:?}"),
        }
    }
}
