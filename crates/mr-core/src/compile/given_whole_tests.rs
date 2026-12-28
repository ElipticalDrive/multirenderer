//! What a source gives whole, for readers begun over, beside what it gave before and a slower reader
//! of the same input has not taken yet: planted cells coming and going.
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

use super::*;
use crate::asking::{Answers, Request, Source};
use crate::{Node, Domain, DynInstance, FnDecl, Io, Out, Port, Read, Value, Write, model::Access, pipeline::Pipeline};

crate::parts! {
    Kind { Holds = "holds", Relays = "relays", Pairs = "pairs" }
}

/// Changes of cells: twice the cell's number, and one more where it is taken away.
struct Changes(Vec<u32>);
/// The cells held.
struct Cells(Vec<u32>);

/// Each cell's last change.
fn newest(values: &[&[u32]], into: &mut Vec<u32>) {
    let all: Vec<u32> = values.concat();
    let last = all.iter().enumerate().filter(|(k, c)| !all[k + 1..].iter().any(|l| l / 2 == **c / 2));
    into.extend(last.map(|(_, c)| *c));
}

fn changes(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Changes>().expect("changes").0.clone();
    Port::of::<Changes>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(Changes(w.to_vec())))).changes(newest)
}

fn cells(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Cells>().expect("cells").0.clone();
    Port::of::<Cells>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(Cells(w.to_vec()))))
}

fn changed(held: &mut BTreeSet<u32>, changes: &[u32]) {
    for c in changes {
        _ = if c % 2 == 0 { held.insert(c / 2) } else { held.remove(&(c / 2)) };
    }
}

/// Gives the cells its changes leave.
#[derive(Default)]
struct Holds(BTreeSet<u32>);

impl DynInstance for Holds {
    fn call(&mut self, _: usize, io: &mut Io) {
        changed(&mut self.0, &io.input::<Changes>(0).0);
        io.put(0, Cells(self.0.iter().copied().collect()));
    }
}

/// Hands its changes on.
struct Relays;

impl DynInstance for Relays {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = io.input::<Changes>(0).0.clone();
        io.put(0, Changes(all));
    }
}

/// Gives the cells of both.
struct Pairs;

impl DynInstance for Pairs {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = [0, 1].map(|i| io.input::<Cells>(i).0.clone()).concat();
        io.put(0, Cells(all));
    }
}

fn library() -> Library {
    let instance = |inputs: Vec<Port>, out: Port, state: bool, new| {
        let mut reads: Vec<Read> = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
        let mut writes = vec![Write::Output { port: 0, how: Out::One }];
        if state {
            reads.push(Read::State);
            writes.push(Write::State);
        }
        let functions = vec![FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new("f", Domain::Once) }];
        Node { inputs, outputs: vec![out], functions, doc: "", ..Node::new(new) }
    };
    let all = [
        ("holds", instance(vec![changes("in")], cells("out"), true, crate::instance_maker(|_| Box::new(Holds::default())))),
        ("relays", instance(vec![changes("in")], changes("out"), false, crate::instance_maker(|_| Box::new(Relays)))),
        ("pairs", instance(vec![cells("a"), cells("b")], cells("out"), false, crate::instance_maker(|_| Box::new(Pairs)))),
    ];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect(), vec![], apis)
}

/// Where what is given waits for the slower reader.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Waits {
    /// At the section of the reader, which holds the input node.
    AtItsSection,
    /// At a section handing on what the input node gives to both readers.
    AtARelay,
    /// On the asynchronous edge from the input node.
    OnItsEdge,
    /// In the pipeline, both readers in the caller's section.
    InThePipeline,
}

/// Gives, a value a tick, eight cells and from then on a new one, taking the oldest away: asked for
/// readers begun over, what holds and what went since it was last asked for the next values.
struct Thins {
    ticks: Arc<AtomicU32>,
    at: u32,
    gone: Vec<u32>,
}

impl Source for Thins {
    fn asked(&mut self, wanted: &Request, to: &mut Answers) {
        let ticks = self.ticks.load(SeqCst);
        if self.at != ticks && !wanted.anew {
            self.gone.clear();
        }
        let mut values = vec![];
        while self.at != ticks {
            self.at += 1;
            values.push(if self.at == 1 { (0..8).map(|c| 2 * c).collect() } else {
                self.gone.push(self.at - 2);
                vec![2 * (self.at + 6), 2 * (self.at - 2) + 1]
            });
        }
        if wanted.anew && self.at > 0 {
            values = vec![self.gone.iter().map(|c| 2 * c + 1).chain((self.at - 1..self.at + 7).map(|c| 2 * c)).collect()];
        }
        values.into_iter().for_each(|v| to.give(v, vec![]));
    }
}

/// The cells reader `one`, begun over, and reader `two`, which is not, hold at the end, one after
/// the other: `held`, the values of three ticks wait for the slower as the whole is given.
fn read(waits: Waits, held: bool) -> Vec<Vec<u32>> {
    let s = Pipeline::default();
    let input = s.input(&changes("").category_name()).named("given");
    let [one, two] = ["one", "two"].map(|name| s.add(Kind::Holds).named(name));
    match waits {
        Waits::AtItsSection | Waits::InThePipeline => [&one, &two].map(|r| _ = r.read("in", input)),
        Waits::OnItsEdge => [&one, &two].map(|r| _ = r.read("in", input).asynchronous()),
        Waits::AtARelay => {
            let relay = s.add(Kind::Relays).named("relay");
            relay.read("in", input);
            [&one, &two].map(|r| _ = r.read("in", relay.out("out")).asynchronous())
        }
    };
    if waits == Waits::InThePipeline {
        let pairs = s.add(Kind::Pairs).named("pairs");
        pairs.read("a", one.out("out"));
        pairs.read("b", two.out("out"));
        s.output(pairs.out("out")).named("out");
    } else {
        s.output(one.out("out")).named("one");
        s.output(two.out("out")).named("two");
    }
    let options = Options { deterministic: true, narrow_after: 0, merge: crate::Merge::Off, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&s.built().unwrap_or_else(|e| panic!("{e}")), &library(), options).unwrap_or_else(|e| panic!("{e:?}"));
    let ticks = Arc::new(AtomicU32::new(0));
    let source = p.source("given", Box::new(Thins { ticks: ticks.clone(), at: 0, gone: vec![] })).unwrap();
    let ask = |p: &mut CompiledPipeline| -> Vec<Vec<u32>> { p.next_values().unwrap_or_else(|f| panic!("{f}")).iter().map(|o| o.words.to_vec()).collect() };
    let tick = || {
        ticks.fetch_add(1, SeqCst);
        source.rouse();
    };
    for _ in 0..3 {
        tick();
        ask(&mut p);
    }
    let slower = match waits {
        Waits::AtARelay => "relay",
        _ => "two",
    };
    let paused = (held && waits != Waits::InThePipeline).then(|| {
        let at = p.producers.iter().position(|s| s.has(slower)).expect("a section of its own");
        crate::asynchronous::Paused::new(&p.producers[at..=at])
    });
    for _ in 0..3 {
        tick();
        if held && waits == Waits::InThePipeline {
            p.take_answers();
        } else {
            ask(&mut p);
        }
    }
    p.start_over("one").unwrap();
    tick();
    if waits != Waits::InThePipeline {
        ask(&mut p);
    }
    drop(paused);
    (0..6).map(|_| ask(&mut p)).last().unwrap()
}

/// Changes a source gave wait for a slower reader as another begins over and the source gives the
/// whole: the slower one, which did not begin over, takes them and then the whole, wherever they
/// wait, so it ends with what it holds where nothing waits. The source counts them as heard, so a
/// cell they took away is not named in the whole.
#[test]
fn what_waits_for_a_slower_reader_is_taken_before_what_a_source_gives_whole() {
    let mut wrong = vec![];
    for waits in [Waits::AtItsSection, Waits::AtARelay, Waits::OnItsEdge, Waits::InThePipeline] {
        let (at_once, held) = (read(waits, false), read(waits, true));
        assert_eq!(at_once.concat(), [(6..14).collect::<Vec<u32>>(), (6..14).collect()].concat(), "{waits:?}, nothing held");
        if held != at_once {
            wrong.push(format!("{waits:?}: {held:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
