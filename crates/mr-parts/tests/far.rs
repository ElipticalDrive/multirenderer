//! A unit on a far machine: the same program's worker process serving it over loopback (this
//! test binary run again, its address taken by the system), the edge from its node instance to the
//! reader here a gate with a real far end, and one from a node instance here to a node instance
//! there. The values it gives are the one-machine pipeline's, exactly, whichever way they cross
//! (late, through a gate, from the pipeline's own input, from one far machine to another, shown by
//! an output, with parts, as members, as a group, a colour above full white); what would have the
//! far machine run twice in a run is refused, said so; a type with no stored form between machines
//! is refused before anything runs, naming the edge and both machines; a wrong key is refused; the
//! far process killed is reported, named. Started again, it is connected to anew by what is
//! compiled from then on, and no running pipeline goes on with it, its state gone. A machine that
//! never answers holds up what names it alone. A type with parts crosses holding what its readers
//! here read: the far side gives exactly that. A switch and an edit here leave the far side's node
//! instances running, their state kept, also where it joins sections with node instances there,
//! each holding other values not taken yet; an edit of what runs there is refused, naming the
//! machine and what differs, compiled anew or handed to the pipeline running, which runs on. A work
//! group whose units are on the far machine runs there, its split and join with it. A far side
//! whose nodes run other code (as a build of an older source would) is refused before the first
//! value, naming the part of code that differs; other code of a node it does not run refuses
//! nothing. An edge of a type of members leaving the far machine crosses member by member, each
//! named alike at both ends. A far side built from a renderer's source through its host states
//! what the nodes the source defines run as the build derived it, and the features its
//! library was built with: one built of a changed source is refused naming the source's part, a
//! caller whose library has other features is refused naming them. A node whose code is
//! not known (made in the process) is refused from standing there, here and there alike; a far
//! side given other settings (another node, a knob) is refused naming that node instance, both
//! values said. The planted nodes here have their code stated as a build would derive it
//! of this file. Open functions cross as the state they are made over, either way and between two
//! far machines, in a part read at its own pace too; over an edge with a mark they are refused.
//! Node instances there that only asynchronous edges join are sections, each run apart: a slow one
//! holds up no other, and an asynchronous edge between two of them hands over as here. A grid read
//! late that changed size since is emptied whichever of its ends is on a far machine; one fitted to
//! a size made there, its writer stating none, is refused. An edge between two node instances there
//! is observed as here, a node instance there starts over, and a knob set there outlives a switch.
//! (What an input node holds, as the editor asks it, is held beside a work group to what the
//! compiled pipeline holds.)
//! A machine naming a fallback here is run without where it does not answer, as the pipeline is
//! compiled (said nothing by, for as long as is set) or lost between two runs or in one, by what a
//! run needs or what is read at its own pace: its node instances start fresh here, everything else
//! goes on, the caller sees no failure, and the machine is tried again by a restart alone. A node
//! instance there with no code for the fallback is refused though the machine answers.
//! What the receivers of an edge say back to its source, and it forward, crosses as the edge's own
//! values do, either way and between two node instances there, and only where another than before;
//! a machine lost, one back again and a node instance there starting over leave nothing said before
//! in force. The meshes of a world held there by what a view here comes to are seen as if held here.
use std::{
    env,
    io::{BufRead, BufReader},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
};

use mr_core::pipeline::{BuildsIn as _, Part as _, Pipeline, generic};
use mr_core::{
    Category, Node, Domain, DynInstance, FnDecl, InputRole, Io, Isolated as _, Library, Options,
    OutputRole, Parts, Port, PortRole, CompiledPipeline, Read, Access, Stored, TypePart, Write, Why,
};
use mr_core::far::{self, Key};
use mr_testing::planted::bare;
use mr_testing::parts::{CameraSamples, ChangesVolume, ViewCamera};

mr_core::roles! {
    in {
        seen, pairs, glow, numbers, glints, lit, now, before, camera, steps, r#in, size, duo, rays,
        heard, told, colour, loose, view,
    }
    out {
        numbers, shown, pairs, more, lit, half, out, duo, rays, steps, passed, view, tells, wish,
        colour, loose, held,
    }
}

mr_core::parts! {
    Planted {
        FarView = "far_view", RaysKept = "rays_kept", Passing = "passing", Since = "since",
        Counter = "counter", Timely = "timely", Slow = "slow", Sums = "sums", Shining = "shining",
        Parting = "parting", Held = "held", PairedParting = "paired_parting", Summed = "summed",
        Ending = "ending", Opens = "opens", Asks = "asks", Piles = "piles", Stepper = "stepper", Telling = "telling",
        SummedEnding = "summed_ending", Seen = "seen", RaysEnding = "rays_ending",
        Going = "going", Piecewise = "piecewise", Plus = "plus", Wide = "wide", Paired = "paired", Duet = "duet",
        Dueted = "dueted", HalfA = "half_a", HalfB = "half_b", Tight = "tight", Loose = "loose",
        Unmade = "unmade", Dull = "dull", Glinting = "glinting", Bright = "bright", Half = "half",
        CounterShows = "counter_shows", Cells = "cells", Sevens = "sevens", Rowed = "rowed",
        Runs = "in_run", Passed = "passed", Glows = "glows", PlusEnding = "plus_ending",
        StillA = "still_a", StillB = "still_b", Spread = "spread", SpeaksKept = "speaks_kept",
        Speaks = "speaks", AnswersShone = "answers_shone", Answers = "answers",
        AsksBeside = "asks_beside", BothSteps = "both_steps", Halves = "halves",
        MixedSteps = "mixed_steps", PilesBeside = "piles_beside", SummedAll = "summed_all",
        Tells = "tells", OpensOver = "opens_over", AsksTwice = "asks_twice",
        OpensNumber = "opens_number", AsksShining = "asks_shining", LetsGo = "lets_go",
    }
}

#[path = "sources/far_own.rs"]
mod far_own;

/// What a far side started by this test serves: the machine its pipeline names.
const CHILD: &str = "MR_FAR_CHILD";
/// The environment variable holding the far side's key.
const KEY: &str = "MR_FAR_KEY";
/// The nodes the far side's pipeline is built of: its source and its reader.
const BUILT: &str = "MR_FAR_BUILT";
/// The part of code the far side's build is to differ in, as an older source's would.
const OLDER: &str = "MR_FAR_OLDER";

type Numbers = Arc<Vec<u32>>;

/// The check of [`numbers`]: none is a small one, 0 apart, with its highest bit changed.
const SMALL: mr_core::DataCheck = mr_core::DataCheck::of::<Numbers>("small", |_, words| {
    words.iter().position(|w| w >> 16 == 1 << 15 && w << 16 != 0).map(|at| format!("number {at} is {}", words[at]))
});

fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Numbers>().expect("numbers").to_vec();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Numbers) as mr_core::Value;
    static TYPES: std::sync::OnceLock<[mr_core::ApiType; 1]> = std::sync::OnceLock::new();
    let types = TYPES.get_or_init(|| [mr_core::ApiType { api: apis().1, name: "u32", decls: "" }]);
    // Split by their stored form where a work group runs over them.
    Port::of::<Numbers>(name).stored(Stored { types, checks: Some(&[SMALL]), ..Stored::new(1, up, down) }).splits_as_stored(mr_core::Across::Anywhere)
}

/// Gives other numbers each run: the run's number, twice it, seven.
#[derive(Default)]
struct Counter(u32);

impl DynInstance for Counter {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.write_value(Out::numbers, Box::new(Arc::new(vec![self.0, 2 * self.0, 7]) as Numbers));
    }
}

/// [`Counter`], which asks in its first call to be called again and again, so many milliseconds
/// between.
struct Timely(Counter, u64);

#[mr_macros::functions]
impl Timely {
    #[function(gives = Out::numbers)]
    pub fn count(&mut self, timer: &mr_core::Timer) -> Numbers {
        self.0.0 += 1;
        if self.0.0 == 1 {
            timer.every(self.1 as f64 / 1000.0);
        }
        Arc::new(vec![self.0.0])
    }
}

impl mr_core::GivesEdge<{ Out::steps as usize }> for Out {
    type Edge = Steps;
}

impl mr_core::GivesEdge<{ Out::numbers as usize }> for Out {
    type Edge = Numbers;
}

/// [`Counter`] with a function `show` giving as `shown` the numbers it reads as `seen`, the node's
/// own: it touches no state, and runs apart from the one counting.
#[derive(Default)]
struct CounterShows(Counter);

impl DynInstance for CounterShows {
    fn call(&mut self, f: usize, io: &mut Io) {
        match f {
            0 => self.0.call(f, io),
            _ => {
                let seen = io.read::<Numbers>(In::seen).clone();
                io.write_value(Out::shown, Box::new(seen));
            }
        }
    }
}

/// [`Counter`], the far side it runs on ended as it is to give its third number.
struct Ending(Counter);

impl DynInstance for Ending {
    fn call(&mut self, f: usize, io: &mut Io) {
        ends_at(self.0.0 + 1);
        self.0.call(f, io);
    }
}

/// [`Counter`], which panics on a far side as it is to give its third number.
struct Failing(Counter);

impl DynInstance for Failing {
    fn call(&mut self, f: usize, io: &mut Io) {
        assert!(self.0.0 < 2 || env::var(CHILD).is_err(), "planted: no third number");
        self.0.call(f, io);
    }
}

/// [`Counter`], which cannot be made but by a far side: what no compile judges before.
fn elsewhere() -> Counter {
    assert!(env::var(CHILD).is_ok(), "made only on a far machine");
    Counter::default()
}

/// Ends the process where it serves as a far machine and `run` is the third.
fn ends_at(run: u32) {
    if run == 3 && env::var(CHILD).is_ok() {
        std::process::exit(1);
    }
}

/// Pairs: numbers, and on demand the part `twice` (each number doubled, beside it).
struct Narrow(Vec<u32>);
struct Wide(Vec<u32>);

const PAIR_PARTS: &[TypePart] = &[TypePart { name: "twice", doc: "each number doubled", needs: &[] }];

fn pair_variant(held: mr_core::PartBits) -> Port {
    let port = match held {
        0 => {
            let up = |v: &mr_core::Value| v.downcast_ref::<Arc<Narrow>>().expect("narrow").0.clone();
            let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(Narrow(w.to_vec()))) as mr_core::Value;
            Port::of::<Arc<Narrow>>("").stored(Stored::new(1, up, down))
        }
        _ => {
            let up = |v: &mr_core::Value| v.downcast_ref::<Arc<Wide>>().expect("wide").0.clone();
            let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(Wide(w.to_vec()))) as mr_core::Value;
            Port::of::<Arc<Wide>>("").stored(Stored::new(2, up, down))
        }
    };
    port.parts(Parts { parts: PAIR_PARTS, variant: mr_core::variant(pair_variant), stated: &[], members: false, input_knobs: &[] })
}

fn pairs(name: &'static str) -> Port {
    Port { name, ..pair_variant(0) }
}

/// Gives the counter's numbers as pairs, each doubled beside it where `twice` is held.
struct Pairs(u32, bool);

impl DynInstance for Pairs {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        let n = vec![self.0, 2 * self.0, 7];
        if self.1 {
            io.write_value(Out::pairs, Box::new(Arc::new(Wide(n.iter().flat_map(|&v| [v, 2 * v]).collect()))));
        } else {
            io.write_value(Out::pairs, Box::new(Arc::new(Narrow(n))));
        }
    }
}

/// The pairs' numbers plus 1000, and where it reads `twice`, the doubled ones after them.
struct PlusPairs(bool);

impl DynInstance for PlusPairs {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read_value(In::pairs).expect("connected");
        let more: Vec<u32> = if self.0 {
            let w = &given.downcast_ref::<Arc<Wide>>().expect("held as read: wide").0;
            w.iter().step_by(2).map(|n| n + 1000).chain(w.iter().skip(1).step_by(2).copied()).collect()
        } else {
            given.downcast_ref::<Arc<Narrow>>().expect("held as read: narrow").0.iter().map(|n| n + 1000).collect()
        };
        io.write_value(Out::more, Box::new(Arc::new(more) as Numbers));
    }
}

const SHINE: mr_core::Feature = mr_core::Feature { name: "shine", doc: "planted", concerns: &[] };

/// Each number plus 1000, and the first of `glow` where made with `shine`.
struct Shining(bool);

impl DynInstance for Shining {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = if self.0 { io.read_value(In::glow).expect("connected").downcast_ref::<Numbers>().expect("numbers")[0] } else { 0 };
        let given = io.read_value(In::numbers).expect("connected").downcast_ref::<Numbers>().expect("numbers");
        io.write_value(Out::more, Box::new(Arc::new(given.iter().map(|n| n + 1000 + glow).collect::<Vec<u32>>()) as Numbers));
    }
}

/// A kind of information, and a feature concerning it: asked of what is of a type carrying it.
const LIGHT: mr_core::InformationKind = mr_core::InformationKind { name: "light", doc: "planted" };
const GLINT: mr_core::Feature = mr_core::Feature { name: "glint", doc: "planted", concerns: &[LIGHT] };

/// Numbers of a type carrying [`LIGHT`].
struct Lit(Vec<u32>);

fn lit(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Lit>().expect("lit").0.clone();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Lit(w.to_vec())) as mr_core::Value;
    Port::of::<Lit>(name).stored(Stored::new(1, up, down)).category(Category::new("lit numbers", "numbers of light").carrying(&[LIGHT]))
}

/// Each number and the `precision` its view brings, as lit numbers.
struct Dull(u32);

impl DynInstance for Dull {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read_value(In::numbers).expect("connected").downcast_ref::<Numbers>().expect("numbers");
        io.write_value(Out::lit, Box::new(Lit(given.iter().map(|n| n + self.0).collect())));
    }
}

/// Each lit number plus 1000, and the first of `glints` where made with `glint`.
struct Glinting(bool);

impl DynInstance for Glinting {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glint = if self.0 { io.read_value(In::glints).expect("connected").downcast_ref::<Numbers>().expect("numbers")[0] } else { 0 };
        let given = &io.read_value(In::lit).expect("connected").downcast_ref::<Lit>().expect("lit").0;
        io.write_value(Out::more, Box::new(Lit(given.iter().map(|n| n + 1000 + glint).collect())));
    }
}

/// The native API and one holding words, of the library.
fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

/// Two members: `a` numbers, `b` those numbers doubled.
struct Duo;

/// The value of a duo's member `K`.
struct Member<const K: usize>(Vec<u32>);

fn member<const K: usize>(category: Category) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Member<K>>().expect("a member").0.clone();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Member::<K>(w.to_vec())) as mr_core::Value;
    Port::of::<Member<K>>("").stored(Stored::new(1, up, down)).category(category)
}

const DUO: &[TypePart] = &[
    TypePart { name: "a", doc: "numbers", needs: &[] },
    TypePart { name: "b", doc: "the numbers doubled", needs: &[] },
];

fn duo_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => member::<0>(Category::new("duo a", "numbers")),
        2 => member::<1>(Category::new("duo b", "the numbers doubled")),
        _ => Port::of::<Duo>("").category(Category::new("duo", "two members")),
    }
}

fn duo(name: &'static str) -> Port {
    Port { name, ..duo_variant(0) }.parts(Parts { parts: DUO, variant: mr_core::variant(duo_variant), stated: &[], members: true, input_knobs: &[] })
}

/// Gives a duo each run, each member where it is held: the counter's numbers, and doubled.
#[derive(Default)]
struct Dueted(u32, Option<PortRole>, Option<PortRole>);

impl DynInstance for Dueted {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        let a = vec![self.0, 2 * self.0, 7];
        if let Some(b) = self.2 {
            io.write_value(b, Box::new(Member::<1>(a.iter().map(|n| 2 * n).collect())));
        }
        if let Some(at) = self.1 {
            io.write_value(at, Box::new(Member::<0>(a)));
        }
    }
}

/// Per number of its duo's `a`, it plus its `b` plus 1000.
struct Duet(Option<PortRole>, Option<PortRole>);

impl DynInstance for Duet {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = |at: Option<PortRole>| io.read_value(at.expect("held")).expect("given");
        let a = given(self.0).downcast_ref::<Member<0>>().expect("its a").0.clone();
        let b = given(self.1).downcast_ref::<Member<1>>().expect("its b").0.clone();
        io.write_value(Out::more, Box::new(Arc::new(a.iter().zip(b.iter()).map(|(a, b)| a + b + 1000).collect::<Vec<u32>>()) as Numbers));
    }
}

/// Gives member `K` of a duo: the run's number, twice it, seven, each times `K + 1`.
struct Half<const K: usize>(u32);

impl<const K: usize> DynInstance for Half<K> {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        let times = K as u32 + 1;
        io.write_value(Out::half, Box::new(Member::<K>(vec![times * self.0, times * 2 * self.0, times * 7])));
    }
}

/// The numbers `now`, then those before, which start as them.
struct Since;

impl DynInstance for Since {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = |input| io.read_value(input).expect("connected").downcast_ref::<Numbers>().expect("numbers").to_vec();
        io.write_value(Out::more, Box::new(Arc::new([given(In::now), given(In::before)].concat()) as Numbers));
    }
}

/// The words of what it reads.
struct Seen(Stored);

impl DynInstance for Seen {
    fn call(&mut self, _: usize, io: &mut Io) {
        let words = (self.0.upload)(io.read_value(In::camera).expect("connected"));
        io.write_value(Out::more, Box::new(Arc::new(words) as Numbers));
    }
}

/// The sum of the numbers it reads.
struct SummedAll;

impl DynInstance for SummedAll {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = io.read::<Numbers>(In::numbers).iter().sum();
        io.write_value(Out::more, Box::new(Arc::new(vec![all]) as Numbers));
    }
}

/// Per number, the sum of those it read since it started, each times its knob `scale`.
struct Summed(u32, Vec<u32>);

impl DynInstance for Summed {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read_value(In::numbers).expect("connected").downcast_ref::<Numbers>().expect("numbers");
        self.1.resize(given.len(), 0);
        self.1.iter_mut().zip(given.iter()).for_each(|(s, n)| *s = s.wrapping_add(n.wrapping_mul(self.0)));
        io.write_value(Out::more, Box::new(Arc::new(self.1.clone()) as Numbers));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.1.clone()]
    }
}

/// Gives `[n]` in its nth call, and all of them again to who begins over.
#[derive(Default)]
struct Telling(Vec<u32>);

#[mr_macros::functions]
impl Telling {
    #[function(gives = Out::steps)]
    fn tell(&mut self, anew: &mr_core::Anew) -> Steps {
        if anew.is() {
            return Steps(self.0.clone());
        }
        let next = self.0.len() as u32 + 1;
        self.0.push(next);
        Steps(vec![next])
    }
}

/// How many steps it took since it started.
struct Piles(u32);

impl DynInstance for Piles {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += io.read::<Steps>(In::steps).0.len() as u32;
        io.write_value(Out::more, Box::new(Arc::new(vec![self.0]) as Numbers));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// How many steps it took and was told so far; and, by a function that runs apart from that, the
/// count of its own it reads.
struct Tells(u32);

impl DynInstance for Tells {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 1 {
            let seen = io.read::<Numbers>(In::seen).clone();
            return io.write_value(Out::shown, Box::new(seen));
        }
        self.0 += (io.read::<Steps>(In::steps).0.len() + io.read::<Steps>(In::told).0.len()) as u32;
        io.write_value(Out::numbers, Box::new(Arc::new(vec![self.0]) as Numbers));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// The steps it takes, those of its late input first; and the same as `passed` by a function that
/// waits for numbers.
struct BothSteps;

impl DynInstance for BothSteps {
    fn call(&mut self, f: usize, io: &mut Io) {
        let all = [&io.read::<Steps>(In::before).0[..], &io.read::<Steps>(In::steps).0].concat();
        if f == 0 { io.write(Out::steps, Steps(all)) } else { io.write(Out::passed, Steps(all)) }
    }
}

/// Gives half of each number it takes, but of the last ones none, and how many it took so far.
struct Halves(u32);

impl DynInstance for Halves {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 1 {
            return io.write_value(Out::more, Box::new(Arc::new(vec![self.0]) as Numbers));
        }
        let given = io.read::<Numbers>(In::before).clone();
        self.0 += given.len() as u32;
        let halved = given.iter().map(|n| n / 2).filter(|n| *n > 0).collect::<Vec<_>>();
        io.write_value(Out::numbers, Box::new(Arc::new(halved) as Numbers));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// [`Summed`], the far side it runs on ended as it is to give its third sums, or as many before
/// them as its knob `past` says.
struct SummedEnding(Summed, u32);

impl DynInstance for SummedEnding {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.1 += 1;
        ends_at(self.1);
        self.0.call(f, io);
    }

    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
}

/// [`Summed`], the far side it ran on ended as it is to be made again: asked for a knob, or to
/// start over.
struct Parting(Summed);

/// Whether a [`Parting`] ran in this process.
static RAN: AtomicBool = AtomicBool::new(false);

impl Parting {
    fn new(scale: u32) -> Parting {
        if RAN.load(Ordering::Relaxed) && env::var(CHILD).is_ok() {
            std::process::exit(1);
        }
        Parting(Summed(scale, vec![]))
    }
}

impl DynInstance for Parting {
    fn call(&mut self, f: usize, io: &mut Io) {
        RAN.store(true, Ordering::Relaxed);
        self.0.call(f, io);
    }

    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
}

/// [`Pairs`], the far side it ran on ended as it is to be made again: asked for other parts.
struct PairsParting(Pairs);

impl PairsParting {
    fn new(twice: bool) -> PairsParting {
        // Ends the far side where a node of this kind ran.
        drop(Parting::new(1));
        PairsParting(Pairs(0, twice))
    }
}

impl DynInstance for PairsParting {
    fn call(&mut self, f: usize, io: &mut Io) {
        RAN.store(true, Ordering::Relaxed);
        self.0.call(f, io);
    }
}

/// Each number plus 1000.
struct Plus;

/// Seven, the far side it runs on ended as it is to give it.
struct SevenEnding;

impl DynInstance for SevenEnding {
    fn call(&mut self, _: usize, io: &mut Io) {
        ends_at(3);
        io.write_value(Out::numbers, Box::new(Arc::new(vec![7u32]) as Numbers));
    }
}

/// [`Plus`], ending the far side [`TO_END`] holds, if any, in its run.
struct PlusEnding;

/// The far side [`PlusEnding`] is to end.
static TO_END: Mutex<Option<FarSide>> = Mutex::new(None);

impl DynInstance for PlusEnding {
    fn call(&mut self, f: usize, io: &mut Io) {
        drop(TO_END.lock().unwrap().take());
        Plus.call(f, io);
    }
}

impl DynInstance for Plus {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read_value(In::numbers).expect("connected").downcast_ref::<Numbers>().expect("numbers");
        io.write_value(Out::more, Box::new(Arc::new(given.iter().map(|n| n + 1000).collect::<Vec<u32>>()) as Numbers));
    }
}

/// A planted type of open functions (a function of a number), its empty value giving 0.
type Opened = Arc<dyn Fn(u32) -> u32 + Send + Sync>;

fn opened(name: &'static str) -> Port {
    static EMPTY: std::sync::OnceLock<[(&'static str, &'static str); 1]> = std::sync::OnceLock::new();
    let code = EMPTY.get_or_init(|| [(apis().1, "fn $self.value.f(x: u32) -> u32 { return 0u; }\n")]);
    let port = Port::of::<Opened>(name).functions(const { &[mr_core::EdgeFn::closure("f", &[("x", mr_parts::passed::COUNT)], mr_parts::passed::COUNT)] });
    port.empty(mr_core::Empty { native: || Box::new(Arc::new(|_: u32| 0u32) as Opened), code, offers: &[] })
}

/// The count of its runs as its state, in words; its open functions add it.
struct Opens(u32);

impl DynInstance for Opens {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 += 1;
            return;
        }
        let count = self.0;
        io.write::<Opened>(Out::out, Arc::new(move |x: u32| x + count));
    }
    fn words_version(&self) -> u64 {
        self.0 as u64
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

/// Open functions adding a number it reads to what those it takes give.
struct OpensOver;

impl DynInstance for OpensOver {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (over, more) = (io.read::<Opened>(In::r#in).clone(), io.read::<Numbers>(In::numbers)[0]);
        io.write::<Opened>(Out::out, Arc::new(move |x: u32| over(x) + more));
    }
}

/// Open functions adding a number it reads.
struct OpensNumber;

impl DynInstance for OpensNumber {
    fn call(&mut self, _: usize, io: &mut Io) {
        let more = io.read::<Numbers>(In::numbers)[0];
        io.write::<Opened>(Out::out, Arc::new(move |x: u32| x + more));
    }
}

/// Gives what the open functions it takes give for 7; and the same as `shown` by a function that
/// waits for numbers.
struct AsksTwice;

impl DynInstance for AsksTwice {
    fn call(&mut self, f: usize, io: &mut Io) {
        let given = Arc::new(vec![io.read::<Opened>(In::r#in)(7)]) as Numbers;
        io.write_value(if f == 0 { Out::out } else { Out::shown }, Box::new(given));
    }
}

/// With `shine`, what the open functions it then takes give for 7; else none.
struct AsksShining(bool);

impl DynInstance for AsksShining {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = if self.0 { vec![io.read::<Opened>(In::r#in)(7)] } else { vec![] };
        io.write_value(Out::out, Box::new(Arc::new(given) as Numbers));
    }
}

/// Whether making an [`AsksShining`] with `shine` waits, until a [`LetsGo`] runs.
static HELD: (Mutex<bool>, std::sync::Condvar) = (Mutex::new(false), std::sync::Condvar::new());

/// Taken by each test that sets [`HELD`]: one lets go what another holds.
static HOLDS: Mutex<()> = Mutex::new(());

/// The numbers it reads, letting go what [`HELD`] holds.
struct LetsGo;

impl DynInstance for LetsGo {
    fn call(&mut self, _: usize, io: &mut Io) {
        *HELD.0.lock().unwrap() = false;
        HELD.1.notify_all();
        let given = io.read::<Numbers>(In::numbers).clone();
        io.write_value(Out::more, Box::new(given));
    }
}

/// No input; output `out` of open functions adding the count of its runs.
fn opens_instance() -> Node {
    Node {
        outputs: vec![opened("out")],
        functions: vec![
            FnDecl { reads: vec![Read::State], writes: vec![Write::State], apis: vec!["scalar"], pure: false, ..FnDecl::new("tick", Domain::Once) },
            FnDecl { reads: vec![Read::State], writes: vec![Out::out.write(mr_core::Out::Callable)], apis: vec!["scalar"], ..FnDecl::new("f", Domain::Open) },
        ],
        doc: "Counts its runs; its open functions add the count.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Opens(0))))
    }
}

/// Gives what the open functions it takes give for 7.
struct Asks;

impl DynInstance for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.read::<Opened>(In::r#in)(7);
        io.write_value(Out::out, Box::new(Arc::new(vec![v]) as Numbers));
    }
}

/// Input `in` taking open functions, output `out` what they give for 7.
fn asks_instance() -> Node {
    Node {
        inputs: vec![opened("in")],
        outputs: vec![numbers("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::Calls)],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        doc: "Asks the open functions it takes.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Asks)))
    }
}

/// One row, as wide as the first of the numbers stating it.
const ROW: mr_core::Shape = mr_core::Shape::new("row", |w| [w.first().copied().unwrap_or(0), 1]);

/// One row, as wide as the knob `width`.
const WIDTH: mr_core::KnobShape = mr_core::KnobShape::new("width", |k| [k.get("width") as u32, 1]);

/// Sevens, as many as the grid it writes whole has places.
struct Sevens;

impl DynInstance for Sevens {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write_value(Out::more, Box::new(Arc::new(vec![7u32; io.extent[0] as usize]) as Numbers));
    }
}

/// As many numbers as the first of those it reads, each a hundred times that and its place.
struct Row;

impl DynInstance for Row {
    fn call(&mut self, _: usize, io: &mut Io) {
        let n = io.read::<Numbers>(In::size)[0];
        io.write_value(Out::more, Box::new(Arc::new((0..n).map(|k| 100 * n + k).collect::<Vec<u32>>()) as Numbers));
    }
}

/// Each number of its grid plus 1000.
struct Cells;

impl DynInstance for Cells {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read::<Numbers>(In::numbers);
        io.write_value(Out::more, Box::new(Arc::new(io.indices().map(|k| given[k as usize] + 1000).collect::<Vec<u32>>()) as Numbers));
    }
}

/// A number more each run, each taking a second.
struct Slow(u32);

impl DynInstance for Slow {
    fn call(&mut self, _: usize, io: &mut Io) {
        std::thread::sleep(std::time::Duration::from_secs(1));
        self.0 += 1;
        io.write_value(Out::numbers, Box::new(Arc::new(vec![self.0]) as Numbers));
    }
}

fn library() -> Library {
    let mut lib = bare::library().into_library();
    let f = |reads, pure| FnDecl { reads, writes: vec![Write::Output { port: 0, how: mr_core::Out::One }], pure, apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) };
    let input = || vec![Read::Input { input: 0, how: Access::AtAny }];
    let counter = Node {
        outputs: vec![numbers("numbers")],
        functions: vec![f(vec![], false)],
        doc: "Other numbers each run.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Counter::default())))
    };
    let timely = Node {
        functions: vec![],
        knobs: vec![mr_core::KnobDecl { name: "wait", default: Some(4.0), ..Default::default() }],
        new: mr_core::instance_maker(|k| Box::new(Timely(Counter::default(), k.get("wait") as u64))),
        doc: "A count, risen by a timer.",
        ..counter.clone()
    };
    let timely = timely.formed(Timely::forms(), "scalar", None);
    let counter_shows = Node {
        inputs: vec![numbers("seen").reads_own(Out::numbers)],
        outputs: vec![numbers("numbers"), numbers("shown")],
        functions: vec![f(vec![], false), FnDecl { writes: vec![Out::shown.write(mr_core::Out::One)], ..f(input(), true) }],
        doc: "Other numbers each run, and those it reads of its own.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(CounterShows::default())))
    };
    let functions = &counter_shows.functions;
    assert_eq!(functions[1].name, "f");
    let counter_shows = Node { functions: vec![functions[0].clone(), FnDecl { name: "show", ..functions[1].clone() }], ..counter_shows.clone() };
    let plus = Node {
        inputs: vec![numbers("numbers")],
        outputs: vec![numbers("more")],
        functions: vec![f(input(), true)],
        doc: "Each number plus 1000.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Plus)))
    };
    let going = Node { inputs: vec![numbers("numbers").goes_on(SMALL, "it as it is")], ..plus.clone() };
    let slow = Node {
        outputs: vec![numbers("numbers")],
        functions: vec![f(vec![], false)],
        doc: "A number more each run, a second a run.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Slow(0))))
    };
    let ending = Node { new: mr_core::instance_maker(|_| Box::new(Ending(Counter::default()))), ..counter.clone() };
    let failing = Node {
        knobs: vec![mr_core::KnobDecl { name: "made", default: Some(1.0), doc: "0: a panic on a far side", ..Default::default() }],
        new: mr_core::instance_maker(|k| {
            assert!(k.get("made") > 0.0 || env::var(CHILD).is_err(), "planted: not made");
            Box::new(Failing(Counter::default()))
        }),
        ..counter.clone()
    };
    let seven_ending = Node { functions: vec![f(vec![], true)], new: mr_core::instance_maker(|_| Box::new(SevenEnding)), ..counter.clone() };
    let elsewhere = Node { new: mr_core::instance_maker(|_| Box::new(elsewhere())), ..counter.clone() };
    // A type with no stored form.
    let loose = Node { outputs: vec![Port::of::<Vec<f32>>("loose")], ..counter.clone() };
    let tight = Node { inputs: vec![Port::of::<Vec<f32>>("loose")], ..plus.clone() };
    // The counter said pure: skipped where what did not change is.
    let still = Node { functions: vec![f(vec![], true)], ..counter.clone() };
    let paired = Node {
        outputs: vec![pairs("pairs").gives("twice")],
        doc: "Pairs, other each run.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Pairs(0, k.gives(Out::pairs, "twice")))))
    };
    let paired_parting = Node {
        functions: counter.functions.clone(),
        new: mr_core::instance_maker(|k| Box::new(PairsParting::new(k.gives(Out::pairs, "twice")))),
        ..paired.clone()
    };
    let narrow = Node {
        inputs: vec![pairs("pairs")],
        doc: "The pairs' numbers plus 1000.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(PlusPairs(false))))
    };
    let held = Node {
        inputs: vec![pairs("pairs")],
        outputs: plus.outputs.clone(),
        functions: plus.functions.clone(),
        doc: "The pairs' numbers plus 1000, then doubled where held.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(PlusPairs(k.holds(In::pairs, "twice")))))
    };
    let wide = Node {
        inputs: vec![pairs("pairs").reads("twice")],
        doc: "The pairs' numbers plus 1000, then doubled.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(PlusPairs(true))))
    };
    let (paired, narrow, wide) = (Node { functions: counter.functions.clone(), ..paired }, Node { outputs: plus.outputs.clone(), functions: plus.functions.clone(), ..narrow }, Node { outputs: plus.outputs.clone(), functions: plus.functions.clone(), ..wide });
    let view = mr_testing::planted::sight::sight("view", apis().0, apis().1);
    let dull = Node {
        inputs: vec![numbers("numbers"), view.clone()],
        outputs: vec![lit("lit")],
        functions: vec![f(input(), true)],
        doc: "Each number and its view's precision.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Dull(k.recompiled("precision").unwrap_or(0.0) as u32))))
    };
    let glinting = Node {
        inputs: vec![lit("lit"), numbers("glints").only_with(GLINT), view.clone().reads(GLINT.name)],
        outputs: vec![lit("more")],
        functions: vec![f(vec![In::lit.read(Access::AtAny), In::glints.read(Access::AtAny)], true)],
        doc: "Each number plus 1000, and with glint its glints.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Glinting(k.with(GLINT.name)))))
    };
    let shining = Node {
        inputs: vec![numbers("numbers"), numbers("glow").only_with(SHINE), view.reads(SHINE.name)],
        outputs: plus.outputs.clone(),
        functions: vec![f(vec![In::numbers.read(Access::AtAny), In::glow.read(Access::AtAny)], true)],
        doc: "Each number plus 1000, and with shine its glow.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Shining(k.with(SHINE.name)))))
    };
    // Plus over the items of a piece, on a work group.
    let items = FnDecl { domain: Domain::Items { input: 0 }, ..f(vec![Read::Input { input: 0, how: Access::AtOwn }], true) };
    let piecewise = Node { functions: vec![items], ..plus.clone() };
    // Each number plus 1000, reading the view's number of camera data (and nothing of it).
    let camera = mr_core::input::stored_type(&lib, "camera data").expect("camera data");
    let one_run = mr_parts::view_numbers().into_iter().find(|f| f.ty == camera.ty).expect("its view's number").part;
    let in_run = Node {
        inputs: vec![numbers("numbers"), Port { name: "camera", ..camera }.reads(one_run)],
        functions: vec![f(vec![In::numbers.read(Access::AtAny), Read::Input { input: 1, how: Access::AtAny }], true)],
        ..plus.clone()
    };
    let passing = Node { inputs: vec![numbers("numbers")], ..plus.clone() };
    let half_a = Node {
        outputs: vec![Port { name: "half", ..duo_variant(1) }],
        new: mr_core::instance_maker(|_| Box::new(Half::<0>(0))),
        ..counter.clone()
    };
    let half_b = Node {
        outputs: vec![Port { name: "half", ..duo_variant(2) }],
        new: mr_core::instance_maker(|_| Box::new(Half::<1>(0))),
        ..counter.clone()
    };
    let since = Node {
        inputs: vec![numbers("now"), numbers("before").starts_as(In::now)],
        functions: vec![f(vec![In::now.read(Access::AtAny), In::before.read(Access::AtAny)], true)],
        new: mr_core::instance_maker(|_| Box::new(Since)),
        ..plus.clone()
    };
    // The words of the camera data it reads.
    let camera = mr_core::input::stored_type(&lib, "camera data").expect("camera data");
    let stored = camera.stored.expect("a stored form");
    let seen = Node {
        inputs: vec![Port { name: "camera", ..camera }],
        new: mr_core::instance_maker(move |_| Box::new(Seen(stored))),
        ..plus.clone()
    };
    let sums = vec![Read::Input { input: 0, how: Access::AtAny }, Read::State];
    let summed = Node {
        functions: vec![FnDecl { writes: vec![Write::State, Write::Output { port: 0, how: mr_core::Out::One }], apis: vec!["scalar", apis().1], ..f(sums, false) }],
        // Never run here: it gives its nodes the knobs of a node on a device.
        code: vec![(apis().1, "fn $self.f() {}")],
        knobs: vec![mr_core::KnobDecl { name: "scale", default: Some(1.0), ..Default::default() }],
        new: mr_core::instance_maker(|k| Box::new(Summed(k.get("scale") as u32, vec![]))),
        ..plus.clone()
    };
    let summed_ending = Node { new: mr_core::instance_maker(|k| Box::new(SummedEnding(Summed(k.get("scale") as u32, vec![]), k.get("past") as u32))), ..summed.clone() };
    let summed_ending = Node { knobs: [&summed.knobs[..], &[mr_core::KnobDecl { name: "past", ..Default::default() }]].concat(), ..summed_ending };
    let parting = Node { new: mr_core::instance_maker(|k| Box::new(Parting::new(k.get("scale") as u32))), ..summed.clone() };
    let plus_ending = Node { new: mr_core::instance_maker(|_| Box::new(PlusEnding)), ..plus.clone() };
    // Pure ones: there only where something reads them.
    let pure = |c: &Node| Node { functions: c.functions.iter().map(|f| FnDecl { pure: true, ..f.clone() }).collect(), ..c.clone() };
    let (sums, still_a, still_b, unmade) = (pure(&summed), pure(&half_a), pure(&half_b), pure(&failing));
    let dueted = Node {
        outputs: vec![duo("duo").gives("a").gives("b")],
        doc: "A duo, other each run.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Dueted(0, k.member_written(Out::duo, "a"), k.member_written(Out::duo, "b")))))
    };
    let dueted = Node { functions: counter.functions.clone(), ..dueted };
    let duet = Node {
        inputs: vec![duo("duo").reads("a").reads("b")],
        outputs: plus.outputs.clone(),
        functions: plus.functions.clone(),
        doc: "Its duo's members added, plus 1000.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Duet(k.member_read(In::duo, "a"), k.member_read(In::duo, "b")))))
    };
    // A row as wide as `size` says: its writer states the grid, or states none; and read at each
    // place of the grid `size` states.
    let across = mr_core::GridSize::Extent { input: 0, shape: &ROW };
    let rowed = Node {
        inputs: vec![numbers("size")],
        functions: vec![FnDecl { writes: vec![Write::Output { port: 0, how: mr_core::Out::Whole(across) }], ..f(input(), true) }],
        doc: "A row as wide as its size.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Row)))
    };
    let rowed = Node { outputs: plus.outputs.clone(), ..rowed };
    let sevens = Node {
        inputs: vec![],
        functions: vec![FnDecl { writes: vec![Write::Output { port: 0, how: mr_core::Out::Whole(mr_core::GridSize::Knobs(&WIDTH)) }], ..f(vec![], true) }],
        knobs: vec![mr_core::KnobDecl { name: "width", default: Some(1.0), ..Default::default() }],
        new: mr_core::instance_maker(|_| Box::new(Sevens)),
        ..rowed.clone()
    };
    let spread = Node { functions: vec![f(input(), true)], ..rowed.clone() };
    let cells = Node {
        inputs: vec![numbers("size"), numbers("numbers")],
        functions: vec![FnDecl { domain: Domain::Grid(across), ..f(vec![In::numbers.read(Access::AtOwn)], true) }],
        new: mr_core::instance_maker(|_| Box::new(Cells)),
        ..plus.clone()
    };
    let stepper = Node {
        outputs: vec![steps("steps")],
        doc: "One step a run.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Stepper(0))))
    };
    let stepper = Node { functions: counter.functions.clone(), ..stepper };
    let telling = Node {
        outputs: vec![steps("steps")],
        doc: "One step a run, all told to who begins over.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Telling::default())))
    };
    let telling = telling.formed(Telling::forms(), "scalar", None);
    let piles_beside = Node {
        inputs: vec![steps("steps"), numbers("numbers")],
        functions: vec![FnDecl { reads: vec![In::steps.read(Access::AtAny), In::numbers.read(Access::AtAny), Read::State], ..sums.functions[0].clone() }],
        new: mr_core::instance_maker(|_| Box::new(Piles(0))),
        ..sums.clone()
    };
    let taking = f(vec![In::steps.read(Access::AtAny), In::told.read(Access::AtAny), Read::State], false);
    let show = FnDecl { name: "show", writes: vec![Out::shown.write(mr_core::Out::One)], ..f(vec![In::seen.read(Access::AtAny)], true) };
    let tells = Node {
        inputs: vec![steps("steps"), steps("told"), numbers("seen").reads_own(Out::numbers)],
        outputs: vec![numbers("numbers"), numbers("shown")],
        functions: vec![FnDecl { writes: vec![Out::numbers.write(mr_core::Out::One), Write::State], ..taking }, show],
        doc: "Counts steps, and shows the count.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Tells(0))))
    };
    let both_steps = Node {
        inputs: vec![steps("steps"), steps("before"), numbers("numbers")],
        outputs: vec![steps("steps"), steps("passed")],
        functions: vec![
            f(vec![In::steps.read(Access::AtAny), In::before.read(Access::AtAny)], true),
            FnDecl {
                name: "pass",
                writes: vec![Out::passed.write(mr_core::Out::One)],
                ..f(vec![In::steps.read(Access::AtAny), In::before.read(Access::AtAny), In::numbers.read(Access::AtAny)], true)
            },
        ],
        new: mr_core::instance_maker(|_| Box::new(BothSteps)),
        ..stepper.clone()
    };
    let mixed_steps = Node {
        inputs: both_steps.inputs[..2].to_vec(),
        outputs: both_steps.outputs[..1].to_vec(),
        functions: both_steps.functions[..1].to_vec(),
        ..both_steps.clone()
    };
    let summed_all = Node { new: mr_core::instance_maker(|_| Box::new(SummedAll)), ..plus.clone() };
    let halving = FnDecl {
        reads: vec![In::before.read(Access::AtOwn), Read::State],
        writes: vec![Out::numbers.write(mr_core::Out::Emit), Write::State],
        ..FnDecl { domain: Domain::Items { input: 1 }, ..f(vec![], false) }
    };
    let total = FnDecl { name: "total", reads: vec![Read::State], writes: vec![Out::more.write(mr_core::Out::One)], ..f(vec![], true) };
    let halves = Node {
        inputs: vec![numbers("numbers"), numbers("before").starts_as(In::numbers)],
        outputs: vec![numbers("numbers").work(), numbers("more")],
        functions: vec![halving, total],
        doc: "Halves numbers until none is left.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Halves(0))))
    };
    let asks_beside = asks_instance();
    let asks_beside = Node { inputs: vec![asks_beside.inputs[0].clone(), numbers("numbers")], ..asks_beside };
    let asks_beside = Node {
        functions: vec![FnDecl { reads: vec![In::r#in.read(Access::Calls), In::numbers.read(Access::AtAny)], ..asks_beside.functions[0].clone() }],
        ..asks_beside
    };
    let opens_over = Node {
        inputs: vec![opened("in"), numbers("numbers")],
        outputs: vec![opened("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::Calls), In::numbers.read(Access::AtAny)],
            writes: vec![Out::out.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("f", Domain::Open)
        }],
        doc: "Its open functions add a number to what those it takes give.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(OpensOver)))
    };
    let opens_number = Node {
        inputs: vec![numbers("numbers")],
        functions: vec![FnDecl { reads: vec![In::numbers.read(Access::AtAny)], apis: vec!["scalar", apis().1], ..opens_over.functions[0].clone() }],
        code: vec![(apis().1, "fn $self.out.f(x: u32) -> u32 { return x + $any.numbers(0u); }\n")],
        new: mr_core::instance_maker(|_| Box::new(OpensNumber)),
        ..opens_over.clone()
    };
    let asks_twice = Node {
        outputs: vec![numbers("out"), numbers("shown")],
        functions: vec![
            FnDecl { reads: vec![In::r#in.read(Access::Calls)], ..asks_beside.functions[0].clone() },
            FnDecl { name: "again", writes: vec![Out::shown.write(mr_core::Out::One)], ..asks_beside.functions[0].clone() },
        ],
        new: mr_core::instance_maker(|_| Box::new(AsksTwice)),
        ..asks_beside.clone()
    };
    let asks_shining = Node {
        inputs: vec![opened("in").only_with(SHINE), numbers("numbers"), mr_testing::planted::sight::sight("view", apis().0, apis().1).reads(SHINE.name)],
        new: mr_core::instance_maker(|k| {
            let shines = k.with(SHINE.name);
            let wait = std::time::Duration::from_secs(60);
            drop(HELD.1.wait_timeout_while(HELD.0.lock().unwrap(), wait, |held| *held && shines).unwrap());
            Box::new(AsksShining(shines))
        }),
        functions: vec![FnDecl { apis: vec!["scalar", apis().1], ..asks_beside.functions[0].clone() }],
        code: vec![(apis().1, "$with shine\nfn $self.run() -> u32 { return $in.f(7u); }\n$else\nfn $self.run() -> u32 { return 0u; }\n$end\n")],
        ..asks_beside.clone()
    };
    let lets_go = Node { new: mr_core::instance_maker(|_| Box::new(LetsGo)), ..plus.clone() };
    let piles = Node {
        inputs: vec![steps("steps")],
        new: mr_core::instance_maker(|_| Box::new(Piles(0))),
        ..sums.clone()
    };
    lib.nodes_mut().extend([
        (Planted::OpensOver.name(), mr_core::node_maker(move || opens_over.clone())),
        (Planted::OpensNumber.name(), mr_core::node_maker(move || opens_number.clone())),
        (Planted::AsksTwice.name(), mr_core::node_maker(move || asks_twice.clone())),
        (Planted::AsksShining.name(), mr_core::node_maker(move || asks_shining.clone())),
        (Planted::LetsGo.name(), mr_core::node_maker(move || lets_go.clone())),
        (Planted::Piles.name(), mr_core::node_maker(move || piles.clone())),
        (Planted::PilesBeside.name(), mr_core::node_maker(move || piles_beside.clone())),
        (Planted::Tells.name(), mr_core::node_maker(move || tells.clone())),
        (Planted::MixedSteps.name(), mr_core::node_maker(move || mixed_steps.clone())),
        (Planted::BothSteps.name(), mr_core::node_maker(move || both_steps.clone())),
        (Planted::SummedAll.name(), mr_core::node_maker(move || summed_all.clone())),
        (Planted::Halves.name(), mr_core::node_maker(move || halves.clone())),
        (Planted::AsksBeside.name(), mr_core::node_maker(move || asks_beside.clone())),
        (Planted::Sums.name(), mr_core::node_maker(move || sums.clone())),
        (Planted::StillA.name(), mr_core::node_maker(move || still_a.clone())),
        (Planted::StillB.name(), mr_core::node_maker(move || still_b.clone())),
        (Planted::Unmade.name(), mr_core::node_maker(move || unmade.clone())),
        (Planted::Sevens.name(), mr_core::node_maker(move || sevens.clone())),
        (Planted::Rowed.name(), mr_core::node_maker(move || rowed.clone())),
        (Planted::Spread.name(), mr_core::node_maker(move || spread.clone())),
        (Planted::Cells.name(), mr_core::node_maker(move || cells.clone())),
        (Planted::Dueted.name(), mr_core::node_maker(move || dueted.clone())),
        (Planted::Passing.name(), mr_core::node_maker(move || passing.clone())),
        (Planted::Summed.name(), mr_core::node_maker(move || summed.clone())),
        (Planted::SummedEnding.name(), mr_core::node_maker(move || summed_ending.clone())),
        (Planted::Parting.name(), mr_core::node_maker(move || parting.clone())),
        (Planted::PlusEnding.name(), mr_core::node_maker(move || plus_ending.clone())),
        (Planted::Duet.name(), mr_core::node_maker(move || duet.clone())),
        (Planted::HalfA.name(), mr_core::node_maker(move || half_a.clone())),
        (Planted::HalfB.name(), mr_core::node_maker(move || half_b.clone())),
        (Planted::Since.name(), mr_core::node_maker(move || since.clone())),
        (Planted::Dull.name(), mr_core::node_maker(move || dull.clone())),
        (Planted::Glinting.name(), mr_core::node_maker(move || glinting.clone())),
        (Planted::Seen.name(), mr_core::node_maker(move || seen.clone())),
        (Planted::Runs.name(), mr_core::node_maker(move || in_run.clone())),
        (Planted::Piecewise.name(), mr_core::node_maker(move || piecewise.clone())),
        (Planted::Shining.name(), mr_core::node_maker(move || shining.clone())),
        (Planted::Paired.name(), mr_core::node_maker(move || paired.clone())),
        (Planted::PairedParting.name(), mr_core::node_maker(move || paired_parting.clone())),
        (Planted::Stepper.name(), mr_core::node_maker(move || stepper.clone())),
        (Planted::Telling.name(), mr_core::node_maker(move || telling.clone())),
        (Planted::Held.name(), mr_core::node_maker(move || held.clone())),
        ("narrow", mr_core::node_maker(move || narrow.clone())),
        (Planted::Wide.name(), mr_core::node_maker(move || wide.clone())),
        (Planted::Counter.name(), mr_core::node_maker(move || counter.clone())),
        (Planted::Timely.name(), mr_core::node_maker(move || timely.clone())),
        (Planted::CounterShows.name(), mr_core::node_maker(move || counter_shows.clone())),
        ("seven_ending", mr_core::node_maker(move || seven_ending.clone())),
        ("still", mr_core::node_maker(move || still.clone())),
        (Planted::Ending.name(), mr_core::node_maker(move || ending.clone())),
        ("failing", mr_core::node_maker(move || failing.clone())),
        (Planted::Plus.name(), mr_core::node_maker(move || plus.clone())),
        (Planted::Going.name(), mr_core::node_maker(move || going.clone())),
        (Planted::Loose.name(), mr_core::node_maker(move || loose.clone())),
        (Planted::Tight.name(), mr_core::node_maker(move || tight.clone())),
        (Planted::FarView.name(), mr_core::node_maker(far_view)),
        (Planted::Slow.name(), mr_core::node_maker(move || slow.clone())),
        (Planted::Opens.name(), mr_core::node_maker(opens_instance)),
        (Planted::Asks.name(), mr_core::node_maker(asks_instance)),
        (Planted::RaysKept.name(), mr_core::node_maker(rays_kept)),
        (Planted::RaysEnding.name(), mr_core::node_maker(rays_ending)),
        ("elsewhere", mr_core::node_maker(move || elsewhere.clone())),
    ]);
    let planted = ["telling", "opens_over", "opens_number", "asks_twice", "asks_shining", "lets_go", "piles_beside", "tells", "both_steps", "mixed_steps", "summed_all", "halves", "asks_beside", "piles", "sums", "still_a", "still_b", "unmade", "sevens", "rowed", "spread", "cells", "passing", "summed", "summed_ending", "parting", "plus_ending", "dueted", "duet", "half_a", "half_b", "since", "seen", "dull", "glinting", "in_run", "piecewise", "shining", "paired", "paired_parting", "stepper", "held", "narrow", "wide", "timely", "counter", "counter_shows", "seven_ending", "still", "ending", "failing", "plus", "going", "loose", "tight", "far_view", "rays_kept", "rays_ending", "elsewhere", "opens", "asks", "slow", bare::ABOVE, bare::HALVED];
    derived(lib, &planted)
}

/// `lib` with the code of its nodes `names`, planted in this file, as a build would derive
/// it of the file: each its own part, the file's and the core: a node whose code is not
/// known stands on no far machine.
fn derived(mut lib: Library, names: &[&str]) -> Library {
    let code = lib.code_mut();
    code.parts.push(("tests/far.rs".into(), "0".into()));
    for (k, name) in names.iter().enumerate() {
        let part = format!("tests/far.rs {name}");
        code.parts.push((part.clone(), (k + 1).to_string()));
        code.runs.push((name.to_string(), vec![part, "mr-core".into(), "tests/far.rs".into()]));
    }
    lib
}

/// Gives the rays it reads, through their stored form.
struct RaysKept(Stored);

impl DynInstance for RaysKept {
    fn call(&mut self, _: usize, io: &mut Io) {
        let words = (self.0.upload)(io.read_value(In::rays).expect("rays"));
        io.write_value(Out::rays, (self.0.download)(&words, None, self.0.held));
    }
}

/// [`RaysKept`], the far side it runs on ended as it is to give its third.
struct RaysEnding(RaysKept, u32);

impl DynInstance for RaysEnding {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.1 += 1;
        ends_at(self.1);
        self.0.call(f, io);
    }
}

fn rays_ending() -> Node {
    let stored = rays().stored.expect("a stored form");
    Node { new: mr_core::instance_maker(move |_| Box::new(RaysEnding(RaysKept(stored), 0))), ..rays_kept() }
}

/// The port of the rays the library's camera probe gives.
fn rays() -> Port {
    let probe = mr_testing::library().node("ray_probe").expect("the camera probe");
    Port { name: "rays", ..probe.outputs[0].clone() }
}

fn rays_kept() -> Node {
    let stored = rays().stored.expect("a stored form");
    let reads = vec![Read::Input { input: 0, how: Access::AtAny }];
    Node {
        inputs: vec![rays()],
        outputs: vec![rays()],
        functions: vec![FnDecl { reads, writes: vec![Write::Output { port: 0, how: mr_core::Out::One }], apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) }],
        doc: "The rays it reads.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(RaysKept(stored))))
    }
}

/// A view made on machine `machine` (`None`: this one), the camera of the library's `cam` over
/// it and its rays probed there, read here; `settings` given.
fn rays_pipeline(machine: Option<&str>, settings: &[&str]) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        there = there.on_machine(m);
    }
    let view = s.add(Planted::FarView).named("given").within(there);
    let cam = s.add(ViewCamera::PinholeCamera).named("cam").within(there);
    cam.view(view.out(Out::view));
    let probe = s.add(CameraSamples::RayProbe).named("probe").within(there);
    probe.camera(cam.camera);
    probe.view(view.out(Out::view));
    let kept = s.add(Planted::RaysKept).named("kept");
    kept.read(In::rays, probe.rays);
    s.output(kept.out(Out::rays)).named("o");
    let mut a = s.assembled(library()).unwrap_or_else(|e| panic!("{e}"));
    let settings = mr_core::pipeline::Settings::parse(settings.iter().copied()).unwrap();
    mr_parts::set(&mut a, &settings).unwrap_or_else(|e| panic!("{e}"));
    a
}

/// The node of [`library`] a case names, which another process is told as text.
fn listed(name: &str) -> mr_core::pipeline::Listed {
    library().listing(name).unwrap_or_else(|e| panic!("{e}"))
}

/// The counter on a unit of machine `machine` (`None`: this one), read by `plus` here, whose
/// numbers are the output; `source` and `reader` the nodes.
fn compiled(machine: Option<&str>, source: &str, reader: &str) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        there = there.on_machine(m);
    }
    let counted = s.add(listed(source)).named("counted").within(there);
    let (taken, given) = match source {
        "loose" => (In::loose, Out::loose),
        "paired" => (In::pairs, Out::pairs),
        "dueted" => (In::duo, Out::duo),
        _ => (In::numbers, Out::numbers),
    };
    let more = s.add(listed(reader)).named("more");
    more.read(taken, counted.out(given));
    s.output(more.out(Out::more)).named("o");
    // What a pipeline requests of the system is asked by a view, read by nothing.
    s.input("Vec<Sight<0>>").named("asks");
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// A pipeline by name with a node instance on machine `machine`, which names a unit here its
/// fallback (`None`: all of it here); one output. `counter`, `ending` and `elsewhere`: that node
/// there, what it gives plus 1000, then summed here, then a counter here and the numbers that gave
/// the run before. `slow`: a counter here, then that there read at its own pace; `both`: that
/// counter there too. `still`, `seven_ending`: that node there, always the same, read at its own
/// pace.
/// `mixed`: a counter here and one there, joined, read at its own pace; `mixed_led`: the one here
/// plus 1000, and beside them sums there that only a feature turned off reads. `input`: the words
/// of an input given there, read at its own pace. `two`: a counter there, summed on a second
/// machine, plus 1000 here; `two_ending`: that machine ended in the third run asking it;
/// `two_ended`: ended here in a run it answered. `parting`: a counter here, summed there, the
/// machine ended as that sum is made again; `parting_paced`: read at its own pace; `parting_pairs`:
/// pairs made there, the machine ended as they are made again. `beside`: `ending` there, and what
/// only node instances here make, which run before it: a counter's numbers, those of the run
/// before, their sums, what open functions over a count give, and, after the numbers of the one
/// there, what they gave the run before; `beside_paced`: read at its own pace. `apart`: a counter
/// here, `ending` there, and the sums of that counter's numbers, which another section takes.
/// `steps`: how many steps were taken over an asynchronous edge, summed there, the machine ended as
/// it is to give its third sums, and the sums of a counter's numbers, made before it is asked,
/// beside those of numbers taken over an asynchronous edge after it. `answered`: on a second
/// machine, which names no fallback, the sums of a counter there, how many steps entering it, and
/// how many made there, a node instance took; how many of those entering one took that reads late
/// what the first machine gives, and how many of the first's, late, alone and brought together here
/// with those entering; those sums summed again on the first, ended as it is to give its third; and
/// how many steps, made there and entering, a function there that runs apart took; `answering`: the
/// same, the first machine going on. `turned`: how many steps of the input `k`, those of the run
/// before again beside them, each of two node instances took, summed there, and how many a function
/// of their source passes on that waits for a second machine; `gated_late`: what open functions
/// calling a count's late give past a gate, called before that machine is asked and, waiting for a
/// second one, after it, and past a gate that waits for the second; `shone_late`: what open
/// functions give now and, with `shine`, late: over a count, past a gate that let them through, of
/// a number, calling a count's late, past a gate that waits for a second machine, and calling a
/// count's of another section; `rounds`: how many items a cycle run in rounds took, summed there;
/// `gated`: what open functions over a count give past a gate, summed there, and, once that is,
/// past others, over a late edge too: that machine ended as it is to give its third sums in each.
/// `first_late` and a device: what open functions of a number give now, summed there, that machine
/// ended in its first run, and, with
/// `shine`, what they give late to a caller on that device. `sections`: a counter here and its sums,
/// with `ending` there and open functions past a gate called after it, and another counter and its
/// sums, one section with `shine`, else two; then what each of the two gives. `fed`: the numbers of
/// an input summed there. `rays`: a camera's rays made on a device here, passed on there.
fn resting(case: &str, machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    let spare = s.unit(&["cpu"]).named("spare");
    if let Some(m) = machine {
        let m = m.trim_end_matches("-b");
        there = there.on_machine(m);
        s.fallback(m, spare);
    }
    // A unit of a second machine, which names no fallback.
    let beyond = || {
        let beyond = s.unit(&["cpu"]).named("beyond");
        machine.map_or(beyond, |m| beyond.on_machine(&format!("{}-b", m.trim_end_matches("-b"))))
    };
    let paced = |out: mr_core::pipeline::Output| {
        let lazy = s.add(Planted::Passing).named("lazy");
        lazy.read(In::numbers, out).asynchronous();
        lazy.out(Out::more)
    };
    // The numbers of the one, then those of the other.
    let joined = |name: &str, one: mr_core::pipeline::Output, other: mr_core::pipeline::Output| {
        let both = s.add(Planted::Since).named(name);
        both.read(In::now, one);
        both.read(In::before, other);
        both.out(Out::more)
    };
    let shown = match case {
        "counter" | "ending" | "elsewhere" => {
            let counted = s.add(listed(case)).named("counted").within(there).out(Out::numbers);
            let read = |node: Planted| {
                let read = s.add(node).named(node.name());
                read.read(In::numbers, counted.clone());
                read.out(Out::more)
            };
            let own = s.add(Planted::Counter).named("own").out(Out::numbers);
            let held = s.add(Planted::Since).named("held");
            held.read(In::now, own.clone());
            held.read(In::before, own).late();
            joined("all", joined("made", read(Planted::Plus), read(Planted::Summed)), held.out(Out::more))
        }
        "slow" | "both" => {
            let own = s.add(Planted::Counter).named("own");
            let own = if case == "both" { own.within(there) } else { own };
            joined("both", own.out(Out::numbers), paced(s.add(Planted::Slow).named("slow").within(there).out(Out::numbers)))
        }
        "still" | "seven_ending" => paced(s.add(listed(case)).named("counted").within(there).out(Out::numbers)),
        "mixed" => {
            let own = s.add(Planted::Counter).named("own").out(Out::numbers);
            paced(joined("both", own, s.add(Planted::Counter).named("counted").within(there).out(Out::numbers)))
        }
        "mixed_led" => {
            let counted = s.add(Planted::Counter).named("counted").within(there).out(Out::numbers);
            let sums = s.add(Planted::Sums).named("sums").within(there);
            sums.read(In::numbers, counted.clone());
            let made = s.add(Planted::Shining).named("made");
            made.read(In::numbers, s.add(Planted::Counter).named("own").out(Out::numbers));
            made.read(In::glow, sums.out(Out::more));
            made.read(In::view, s.input("Vec<Sight<0>>").named("v").field("shine", 0));
            paced(joined("both", made.out(Out::more), counted))
        }
        // A counter there summed on another machine, naming the same fallback.
        "two" | "two_ending" | "two_ended" => {
            let mut other = s.unit(&["cpu"]).named("other");
            if let Some(m) = machine {
                let m = format!("{}-b", m.trim_end_matches("-b"));
                other = other.on_machine(&m);
                s.fallback(&m, spare);
            }
            let summed = s.add(if case == "two_ending" { Planted::SummedEnding } else { Planted::Summed }).named("summed").within(other);
            summed.read(In::numbers, s.add(Planted::Counter).named("counted").within(there).out(Out::numbers));
            let more = s.add(if case == "two_ended" { Planted::PlusEnding } else { Planted::Plus }).named("more");
            more.read(In::numbers, summed.out(Out::more));
            more.out(Out::more)
        }
        "parting" | "parting_paced" => {
            let summed = s.add(Planted::Parting).named("summed").within(there);
            summed.read(In::numbers, s.add(Planted::Counter).named("own").out(Out::numbers));
            match case {
                "parting" => summed.out(Out::more),
                _ => paced(summed.out(Out::more)),
            }
        }
        "parting_pairs" => {
            let read = s.add(Planted::Held).named("read");
            read.read(In::pairs, s.add(Planted::PairedParting).named("made").within(there).out(Out::pairs));
            read.out(Out::more)
        }
        "apart" => {
            let own = s.add(Planted::Counter).named("own").out(Out::numbers);
            let summed = s.add(Planted::Summed).named("summed");
            summed.read(In::numbers, own.clone()).asynchronous();
            let all = s.add(Planted::Since).named("all");
            all.read(In::now, joined("made", own, s.add(Planted::Ending).named("counted").within(there).out(Out::numbers)));
            all.read(In::before, summed.out(Out::more)).asynchronous();
            all.out(Out::more)
        }
        "beside" | "beside_paced" => {
            let own = s.add(Planted::Counter).named("own").out(Out::numbers);
            let summed = s.add(Planted::Summed).named("summed");
            summed.read(In::numbers, own.clone());
            let opens = s.add(Planted::Opens).named("opens").out(Out::out);
            let asked = |name: &str| s.add(Planted::Asks).named(name);
            let (now, before, held) = (asked("now"), asked("before"), s.add(Planted::Since).named("held"));
            now.read(In::r#in, opens.clone());
            let counted = s.add(Planted::Ending).named("counted").within(there).out(Out::numbers);
            before.read(In::r#in, opens).late();
            held.read(In::now, own.clone());
            held.read(In::before, own.clone()).late();
            let first = joined("first", joined("here", held.out(Out::more), summed.out(Out::more)), now.out(Out::out));
            let all = joined("all", joined("made", first, counted), before.out(Out::out));
            if case == "beside" { all } else { paced(all) }
        }
        "steps" => {
            let taken = s.add(Planted::Piles).named("taken");
            taken.read(In::steps, s.add(Planted::Stepper).named("stepper").out(Out::steps)).asynchronous();
            let taken = taken.out(Out::more);
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            asked.read(In::numbers, taken.clone());
            let with = s.add(Planted::Since).named("with");
            with.read(In::now, s.add(Planted::Counter).named("own").out(Out::numbers));
            with.read(In::before, s.add(Planted::Counter).named("other").out(Out::numbers)).asynchronous();
            let later = s.add(Planted::Summed).named("later");
            later.read(In::numbers, with.out(Out::more));
            joined("all", joined("made", taken, asked.out(Out::more)), later.out(Out::more))
        }
        "answered" | "answering" => {
            let mut other = s.unit(&["cpu"]).named("other");
            if let Some(m) = machine {
                other = other.on_machine(&format!("{}-b", m.trim_end_matches("-b")));
            }
            let on_other = |node: Planted, name: &str| s.add(node).named(name).within(other);
            let kept = on_other(Planted::Summed, "kept");
            kept.read(In::numbers, on_other(Planted::Counter, "counted").out(Out::numbers));
            let entering = s.add(Planted::Stepper).named("stepper").out(Out::steps);
            let piled = on_other(Planted::Piles, "piled");
            piled.read(In::steps, entering.clone());
            let sums = if case == "answered" { Planted::SummedEnding } else { Planted::Summed };
            let asked = s.add(sums).named("asked").within(there);
            asked.read(In::numbers, kept.out(Out::more));
            // Made of the machine lost: as numbers, beside the steps entering; and as steps.
            let beside = on_other(Planted::PilesBeside, "beside");
            beside.read(In::steps, entering.clone());
            beside.read(In::numbers, asked.out(Out::more)).late();
            let lost = on_other(Planted::Piles, "lost");
            let steps_there = s.add(Planted::Stepper).named("steps_there").within(there).out(Out::steps);
            lost.read(In::steps, steps_there.clone()).late();
            // The steps entering beside those of the machine lost, brought together here.
            let mixed = s.add(Planted::MixedSteps).named("mixed");
            mixed.read(In::steps, entering.clone());
            mixed.read(In::before, steps_there).late();
            let mixes = on_other(Planted::Piles, "mixes");
            mixes.read(In::steps, mixed.out(Out::steps));
            // Taken by a function of a node there that runs apart from the rest: steps made there,
            // at its own pace, and those entering.
            let made = on_other(Planted::Stepper, "made").out(Out::steps);
            let taken = on_other(Planted::Piles, "taken");
            taken.read(In::steps, made.clone());
            let tells = on_other(Planted::Tells, "tells");
            tells.read(In::steps, made).asynchronous();
            tells.read(In::told, entering.clone());
            let one = |name: &str, a: mr_core::pipeline::Output, b: mr_core::pipeline::Output| {
                let both = on_other(Planted::Since, name);
                both.read(In::now, a);
                both.read(In::before, b);
                both.out(Out::more)
            };
            let entered = one("first", kept.out(Out::more), piled.out(Out::more));
            let stands = one("stands", entered, one("own", taken.out(Out::more), tells.out(Out::shown)));
            let begins = one("begins", one("lost_too", beside.out(Out::more), lost.out(Out::more)), mixes.out(Out::more));
            joined("all", one("both", stands, begins), asked.out(Out::more))
        }
        "turned" => {
            let given = s.input("Steps").named("k");
            let both = s.add(Planted::BothSteps).named("both");
            both.read(In::steps, given);
            both.read(In::before, given).late();
            let piled = |name: &str| {
                let piled = s.add(Planted::Piles).named(name);
                piled.read(In::steps, both.out(Out::steps));
                piled.out(Out::more)
            };
            let own = joined("own", piled("one"), piled("two"));
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            asked.read(In::numbers, own.clone());
            // Run once the machine is lost: a function of the node that waits for another, asked after.
            let other = s.add(Planted::Summed).named("other").within(beyond());
            other.read(In::numbers, own.clone());
            both.read(In::numbers, other.out(Out::more));
            let passed = s.add(Planted::Piles).named("three");
            passed.read(In::steps, both.out(Out::passed));
            joined("all", joined("mine", own, passed.out(Out::more)), asked.out(Out::more))
        }
        "rounds" => {
            let halves = s.add(Planted::Halves).named("halves");
            halves.read(In::numbers, s.add(Planted::Counter).named("own").out(Out::numbers));
            halves.read(In::before, halves.out(Out::numbers)).iterated();
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            // Every round's items, read after them.
            let items = s.add(Planted::SummedAll).named("items");
            items.read(In::numbers, halves.out(Out::numbers));
            let own = joined("both", halves.out(Out::more), items.out(Out::more));
            asked.read(In::numbers, own.clone());
            joined("all", own, asked.out(Out::more))
        }
        "gated" => {
            let opens = s.add(Planted::Opens).named("opens");
            let gate = || mr_core::pipeline::Gate::default().knob("latency", 1.0);
            let now = s.add(Planted::Asks).named("now");
            now.read(In::r#in, opens.out(Out::out)).gate(gate());
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            asked.read(In::numbers, now.out(Out::out));
            // Run after the machine is asked, reading what it gives.
            let after = |name: &str, late: bool| {
                let after = s.add(Planted::AsksBeside).named(name);
                let edge = after.read(In::r#in, opens.out(Out::out)).gate(gate());
                if late {
                    edge.late();
                }
                after.read(In::numbers, asked.out(Out::more));
                after.out(Out::out)
            };
            let own = joined("own", now.out(Out::out), joined("after", after("later", false), after("before", true)));
            joined("all", own, asked.out(Out::more))
        }
        "gated_late" => {
            let gate = || mr_core::pipeline::Gate::default().knob("latency", 1.0);
            let opens = s.add(Planted::Opens).named("opens");
            let over = |name: &str, number: mr_core::pipeline::Output| {
                let over = s.add(Planted::OpensOver).named(name);
                over.read(In::r#in, opens.out(Out::out)).late();
                over.read(In::numbers, number);
                over.out(Out::out)
            };
            let own = s.add(Planted::Counter).named("own").out(Out::numbers);
            // Called before the machine is asked and, waiting for another, once it is lost.
            let twice = s.add(Planted::AsksTwice).named("twice");
            twice.read(In::r#in, over("before", own)).gate(gate());
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            asked.read(In::numbers, twice.out(Out::out));
            let other = s.add(Planted::Summed).named("other").within(beyond());
            other.read(In::numbers, twice.out(Out::out));
            twice.read(In::numbers, other.out(Out::more));
            // A gate that waits for the other machine: a number crosses it that is made once that
            // gave its own.
            let number = s.add(Planted::AsksBeside).named("number");
            number.read(In::r#in, opens.out(Out::out));
            number.read(In::numbers, other.out(Out::more));
            let after = s.add(Planted::Asks).named("after");
            after.read(In::r#in, over("over", number.out(Out::out))).gate(gate());
            let own = joined("own_two", joined("both", twice.out(Out::out), twice.out(Out::shown)), after.out(Out::out));
            joined("all", own, asked.out(Out::more))
        }
        "shone_late" => {
            let own = s.add(Planted::Summed).named("own");
            own.read(In::numbers, s.add(Planted::Counter).named("counter").out(Out::numbers));
            let count = s.add(Planted::Counter).named("count").out(Out::numbers);
            let opens = s.add(Planted::Opens).named("opens").out(Out::out);
            let view = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            // What is called now, and with `shine` late too.
            let called = |name: &str, functions: mr_core::pipeline::Output| {
                let now = s.add(Planted::Asks).named(&format!("now_{name}"));
                now.read(In::r#in, functions.clone());
                let late = s.add(Planted::AsksShining).named(&format!("late_{name}"));
                late.read(In::r#in, functions).late();
                late.read(In::numbers, count.clone());
                late.read(In::view, view);
                (now.out(Out::out), late.out(Out::out))
            };
            let over = |name: &str, number: &mr_core::pipeline::Output| {
                let over = s.add(Planted::OpensOver).named(name);
                over.read(In::numbers, number.clone());
                over
            };
            let gate = || mr_core::pipeline::Gate::default().knob("latency", 1.0);
            let number = s.add(Planted::OpensNumber).named("number");
            number.read(In::numbers, count.clone());
            let (late, gated, arrives) = (over("over_late", &count), over("over_gated", &count), over("over_arrives", &count));
            late.read(In::r#in, opens.clone()).late();
            gated.read(In::r#in, opens.clone()).gate(gate());
            arrives.read(In::r#in, s.add(Planted::Opens).named("paced").out(Out::out)).asynchronous();
            let gated = called("gated", gated.out(Out::out));
            // Asked once the gate before `over_gated` let its functions through.
            let lets = s.add(Planted::LetsGo).named("lets");
            lets.read(In::numbers, joined("first", own.out(Out::more), gated.0.clone()));
            let asked = s.add(Planted::SummedEnding).named("asked").within(there);
            asked.read(In::numbers, lets.out(Out::more));
            // Past a gate that waits for another machine, asked after.
            let other = s.add(Planted::Summed).named("other").within(beyond());
            other.read(In::numbers, lets.out(Out::more));
            let made = s.add(Planted::AsksBeside).named("made");
            made.read(In::r#in, opens.clone());
            made.read(In::numbers, other.out(Out::more));
            let through = over("through", &made.out(Out::out));
            through.read(In::r#in, opens.clone());
            let waits = over("over_waits", &count);
            waits.read(In::r#in, through.out(Out::out)).gate(gate());
            let rest = [("number", number.out(Out::out)), ("late", late.out(Out::out)), ("waits", waits.out(Out::out)), ("arrives", arrives.out(Out::out))];
            let rest = rest.map(|(name, functions)| called(name, functions));
            let all = [called("state", s.add(Planted::Opens).named("alone").out(Out::out)), gated].into_iter().chain(rest).enumerate();
            let all = all.map(|(k, (now, late))| joined(&format!("both_{k}"), now, late)).collect::<Vec<_>>();
            let all = all.into_iter().enumerate().reduce(|(_, all), (k, more)| (k, joined(&format!("all_{k}"), all, more)));
            joined("all", all.expect("some").1, asked.out(Out::more))
        }
        "first_late cpu" | "first_late gpu" => {
            let count = s.add(Planted::Counter).named("count").out(Out::numbers);
            let number = s.add(Planted::OpensNumber).named("number");
            number.read(In::numbers, count.clone());
            let now = s.add(Planted::Asks).named("now");
            now.read(In::r#in, number.out(Out::out));
            let on = s.unit(&[case.split_once(' ').expect("where").1]).named("on");
            let late = s.add(Planted::AsksShining).named("late").within(on);
            late.read(In::r#in, number.out(Out::out)).late();
            late.read(In::numbers, count);
            late.read(In::view, s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1));
            let lets = s.add(Planted::LetsGo).named("lets");
            let own = s.add(Planted::Summed).named("own");
            own.read(In::numbers, now.out(Out::out));
            lets.read(In::numbers, own.out(Out::more));
            let asked = s.add(Planted::SummedEnding).named("asked").within(there).knob("past", 2.0);
            asked.read(In::numbers, lets.out(Out::more));
            joined("all", joined("both", now.out(Out::out), late.out(Out::out)), asked.out(Out::more))
        }
        "sections" => {
            let section = |name: &str, more: Option<mr_core::pipeline::Output>| {
                let own = s.add(Planted::Counter).named(&format!("own_{name}")).out(Out::numbers);
                let kept = s.add(Planted::Summed).named(&format!("kept_{name}"));
                kept.read(In::numbers, own.clone());
                let all = joined(&format!("all_{name}"), own, kept.out(Out::more));
                more.into_iter().fold(all, |all, more| joined(&format!("more_{name}"), all, more))
            };
            let opens = s.add(Planted::Opens).named("opens");
            let counted = s.add(Planted::Ending).named("counted").within(there).out(Out::numbers);
            // Called once the machine is asked.
            let asks = s.add(Planted::AsksBeside).named("asks");
            asks.read(In::r#in, opens.out(Out::out)).gate(mr_core::pipeline::Gate::default().knob("latency", 1.0));
            asks.read(In::numbers, counted);
            let one = section("one", Some(asks.out(Out::out)));
            let two = section("two", None);
            let joins = s.add(Planted::Shining).named("joins");
            joins.read(In::numbers, one.clone());
            joins.read(In::glow, two.clone());
            joins.read(In::view, s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1));
            let beside = |name: &str, out: mr_core::pipeline::Output| {
                let beside = s.add(Planted::Passing).named(name);
                beside.read(In::numbers, out).asynchronous();
                beside.out(Out::more)
            };
            let apart = joined("apart", beside("beside_one", one), beside("beside_two", two));
            joined("both", paced(joins.out(Out::more)), apart)
        }
        "input" => {
            let seen = s.add(Planted::Seen).named("seen").within(there);
            seen.read(In::camera, s.input("camera data").named("cam").field("x", 2.0));
            paced(seen.out(Out::more))
        }
        "fed" => {
            let summed = s.add(Planted::Summed).named("summed").within(there);
            summed.read(In::numbers, s.input(&numbers("in").category_name()).named("given"));
            summed.out(Out::more)
        }
        "rays" => {
            let device = s.unit(&["gpu"]).named("device");
            let view = s.add(Planted::FarView).named("given");
            let cam = s.add(ViewCamera::PinholeCamera).named("cam").within(device);
            cam.view(view.out(Out::view));
            let probe = s.add(CameraSamples::RayProbe).named("probe").within(device);
            probe.camera(cam.camera);
            probe.view(view.out(Out::view));
            let passed = s.add(Planted::RaysEnding).named("passed").within(there);
            passed.read(In::rays, probe.rays);
            let kept = s.add(Planted::RaysKept).named("kept");
            kept.read(In::rays, passed.out(Out::rays));
            kept.out(Out::rays)
        }
        _ => panic!("no pipeline `{case}`"),
    };
    s.output(shown).named("o");
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// The counter on a unit of machine `machine`, as node instance `far`, read here with the glow of
/// another counter where the view `v` requests `shine` (off, and switchable).
fn switched(machine: &str, far: &str) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let there = s.unit(&["cpu"]).named("there").on_machine(machine);
    let counted = s.add(Planted::Counter).named(far).within(there);
    let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
    let more = s.add(Planted::Shining).named("more");
    more.read(In::numbers, counted.out(Out::numbers));
    more.read(In::glow, s.add(Planted::Counter).named("glowing").out(Out::numbers));
    more.read(In::view, v);
    s.output(more.out(Out::more)).named("o");
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// The counter, `split`, plus over the pieces on a work group of two units, `join`, all on
/// machine `machine` (`None`: this one), read by `plus` here.
fn grouped(machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let unit = |name: &str| {
        let u = s.unit(&["cpu"]).named(name);
        machine.map_or(u, |m| u.on_machine(m))
    };
    let (there, a, b) = (unit("there"), unit("a").cores(1), unit("b").cores(1));
    let all = s.work_group(&[a, b]).named("all");
    let counted = s.add(Planted::Counter).named("counted").within(there);
    let cut = s.add(generic::Split).named("cut").within(there);
    cut.whole(counted.out(Out::numbers));
    let pieces = s.add(Planted::Piecewise).named("pieces").within(all);
    pieces.read(In::numbers, cut.pieces);
    let joined = s.add(generic::Join).named("joined").within(there);
    joined.pieces(pieces.out(Out::more));
    let more = s.add(Planted::Plus).named("more");
    more.read(In::numbers, joined.whole);
    s.output(more.out(Out::more)).named("o");
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// A pipeline by name, some of its nodes on machines `far-CASE-a` and `far-CASE-b` where `far`,
/// else all on units here.
fn crossing(case: &str, far: bool) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let unit = |name: &str| {
        let u = s.unit(&["cpu"]).named(name);
        if far { u.on_machine(&format!("far-{case}-{name}")) } else { u }
    };
    let a = unit("a");
    let counted = || s.add(Planted::Counter).named("counted").out(Out::numbers);
    let plus = |name: &str| s.add(Planted::Plus).named(name);
    // What `there` gives, read here, by a node of a name.
    let read_here_as = |name: &str, out: mr_core::pipeline::Output| {
        let more = plus(name);
        more.read(In::numbers, out);
        s.output(more.out(Out::more)).named("o");
    };
    let read_here = |out: mr_core::pipeline::Output| read_here_as("more", out);
    // `out`, then the numbers of a counter there.
    let beside = |out: mr_core::pipeline::Output| {
        let both = s.add(Planted::Since).named("both");
        both.read(In::now, out);
        both.read(In::before, s.add(Planted::Counter).named("beside").within(a).out(Out::numbers));
        s.output(both.out(Out::more)).named("o");
    };
    match case {
        "value" | "late" | "gated" => {
            let there = plus("there").within(a);
            let edge = there.read(In::numbers, counted());
            match case {
                "late" => _ = edge.late(),
                "gated" => _ = edge.gate(mr_core::pipeline::Gate::default().knob("latency", 1.0)),
                _ => {}
            }
            read_here(there.out(Out::more));
        }
        // Counting there by a timer, read here at its own pace.
        "timed" => {
            let more = plus("more");
            more.read(In::numbers, s.add(Planted::Timely).named("timely").within(a).out(Out::numbers)).asynchronous();
            s.output(more.out(Out::more)).named("o");
        }
        // The same, its time an hour off.
        "timed_far_off" => {
            let more = plus("more");
            let timely = s.add(Planted::Timely).named("timely").within(a).knob("wait", 3_600_000.0);
            more.read(In::numbers, timely.out(Out::numbers)).asynchronous();
            s.output(more.out(Out::more)).named("o");
        }
        // The same, read in the caller's section, where a node runs each time.
        "timed_beside" => {
            let both = s.add(Planted::Since).named("both");
            both.read(In::now, s.add(Planted::Timely).named("timely").within(a).knob("wait", 3_600_000.0).out(Out::numbers));
            both.read(In::before, counted());
            s.output(both.out(Out::more)).named("o");
        }
        // Read there and here by nodes that cannot go on with a broken number, or that do.
        "broken" | "borne" => {
            let of = || s.add(if case == "broken" { Planted::Plus } else { Planted::Going });
            let there = of().named("there").within(a);
            there.read(In::numbers, counted());
            let more = of().named("more");
            more.read(In::numbers, there.out(Out::more));
            s.output(more.out(Out::more)).named("o");
        }
        // One output read there twice, once late: two values in one run.
        "both" => {
            let counted = counted();
            for (name, late) in [("now", false), ("before", true)] {
                let there = plus(name).within(a);
                let edge = there.read(In::numbers, counted.clone());
                if late {
                    edge.late();
                }
                s.output(there.out(Out::more)).named(name);
            }
        }
        "input" => {
            let there = s.add(Planted::Seen).named("there").within(a);
            there.read(In::camera, s.input("camera data").named("cam").field("x", 2.0));
            read_here(there.out(Out::more));
        }
        "parts" => {
            let there = s.add(Planted::Wide).named("there").within(a);
            there.read(In::pairs, s.add(Planted::Paired).named("counted").out(Out::pairs));
            read_here(there.out(Out::more));
        }
        "members" => {
            let there = s.add(Planted::Duet).named("there").within(a);
            there.read(In::duo, s.add(Planted::Dueted).named("counted").out(Out::duo));
            read_here(there.out(Out::more));
        }
        // A group read whole there: of values made here, or one of them made there too.
        "group" | "mixed" => {
            let (one, other) = (s.add(Planted::HalfA).named("one"), s.add(Planted::HalfB).named("other"));
            let one = if case == "mixed" { one.within(a) } else { one };
            let both = s.group("duo").named("both").member("a", one.out(Out::half)).member("b", other.out(Out::half));
            let there = s.add(Planted::Duet).named("there").within(a);
            there.read(In::duo, both);
            read_here(there.out(Out::more));
        }
        // A late value that starts as another input: one entering too, or one made there.
        "started" | "started_there" => {
            let now = s.add(Planted::Counter).named("now");
            let now = if case == "started_there" { now.within(a) } else { now };
            let there = s.add(Planted::Since).named("there").within(a);
            there.read(In::now, now.out(Out::numbers));
            there.read(In::before, counted()).late();
            read_here(there.out(Out::more));
        }
        // One machine's value read by two nodes of another, each an output of the pipeline.
        "between" => {
            let counted = s.add(Planted::Counter).named("counted").within(a).out(Out::numbers);
            let b = unit("b");
            for name in ["left", "right"] {
                let there = plus(name).within(b);
                there.read(In::numbers, counted.clone());
                s.output(there.out(Out::more)).named(name);
            }
        }
        "output" => {
            let counted = s.add(Planted::Counter).named("counted").within(a).out(Out::numbers);
            s.output(counted.clone()).named("counts");
            read_here(counted);
        }
        "loose" => {
            let there = s.add(Planted::Tight).named("there").within(a);
            there.read(In::loose, s.add(Planted::Loose).named("counted").out(Out::loose));
            read_here(there.out(Out::more));
        }
        // A feature requested here of a node there, off until switched.
        "requested" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            let there = s.add(Planted::Shining).named("there").within(a);
            there.read(In::numbers, counted());
            there.read(In::glow, s.add(Planted::Counter).named("glowing").out(Out::numbers));
            there.read(In::view, v);
            read_here(there.out(Out::more));
        }
        // The glow made there too, asked of it only while the feature is on.
        "asked" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            let more = s.add(Planted::Shining).named("more");
            more.read(In::numbers, s.add(Planted::Counter).named("counted").within(a).out(Out::numbers));
            more.read(In::glow, s.add(Planted::Counter).named("glowing").within(a).out(Out::numbers));
            more.read(In::view, v);
            s.output(more.out(Out::more)).named("o");
        }
        // Sums of what the feature changes, of values made here and summed there (beside a
        // counter there), or made there and summed here.
        "summed_there" | "summed_here" | "knob_kept" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            let (made, kept) = (s.add(Planted::Shining).named("made"), s.add(Planted::Summed).named("kept"));
            let (made, kept) = if case != "summed_here" { (made, kept.within(a)) } else { (made.within(a), kept) };
            made.read(In::numbers, counted());
            made.read(In::glow, s.add(Planted::Counter).named("glowing").out(Out::numbers));
            made.read(In::view, v);
            kept.read(In::numbers, made.out(Out::more));
            match case {
                "summed_here" => _ = s.output(kept.out(Out::more)).named("o"),
                _ => beside(kept.out(Out::more)),
            }
        }
        // What the feature alone leads to there: sums of an input's words, joined to a counter there
        // that is read here too (one section), or read at their own pace; or apart, a section of
        // their own, the machine's only one; or of a group whole there. `never`: none of it written.
        // `unmade`: a node that cannot be made there.
        "led" | "led_never" | "led_paced" | "led_paced_never" | "led_apart" | "led_unmade" | "led_grouped" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0);
            let v = if case.ends_with("never") { v } else { v.field("switchable.shine", 1) };
            let base = s.add(Planted::Counter).named("base");
            let base = if case == "led_apart" { base } else { base.within(a) };
            let made = s.add(Planted::Shining).named("made");
            made.read(In::numbers, base.out(Out::numbers));
            made.read(In::view, v);
            if case == "led_unmade" {
                made.read(In::glow, s.add(Planted::Unmade).named("sums").knob("made", 0).within(a).out(Out::numbers));
            } else if !case.ends_with("never") {
                let both = s.add(Planted::Since).named("both").within(a);
                let fed = s.add(Planted::Seen).named("fed");
                fed.read(In::camera, s.input("camera data").named("cam").field("x", 2.0));
                both.read(In::now, fed.out(Out::more));
                match case {
                    "led_grouped" => {
                        let half = |k: Planted| s.add(k).named(k.name()).within(a).out(Out::half);
                        let halves = s.group("duo").named("halves").member("a", half(Planted::StillA)).member("b", half(Planted::StillB));
                        let joined = s.add(Planted::Duet).named("joined").within(a);
                        joined.read(In::duo, halves);
                        let beside = s.add(Planted::Since).named("beside").within(a);
                        beside.read(In::now, base.out(Out::numbers));
                        beside.read(In::before, joined.out(Out::more));
                        both.read(In::before, beside.out(Out::more))
                    }
                    _ => both.read(In::before, base.out(Out::numbers)),
                };
                let sums = s.add(Planted::Sums).named("sums").within(a);
                sums.read(In::numbers, both.out(Out::more));
                made.read(In::glow, sums.out(Out::more));
            }
            if case.starts_with("led_paced") {
                let more = s.add(Planted::Passing).named("more");
                more.read(In::numbers, made.out(Out::more)).asynchronous();
                s.output(more.out(Out::more)).named("o");
            } else {
                read_here(made.out(Out::more));
            }
        }
        // Sums there of what the feature changes, made here in a section of its own.
        "summed_later" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            let (made, counted) = (s.add(Planted::Shining).named("made"), counted());
            made.read(In::numbers, counted.clone());
            made.read(In::glow, counted);
            made.read(In::view, v);
            let passed = s.add(Planted::Passing).named("passed");
            passed.read(In::numbers, made.out(Out::more)).asynchronous();
            let kept = s.add(Planted::Summed).named("kept").within(a);
            kept.read(In::numbers, passed.out(Out::more));
            beside(kept.out(Out::more));
        }
        // Two sections, `a` here and `b` there, or both there, each the sums of what `source` gives,
        // then how many steps of the input `k` it took; one with `shine`, `joins` reading both.
        "joined" | "joined_there" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
            let (source, k) = (plus("source"), s.input("Steps").named("k"));
            source.read(In::numbers, counted());
            let sums = |name: &str, there: bool| {
                let instance = |node: Planted, what: &str| {
                    let n = s.add(node).named(&format!("{what}_{name}"));
                    if there { n.within(a) } else { n }
                };
                let (takes, kept, piled, both) = (instance(Planted::Passing, "takes"), instance(Planted::Summed, "kept"), instance(Planted::Piles, "piled"), instance(Planted::Since, "both"));
                takes.read(In::numbers, source.out(Out::more)).asynchronous();
                kept.read(In::numbers, takes.out(Out::more));
                piled.read(In::steps, k).asynchronous();
                both.read(In::now, kept.out(Out::more));
                both.read(In::before, piled.out(Out::more));
                let seen = s.add(Planted::Passing).named(&format!("seen_{name}"));
                seen.read(In::numbers, both.out(Out::more)).asynchronous();
                s.output(seen.out(Out::more)).named(name);
                both.out(Out::more)
            };
            let joins = s.add(Planted::Shining).named("joins");
            joins.read(In::numbers, sums("a", case == "joined_there"));
            joins.read(In::glow, sums("b", true));
            joins.read(In::view, v);
            let seen = s.add(Planted::Passing).named("seen");
            seen.read(In::numbers, joins.out(Out::more)).asynchronous();
            s.output(seen.out(Out::more)).named("o");
        }
        // Steps counted twice, made here and counted there or the other way about, each count to
        // be started over; the edges between ordinary or not.
        "told_there" | "told_there_apart" | "told_here" | "told_here_apart" => {
            let there = case.starts_with("told_there");
            let telling = s.add(Planted::Telling).named("telling");
            let telling = if there { telling.within(a) } else { telling };
            let piles = |name: &str| {
                let piles = s.add(Planted::Piles).named(name);
                let piles = if there { piles } else { piles.within(a) };
                let edge = piles.read(In::steps, telling.out(Out::steps));
                if case.ends_with("apart") {
                    edge.asynchronous();
                }
                piles.out(Out::more)
            };
            let both = s.add(Planted::Since).named("both");
            both.read(In::now, piles("one"));
            both.read(In::before, piles("two"));
            s.output(both.out(Out::more)).named("o");
        }
        // Sums there of a counter here, read as it is or late.
        "entering" | "entering_late" | "started_over" => {
            let kept = s.add(Planted::Summed).named("kept").within(a);
            let edge = kept.read(In::numbers, counted());
            if case == "entering_late" {
                edge.late();
            }
            beside(kept.out(Out::more));
        }
        // Sums there of an input's words, through a node there or here.
        "knob" | "knob_through" => {
            let seen = s.add(Planted::Seen).named("seen");
            let seen = if case == "knob" { seen.within(a) } else { seen };
            seen.read(In::camera, s.input("camera data").named("cam").field("x", 2.0));
            let kept = s.add(Planted::Summed).named("kept").within(a);
            kept.read(In::numbers, seen.out(Out::more));
            beside(kept.out(Out::more));
        }
        // What is made there read at its own pace.
        "knob_paced" => {
            let more = s.add(Planted::Passing).named("more");
            let kept = s.add(Planted::Summed).named("kept").within(a);
            kept.read(In::numbers, counted());
            more.read(In::numbers, kept.out(Out::more)).asynchronous();
            s.output(more.out(Out::more)).named("o");
        }
        // A feature the reader here brings, which the node there, fed by the same view, has not.
        "brought" => {
            let v = s.input("Vec<Sight<0>>").named("v").field("glint", 1).field("precision", 12);
            let there = s.add(Planted::Dull).named("there").within(a);
            there.read(In::numbers, counted());
            there.read(In::view, v);
            let more = s.add(Planted::Glinting).named("more");
            more.read(In::lit, there.out(Out::lit));
            more.read(In::glints, s.add(Planted::Counter).named("glints").out(Out::numbers));
            more.read(In::view, v);
            s.output(more.out(Out::more)).named("o");
        }
        // A colour far above full white made here, halved there, its view asking headroom 2.
        "bright" => {
            let f = bare::found();
            let view = s.input(&f.input).named("view").field("w", 8).field("h", 4).field(f.knob, 2);
            let made = s.add(Planted::Bright).named("made");
            made.read(In::view, view);
            let there = s.add(Planted::Half).named("there").within(a);
            there.read(In::view, view);
            there.read(In::colour, made.out(Out::colour));
            s.output(there.out(Out::colour)).named("o");
        }
        // Back in the run it was made in.
        // Open functions made here called there, made there called here, made on one far machine
        // called on another; and over a late edge.
        "opens_here" | "opens_there" | "opens_across" | "opens_late" => {
            let (opens, asks) = (s.add(Planted::Opens).named("opens"), s.add(Planted::Asks).named("asks"));
            let (opens, asks) = match case {
                "opens_there" => (opens.within(a), asks),
                "opens_across" => (opens.within(a), asks.within(unit("b"))),
                _ => (opens, asks.within(a)),
            };
            let edge = asks.read(In::r#in, opens.out(Out::out));
            if case == "opens_late" {
                edge.late();
            }
            s.output(asks.out(Out::out)).named("o");
        }
        // Open functions entering or leaving a far run that is part of a producer: what is made
        // of them read at its own pace.
        "opens_here_paced" | "opens_there_paced" => {
            let (opens, asks) = (s.add(Planted::Opens).named("opens"), s.add(Planted::Asks).named("asks"));
            let (opens, asks) = if case == "opens_here_paced" { (opens, asks.within(a)) } else { (opens.within(a), asks) };
            asks.read(In::r#in, opens.out(Out::out));
            let more = s.add(Planted::Passing).named("more");
            more.read(In::numbers, asks.out(Out::out)).asynchronous();
            s.output(more.out(Out::more)).named("o");
        }
        // One node there reading another there at its own pace: two sections of one machine.
        // A node there, a function of which runs apart from its other: the numbers it shows of
        // its own, read here.
        "function_apart" => read_here(s.add(Planted::CounterShows).named("counted").within(a).out(Out::shown)),
        "apart" => {
            let there = s.add(Planted::Passing).named("there").within(a);
            there.read(In::numbers, s.add(Planted::Counter).named("counted").within(a).out(Out::numbers)).asynchronous();
            read_here(there.out(Out::more));
        }
        // A row another width each run, read late there at each place of the grid the same width
        // states: its writer here states no grid, or that one; or read so on another machine
        // than it is made on; or the width made there, the writer stating none.
        "grid_in" | "grid_in_stated" | "grid_between" | "grid_in_sized_there" => {
            let size = s.add(Planted::Counter).named("size");
            let size = if case == "grid_in_sized_there" { size.within(a) } else { size };
            let row = s.add(if matches!(case, "grid_in" | "grid_in_sized_there") { Planted::Spread } else { Planted::Rowed }).named("row");
            let row = if case == "grid_between" { row.within(unit("b")) } else { row };
            row.read(In::size, if case == "grid_in_sized_there" { counted() } else { size.out(Out::numbers) });
            let there = s.add(Planted::Cells).named("there").within(a);
            there.read(In::size, size.out(Out::numbers));
            there.read(In::numbers, row.out(Out::more)).late();
            read_here(there.out(Out::more));
        }
        // The row made there and read late here, its width made here or there.
        // Or as wide as a knob of its node there says.
        "grid_out_by_knob" => {
            let more = plus("more");
            more.read(In::numbers, s.add(Planted::Sevens).named("row").within(a).out(Out::more)).late();
            s.output(more.out(Out::more)).named("o");
        }
        // Or what is made of it there again.
        "grid_out" | "grid_out_sized_there" | "grid_out_waited_for" => {
            let size = s.add(Planted::Counter).named("size");
            let size = if case == "grid_out" { size } else { size.within(a) };
            let row = s.add(Planted::Rowed).named("row").within(a);
            row.read(In::size, size.out(Out::numbers));
            let more = plus("more");
            more.read(In::numbers, row.out(Out::more)).late();
            if case != "grid_out_waited_for" {
                s.output(more.out(Out::more)).named("o");
            } else {
                let back = s.add(Planted::Since).named("back").within(a);
                back.read(In::now, more.out(Out::more));
                back.read(In::before, size.out(Out::numbers));
                read_here_as("last", back.out(Out::more));
            }
        }
        // An edge between two nodes there, observed; and late too.
        "observed" | "observed_late" => {
            let mid = plus("mid").within(a);
            mid.read(In::numbers, counted());
            let there = plus("there").within(a);
            let edge = there.read(In::numbers, mid.out(Out::more)).observe("seen");
            if case == "observed_late" {
                edge.late();
            }
            read_here(there.out(Out::more));
        }
        // A quick node there read in every run, beside a slow one there read at its own pace.
        "paced" => {
            read_here(s.add(Planted::Counter).named("quick").within(a).out(Out::numbers));
            let lazy = s.add(Planted::Passing).named("lazy");
            lazy.read(In::numbers, s.add(Planted::Slow).named("slow").within(a).out(Out::numbers)).asynchronous();
            s.output(lazy.out(Out::more)).named("late");
        }
        // What a node there gives, read here, and what is made of it read there again: by a node
        // reading the first one too, so of its section, or by one apart from it.
        "again" | "again_late" | "again_apart" => {
            let there = plus("there").within(a);
            there.read(In::numbers, counted());
            let here = plus("here");
            here.read(In::numbers, there.out(Out::more));
            let back = if case == "again_apart" { plus("back") } else { s.add(Planted::Since).named("back") }.within(a);
            let edge = back.read(if case == "again_apart" { In::numbers } else { In::now }, here.out(Out::more));
            if case == "again_late" {
                edge.late();
            }
            if case != "again_apart" {
                back.read(In::before, there.out(Out::more));
            }
            read_here(back.out(Out::more));
        }
        _ => panic!("no pipeline `{case}`"),
    }
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// [`crossing`] `case` with its nodes on `machines` (`a`, `b`), each served by a process of its
/// own, gives in each of `runs` runs what it gives with all of them here: every output's words,
/// per run, `set` done to both before each; and names every
/// input to be given again that that names.
fn alike(case: &str, machines: &[&str], runs: u32, mut set: impl FnMut(u32, &mut CompiledPipeline)) -> Vec<Vec<(String, Vec<u32>)>> {
    let mut one = waited(&crossing(case, false)).unwrap();
    let sides: Vec<FarSide> = machines.iter().map(|m| {
        let machine = format!("far-{case}-{m}");
        let side = start_built(&machine, "k", &format!("crossing {case}"));
        far::reach(&machine, side.1, key("k"));
        side
    }).collect();
    let mut two = waited(&crossing(case, true)).unwrap_or_else(|e| panic!("{case}: {e}"));
    let next = |p: &mut CompiledPipeline| -> Vec<(String, Vec<u32>)> {
        let given = p.next_stored().unwrap_or_else(|f| panic!("{case}: {f}"));
        given.into_iter().map(|(name, words, _)| (name, words.to_vec())).collect()
    };
    let all = (1..=runs).map(|run| {
        [&mut one, &mut two].into_iter().for_each(|p| set(run, p));
        let (a, b) = (next(&mut one), next(&mut two));
        assert_eq!(a, b, "{case}, run {run}");
        // An input entering the machine may be named beside those filling what started over.
        let (a_again, b_again) = (one.restarted(), two.restarted());
        assert!(a_again.iter().all(|i| b_again.contains(i)), "{case}, run {run}: to be given again {a_again:?}, not {b_again:?}");
        a
    });
    let all = all.collect();
    drop(sides);
    all
}

/// [`compile`], every build waited for, so that what is handed takes over at once, and what is
/// read at its own pace run after each run, so that two alike give alike.
fn waited(a: &mr_core::pipeline::Assembled) -> Result<CompiledPipeline, String> {
    let options = Options { deterministic: true, ..Options::default() };
    CompiledPipeline::compile_with(&a.pipeline, &a.library, options).map_err(|e| format!("{e:?}"))
}

fn compile(a: &mr_core::pipeline::Assembled) -> Result<CompiledPipeline, String> {
    CompiledPipeline::compile_with(&a.pipeline, &a.library, Options::default()).map_err(|e| format!("{e:?}"))
}

/// Serves as the far machine named by [`CHILD`], when this test binary is run again as one.
#[test]
fn child() {
    let Ok(machine) = env::var(CHILD) else { return };
    let key = Key::from_env(KEY).unwrap();
    let built = env::var(BUILT).unwrap_or_else(|_| "counter plus".into());
    let older = env::var(OLDER).ok();
    // Held run by run to a pipeline all here: what the far side itself runs apart (functions of one
    // node) keeps the same schedule.
    let compile = if built.starts_with("crossing ") || built.starts_with("resting answer") { waited } else { compile };
    let build = move || {
        let known = |way, code| given_a_way(Some(&machine), way, Some(code));
        let mut built = match built.split_once(' ').filter(|_| !built.starts_with("rays")) {
            Some(("crossing", case)) => crossing(case, true),
            Some(("resting", case)) => resting(case, Some(&machine)),
            Some((code @ ("a" | "older"), "way")) => known(mr_core::way::<Raised>(), if code == "a" { "known" } else { code }),
            Some(("other", "way")) => known(mr_core::way::<Unraised>(), "known"),
            Some((source, reader)) => compiled(Some(&machine), source, reader),
            None if built == "grouped" => grouped(Some(&machine)),
            None if built.starts_with("rays") => {
                let settings: Vec<&str> = built.split(',').skip(1).collect();
                rays_pipeline(Some(&machine), &settings)
            }
            None => switched(&machine, "counted"),
        };
        // Built of an older source: that part's code another.
        let code = built.library.code_mut();
        code.parts.iter_mut().filter(|(p, _)| older.as_deref() == Some(p.as_str())).for_each(|(_, d)| *d = "older".into());
        Ok(built)
    };
    far::serve(None, key, build, compile).unwrap();
}

/// A far side started, serving machine `machine` with the key `key`; ended when dropped.
struct FarSide(Child, SocketAddr);

impl Drop for FarSide {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(machine: &str, key: &str) -> FarSide {
    start_built(machine, key, "counter plus")
}

/// A far side serving a pipeline of the nodes `built` names (a source, a space, a reader;
/// one word: [`switched`]).
fn start_built(machine: &str, key: &str, built: &str) -> FarSide {
    start_older(machine, key, built, None)
}

/// [`start_built`], its build differing in the code of part `older` where one is named.
fn start_older(machine: &str, key: &str, built: &str, older: Option<&str>) -> FarSide {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", mr_testing::test_name(module_path!(), "child").as_str(), "--nocapture", "--test-threads=1"]);
    command.env(CHILD, machine).env(KEY, key).env(BUILT, built).stdout(Stdio::piped());
    if let Some(older) = older {
        command.env(OLDER, older);
    }
    listening(command.spawn().unwrap())
}

/// The far side `child`, once it says where it listens.
fn listening(mut child: Child) -> FarSide {
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    // The harness may say the test's name first, on the same line.
    let said = lines.map_while(Result::ok).find_map(|l| Some(l.split_once("far machine listening on ")?.1.to_string()));
    let address = said.expect("the far side says where it listens").parse().unwrap();
    FarSide(child, address)
}

fn key(text: &str) -> Key {
    let path = mr_testing::Scratch::new("far-key").file(text);
    std::fs::write(&path, format!("{text}\n")).unwrap();
    let key = Key::from_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    key
}

fn values(p: &mut CompiledPipeline) -> Result<Vec<u32>, String> {
    Ok(p.next_stored().map_err(|f| f.to_string())?.remove(0).1.to_vec())
}

#[test]
fn a_node_on_a_far_machine_gives_what_it_gives_here_and_its_death_is_reported() {
    let here = compiled(None, "counter", "plus");
    let mut one = compile(&here).unwrap();
    let side = start("far-values", "the key of far-values");
    far::reach("far-values", side.1, key("the key of far-values"));
    let mut two = compile(&compiled(Some("far-values"), "counter", "plus")).unwrap();
    let shown = two.edges().iter().find(|e| e.edge == "counted.numbers -> more.numbers").expect("shown").clone();
    assert_eq!(shown.gates, ["far end on machine `far-values`"], "{shown:?}");
    for run in 1..=3 {
        let (a, b) = (values(&mut one).unwrap(), values(&mut two).unwrap());
        assert_eq!(a, [1000 + run, 1000 + 2 * run, 1007]);
        assert_eq!(a, b, "run {run}");
    }
    drop(side);
    let lost = values(&mut two).expect_err("the far side is gone");
    assert!(lost.contains("machine `far-values` at ") && lost.contains("the connection failed"), "{lost}");
    let lost = two.failure().and_then(|f| f.lost.as_deref().cloned()).expect("said as a machine lost");
    assert_eq!((lost.machine.as_str(), lost.fallback), ("far-values", None));
}

#[test]
fn a_far_node_reads_a_value_made_here() {
    let given = alike("value", &["a"], 3, |_, _| {});
    for (run, given) in (1..).zip(given) {
        assert_eq!(given, [("o".to_string(), vec![2000 + run, 2000 + 2 * run, 2007])]);
    }
}

#[test]
fn a_far_node_reads_a_late_value_and_one_through_a_gate() {
    let given = alike("late", &["a"], 3, |_, _| {});
    assert!(given[0][0].1.is_empty(), "no value before the first run");
    assert_eq!(given[2][0].1, [2002, 2004, 2007], "the run before's");
    alike("gated", &["a"], 2, |_, _| {});
    let given = alike("both", &["a"], 3, |_, _| {});
    assert_eq!(given[2].iter().map(|g| &g.1[..]).collect::<Vec<_>>(), [&[1003, 1006, 1007][..], &[1002, 1004, 1007]]);
}

/// The pipeline's own input node read there, set between runs: each run's value is the one set.
#[test]
fn a_far_node_reads_the_pipelines_own_input_as_it_is_set() {
    let given = alike("input", &["a"], 3, |run, p| {
        if run != 2 {
            p.set_input_field("cam", "x", f64::from(run)).unwrap();
        }
    });
    let x: Vec<u32> = given.iter().map(|g| g[0].1[0] - 1000).collect();
    assert_eq!(x, [1.0f32.to_bits(), 1.0f32.to_bits(), 3.0f32.to_bits()]);
}

#[test]
fn a_value_with_parts_and_one_of_members_enter_a_far_machine_as_held() {
    assert_eq!(alike("parts", &["a"], 2, |_, _| {})[1][0].1, [2002, 2004, 2007, 1004, 1008, 1014]);
    assert_eq!(alike("members", &["a"], 2, |_, _| {})[1][0].1, [2006, 2012, 2021]);
}

#[test]
fn a_value_of_one_far_machine_is_read_on_another_and_an_output_shows_a_far_node() {
    let given = alike("between", &["a", "b"], 3, |_, _| {});
    assert_eq!(given[2].iter().map(|g| &g.1[..]).collect::<Vec<_>>(), [&[1003, 1006, 1007][..]; 2]);
    let given = alike("output", &["a"], 2, |_, _| {});
    assert_eq!(given[1].iter().map(|g| &g.1[..]).collect::<Vec<_>>(), [&[2, 4, 7][..], &[1002, 1004, 1007]]);
}

#[test]
fn a_group_and_a_late_value_starting_as_another_enter_a_far_machine() {
    assert_eq!(alike("group", &["a"], 2, |_, _| {})[1][0].1, [2006, 2012, 2021]);
    let given = alike("started", &["a"], 2, |_, _| {});
    assert_eq!(given[0][0].1, [1001, 1002, 1007, 1001, 1002, 1007], "it starts as this run's");
}

/// That `case` is refused once, nothing connected: of kind `why` at `at`, naming each of `named`.
fn assert_refused(case: &str, why: Why, at: &str, named: &[&str]) {
    let a = crossing(case, true);
    let e = CompiledPipeline::refused(&a.pipeline, &a.library, Options::default());
    assert!(e == [(why, at)] && named.iter().all(|n| e[0].reason.contains(n)), "{case}: {why:?} at {at}, naming {named:?}: {e:?}");
}

#[test]
fn what_is_not_built_of_values_entering_a_far_machine_is_refused_by_name() {
    assert_refused("mixed", Why::NotBuilt, "one.half -> there.duo.a", &["`far-mixed-a`"]);
    assert_refused("started_there", Why::NotBuilt, "there.before", &["`there.now`", "`far-started_there-a`"]);
    assert_refused("grid_in_sized_there", Why::NotBuilt, "there.numbers", &["`there.size`", "`far-grid_in_sized_there-a`"]);
    assert_refused("grid_out_waited_for", Why::NotBuilt, "more.numbers", &["`row.more`", "`row.size`", "`far-grid_out_waited_for-a`"]);
}

/// Open functions run where their caller runs: the state they are made over crosses, once a run,
/// and the caller's side makes their nodes again. Either way and between two far machines the
/// caller gets what it gets on one machine.
#[test]
fn open_functions_cross_between_machines_as_the_state_they_are_made_over() {
    for (case, machines) in [("opens_here", &["a"][..]), ("opens_there", &["a"]), ("opens_across", &["a", "b"])] {
        let given = alike(case, machines, 3, |_, _| {});
        for (run, given) in (1..).zip(given) {
            assert_eq!(given, [("o".to_string(), vec![7 + run])], "{case}");
        }
    }
    assert_refused("opens_late", Why::NotBuilt, "opens.out -> asks.in", &["late", "to machine `far-opens_late-a`"]);
}

/// Open functions enter and leave a far run that is part of a producer, read at its own pace, as
/// they do one here.
#[test]
fn open_functions_cross_to_a_far_machine_in_a_part_read_at_its_own_pace() {
    for case in ["opens_here_paced", "opens_there_paced"] {
        let given = alike(case, &["a"], 4, |_, _| {});
        let last = &given[3][0].1;
        assert!(last.first().is_some_and(|n| *n > 1008), "{case}: a later run's arrived: {given:?}");
    }
}

/// An asynchronous edge between two nodes of one far machine hands over there what it does here.
#[test]
fn an_asynchronous_edge_between_two_sections_of_a_far_machine_hands_over_as_here() {
    let given = alike("apart", &["a"], 4, |_, _| {});
    assert!(given[3][0].1.first().is_some_and(|n| *n > 2001), "a later run's arrived: {given:?}");
}

/// A node two parts hold, a function of it running apart from its other, stands on a far machine
/// as it stands here: what the function shows of the node's own numbers is given alike, run by
/// run.
#[test]
fn a_node_two_parts_hold_stands_on_a_far_machine_as_here() {
    let given = alike("function_apart", &["a"], 4, |_, _| {});
    assert!(given[3][0].1.first().is_some_and(|n| *n > 1001), "a later run's arrived: {given:?}");
}

/// [`alike`] for a row another width each run read late: `empty` at each place of the width it
/// has now, never what it held at another.
fn emptied(case: &str, machines: &[&str], empty: u32) {
    let given = alike(case, machines, 3, |_, _| {});
    for (run, given) in (1..).zip(given) {
        assert_eq!(given[0].1, vec![empty; run], "{case}, run {run}");
    }
}

/// A grid read late that changed size since holds empty elements of the size it has now, read on
/// a far machine as read here: the size its reader states, or its writer.
#[test]
fn a_grid_changing_size_read_late_on_a_far_machine_is_emptied() {
    emptied("grid_in", &["a"], 2000);
    emptied("grid_in_stated", &["a"], 2000);
}

/// So does one written on a far machine and read late here, its size made here or there.
#[test]
fn a_grid_changing_size_written_on_a_far_machine_is_emptied_where_it_is_read_late() {
    emptied("grid_out", &["a"], 1000);
}

#[test]
fn a_grid_whose_size_is_made_on_its_far_machine_is_emptied_where_it_is_read_late() {
    emptied("grid_out_sized_there", &["a"], 1000);
    let given = alike("grid_out_by_knob", &["a"], 4, |run, p| {
        if run == 3 {
            p.set_knob("row", "width", 3.0).unwrap();
        }
    });
    assert_eq!([1, 2, 3].map(|k| &given[k][0].1[..]), [&[1007][..], &[1000; 3], &[1007; 3]]);
}

/// So does one written on one far machine and read late on another.
#[test]
fn a_grid_changing_size_between_two_far_machines_is_emptied_where_it_is_read_late() {
    emptied("grid_between", &["a", "b"], 2000);
}

/// The features and the knobs of its code a view requests here are requested of a node there as of
/// one here, set as it runs too.
#[test]
fn a_far_node_is_made_with_what_a_view_here_requests() {
    let given = alike("requested", &["a"], 3, shone);
    let first: Vec<u32> = given.iter().map(|g| g[0].1[0]).collect();
    assert_eq!(first, [2001, 2002 + 2, 2003 + 3], "with the glow from the second run on");
}

/// The feature `shine` on from the second run on, its pipeline ready.
fn shone(run: u32, p: &mut CompiledPipeline) {
    p.finish_preparing().unwrap();
    if run == 2 {
        p.set_knob("v", "shine", 1.0).unwrap();
    }
}

/// A switch here that asks another value of the far side makes nothing there start over: its
/// counter counts on.
#[test]
fn a_switch_changing_what_is_asked_of_a_far_machine_keeps_its_state() {
    let given = alike("asked", &["a"], 3, shone);
    let first: Vec<u32> = given.iter().map(|g| g[0].1[0] % 1000).collect();
    assert!(first[2] > first[1] && first[1] > 2, "counted on, with the glow: {first:?}");
}

/// What is made of something a switch makes otherwise starts over, the machine between them or
/// not, and nothing else does.
#[test]
fn a_switch_starts_over_what_is_made_of_it_across_the_machines() {
    let given = alike("summed_there", &["a"], 3, shone);
    assert_eq!(given[1][0].1[0], 1004, "the sum of the second run alone");
    assert_eq!(given[1][0].1[3], 2, "the counter beside it counts on");
    assert_eq!(alike("summed_here", &["a"], 3, shone)[1][0].1[0], 1004);
    // Made in another section: as the first value made with the feature arrives, a run later.
    let given = alike("summed_later", &["a"], 4, shone);
    assert_eq!([1, 2, 3].map(|run| given[run][0].1[0]), [2001, 2004, 2004 + 2006]);
    assert_eq!(given[2][0].1[3], 3, "the counter beside it counts on");
}

/// A switch joining two sections, one of them on a far machine or both, joins them as here: while
/// they hold other untaken changes of one input each takes each change once, and where what an
/// earlier change made otherwise had reached one alone, that one's state goes on and the other's
/// starts over.
#[test]
fn a_switch_joins_sections_holding_other_values_across_the_machines() {
    for case in ["joined", "joined_there"] {
        let machine = format!("far-{case}-a");
        let side = start_built(&machine, "k", &format!("crossing {case}"));
        far::reach(&machine, side.1, key("k"));
        let s = crossing(case, true);
        let mut p = waited(&s).unwrap_or_else(|e| panic!("{case}: {e}"));
        let element = mr_core::InputElement::of("Steps", &[]);
        let mut given = vec![];
        for run in 1..=40 {
            p.finish_preparing().unwrap();
            match run {
                8 => {
                    p.want_outputs(Some(&["a"])).unwrap();
                    p.set_input("k", &element, vec![1; 2]).unwrap();
                }
                // What `source` gives is made otherwise: 1000 more.
                12 => {
                    let mut g = s.pipeline.clone();
                    g.instances.push(mr_testing::instance_of("more", "plus"));
                    g.edges.iter_mut().filter(|e| e.to.instance == "source").for_each(|e| e.from = mr_testing::end("more.more"));
                    g.edges.push(mr_testing::link("counted.numbers", "more.numbers"));
                    p.take_pipeline(&g);
                    p.finish_builds();
                    p.took_pipeline().expect("compiled").unwrap();
                }
                20 => p.set_input("k", &element, vec![1; 3]).unwrap(),
                21 => {
                    p.set_knob("v", "shine", 1.0).unwrap();
                    p.want_outputs(None).unwrap();
                }
                32 => p.set_knob("v", "shine", 0.0).unwrap(),
                _ => {}
            }
            let of = p.next_stored().unwrap_or_else(|f| panic!("{case}, run {run}: {f}"));
            given.push(of.into_iter().map(|(name, words, _)| (name, words.to_vec())).collect::<Vec<_>>());
            assert_eq!(p.restarted(), Vec::<String>::new(), "{case}, run {run}: the steps started over");
        }
        drop(side);
        // Per run, of each section: the sum of the sevens it took, 1000 for each plus; its steps.
        let of = |name: &str| -> Vec<[u32; 2]> {
            let all = given.iter().filter_map(|g| Some(&g.iter().find(|o| o.0 == name)?.1));
            all.filter(|w| w.len() == 4).map(|w| [w[2] - 1000, w[3] - 1000]).collect()
        };
        let (a, b) = (of("a"), of("b"));
        let begins = |of: &[[u32; 2]]| of.windows(2).filter(|w| w[1][0] < w[0][0]).count();
        assert_eq!((begins(&a), begins(&b)), (1, 1), "{case}: each starts over once: {a:?}, {b:?}");
        for of in [&a, &b] {
            assert!(of.windows(2).all(|w| w[0][1] <= w[1][1]), "{case}: steps lost: {of:?}");
            let last = of.last().unwrap();
            assert_eq!((last[0] % 3007, last[1]), (0, 5), "{case}: made since alone, each step once: {of:?}");
        }
    }
}

/// A knob of a node there is set as one of a node here, shown by the next run, the node's state
/// made anew and the others' kept, the inputs filling it named; one it has not, or of no node, is
/// refused as here, the pipeline going on.
#[test]
fn a_knob_of_a_far_node_is_set_there_and_a_wrong_one_refused_by_the_far_side() {
    for case in ["knob", "knob_through"] {
        let given = alike(case, &["a"], 4, |run, p| match run {
            2 => p.set_knob("kept", "scale", 3.0).unwrap(),
            3 => {
                let said = p.set_knob("kept", "size", 3.0).expect_err("no such knob");
                assert!(said.contains("`kept` has no knob `size`"), "{said}");
                assert!(p.set_knob("nothing", "size", 3.0).is_err());
                // The system's own knob of the node: set where the node runs, its state going on.
                p.set_knob("kept", "time_limit", 50.0).unwrap();
                let said = p.set_knob("kept", "time_limit", -1.0).expect_err("no time");
                assert!(said.contains("knob `time_limit` of `kept` is a number of milliseconds"), "{said}");
                assert_eq!(p.knob_value("kept", "scale", "5"), Ok(5.0));
                assert!(p.knob_value("kept", "scale", "wide").is_err());
            }
            _ => {}
        });
        let first = |run: usize| given[run][0].1[0];
        assert_eq!(first(1), first(0).wrapping_mul(3), "{case}: started over, at the new scale");
        let last = &given[3][0].1;
        assert_eq!(last[last.len() - 3], 4, "{case}: the counter beside it counts on");
    }
}

/// So is one of a node read at its own pace.
#[test]
fn a_knob_of_a_far_node_read_at_its_own_pace_is_set_there() {
    let side = start_built("far-knob_paced-a", "k", "crossing knob_paced");
    far::reach("far-knob_paced-a", side.1, key("k"));
    let mut p = compile(&crossing("knob_paced", true)).unwrap();
    let start = std::time::Instant::now();
    let until = |p: &mut CompiledPipeline, seen: &dyn Fn(&[u32]) -> bool| loop {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "never shown");
        let v = values(p).unwrap();
        if v.first().is_some_and(|_| seen(&v)) {
            break;
        }
    };
    until(&mut p, &|_| true);
    p.set_knob("kept", "scale", 0.0).unwrap();
    until(&mut p, &|v| v == [1000, 1000, 1000]);
    let said = p.set_knob("kept", "size", 3.0).expect_err("no such knob");
    assert!(said.contains("machine `far-knob_paced-a` at ") && said.contains("`kept` has no knob `size`"), "{said}");
}

/// An edge between two nodes of one far machine is observed as one here: the value its source
/// gives. One late is refused by name.
#[test]
fn an_edge_between_two_nodes_of_a_far_machine_is_observed_as_here() {
    let given = alike("observed", &["a"], 2, |_, _| {});
    for (run, given) in (1..).zip(given) {
        let seen = given.iter().find(|g| g.0 == "seen").expect("the observation");
        assert_eq!(seen.1, [1000 + run, 1000 + 2 * run, 1007]);
    }
    assert_refused("observed_late", Why::NotBuilt, "mid.more -> there.numbers", &["`far-observed_late-a`", "late"]);
}

/// A node on a far machine starts over there as one here does, the others counting on.
#[test]
fn a_node_of_a_far_machine_starts_over_there() {
    let given = alike("started_over", &["a"], 3, |run, p| {
        if run == 3 {
            p.start_over("beside").unwrap();
        }
    });
    assert_eq!((given[1][0].1[3], given[2][0].1[3]), (2, 1), "counted to two, then started over");
    assert!(given[2][0].1[0] > given[1][0].1[0], "the sums beside it go on");
}

/// A node that keeps something is told that a reader begins over across machines too, whichever end
/// is there: that reader is given all again, the one beside it nothing twice.
#[test]
fn a_reader_begun_over_is_given_all_across_machines() {
    for case in ["told_there", "told_there_apart", "told_here", "told_here_apart"] {
        let given = alike(case, &["a"], 12, |run, p| match run {
            4 => p.start_over("one").unwrap(),
            7 => p.start_over("two").unwrap(),
            _ => {}
        });
        let counts: Vec<&[u32]> = given.iter().map(|g| &g[0].1[..]).collect();
        assert!(counts[11][0] >= 8 && counts[11][0] == counts[11][1], "{case}: {counts:?}");
    }
}

/// A knob set on a node of a far machine keeps its value as a switch here has the far side
/// compile anew.
#[test]
fn a_knob_of_a_far_node_keeps_its_value_across_a_switch() {
    let given = alike("knob_kept", &["a"], 4, |run, p| {
        p.finish_preparing().unwrap();
        match run {
            2 => p.set_knob("kept", "scale", 3.0).unwrap(),
            3 => p.set_knob("v", "shine", 1.0).unwrap(),
            _ => {}
        }
    });
    let first = |run: usize| given[run][0].1[0];
    assert!(first(2) % 3 == 0 && first(3) % 3 == 0, "at the scale set, after the switch too: {} {}", first(2), first(3));
}

/// Held by the tests serving the same machines, one at a time.
static LED: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What only an input existing with a feature leads to on a far machine is not there without it:
/// nothing here is made for it, nothing crosses for it, and the far side makes none of it; a section
/// of nothing else is asked nothing.
#[test]
fn what_a_feature_turned_off_leaves_unread_is_not_on_a_far_machine() {
    let _alone = LED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let compiled = |case: &str| {
        let machine = format!("far-{case}-a");
        let side = start_built(&machine, "k", &format!("crossing {case}"));
        far::reach(&machine, side.1, key("k"));
        let mut p = waited(&crossing(case, true)).unwrap_or_else(|e| panic!("{case}: {e}"));
        let given: Vec<Vec<u32>> = (0..3).map(|_| values(&mut p).unwrap_or_else(|e| panic!("{case}: {e}"))).collect();
        let own = |text: &str| text.replace(&machine, "far");
        let calls: Vec<String> = p.calls().iter().map(|c| own(c)).collect();
        let edges: Vec<String> = p.edges().iter().map(|e| own(&e.edge)).collect();
        (given, calls, edges)
    };
    for case in ["led", "led_paced"] {
        assert_eq!(compiled(case), compiled(&format!("{case}_never")), "{case}");
    }
    assert_eq!(compiled("led_grouped"), compiled("led_never"));
    // The node not made there would fail the far side.
    assert_eq!(compiled("led_unmade"), compiled("led_never"));
    // Its machine asked nothing, none need be there.
    let mut p = waited(&crossing("led_apart", true)).unwrap_or_else(|e| panic!("{e}"));
    assert!(!p.calls().iter().any(|c| c.starts_with("far run") || c.starts_with("fed.")), "{:?}", p.calls());
    values(&mut p).unwrap();
}

/// A switch brings such nodes back beginning as compiled, with the knobs set on them meanwhile, and
/// takes them away again, the nodes beside them going on: as here, in every run.
#[test]
fn nodes_of_a_far_machine_switched_away_come_back_as_compiled() {
    let _alone = LED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for case in ["led", "led_paced", "led_apart", "led_grouped"] {
        let given = alike(case, &["a"], 14, |run, p| {
            p.finish_preparing().unwrap();
            match run {
                3 | 9 => p.set_knob("v", "shine", 1.0).unwrap(),
                6 | 12 => p.set_knob("v", "shine", 0.0).unwrap(),
                7 => {
                    assert_eq!(p.knob_value("sums", "scale", "3"), Ok(3.0));
                    p.set_knob("sums", "scale", 3.0).unwrap();
                    assert!(p.set_knob("sums", "none", 1.0).unwrap_err().contains("no knob `none`"));
                    p.set_knob("sums", "time_limit", 9000.0).unwrap();
                    assert!(p.set_knob("sums", "time_limit", -1.0).unwrap_err().contains("milliseconds"));
                    p.start_over("sums").unwrap();
                }
                _ => {}
            }
        });
        let shown = |run: usize| given[run - 1][0].1.clone();
        assert_ne!(shown(5), shown(8), "{case}: {given:?}");
        assert_eq!(shown(11).len(), shown(5).len(), "{case}: {given:?}");
    }
}

/// Nodes of a far machine that only asynchronous edges join run apart there too: one read at its
/// own pace, a second a run, holds up no run of the rest, which reads another node there.
#[test]
fn a_far_node_read_at_its_own_pace_holds_up_no_run_of_the_rest() {
    let side = start_built("far-paced-a", "k", "crossing paced");
    far::reach("far-paced-a", side.1, key("k"));
    let mut p = compile(&crossing("paced", true)).unwrap();
    let start = std::time::Instant::now();
    let shown = |p: &mut CompiledPipeline, name: &str| {
        let given = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
        given.into_iter().find(|g| g.0 == name).expect("an output").1.to_vec()
    };
    // The two outputs are made apart, each at its pace: the quick one's fourth value.
    while shown(&mut p, "o").first().is_none_or(|n| *n < 1004) {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "never shown");
    }
    let took = start.elapsed();
    assert!(took < std::time::Duration::from_secs(2), "four runs of the quick node instance took {took:?}: they waited for the slow one");
    // The slow one's numbers arrive, at its pace.
    while shown(&mut p, "late").is_empty() {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "never shown");
    }
    drop(p);
    drop(side);
}

/// A node of a far machine asking for calls gets them, its section here run for that: asked for
/// values once, more are made than the reader has room for.
#[test]
fn a_far_node_is_called_when_it_asked_to_be() {
    let side = start_built("far-timed-a", "k", "crossing timed");
    far::reach("far-timed-a", side.1, key("k"));
    let mut p = compile(&crossing("timed", true)).unwrap();
    values(&mut p).unwrap();
    let start = std::time::Instant::now();
    while p.replaced().iter().all(|(_, n)| *n < 5) {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "it was not called: {:?}", p.replaced());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    drop(p);
    drop(side);
}

/// Its time an hour off, all there wait for it: the machine is asked for no more than the first
/// value, however quick its reader here, and again only once the node there started over.
#[test]
fn a_far_machine_all_of_which_waits_is_not_asked_for_a_reader_with_room() {
    let side = start_built("far-timed_far_off-a", "k", "crossing timed_far_off");
    far::reach("far-timed_far_off-a", side.1, key("k"));
    let mut p = compile(&crossing("timed_far_off", true)).unwrap();
    let mut asked = || {
        for _ in 0..30 {
            values(&mut p).unwrap();
            let start = std::time::Instant::now();
            while !p.settled() {
                assert!(start.elapsed() < std::time::Duration::from_secs(60), "it never rested");
                std::thread::yield_now();
            }
        }
        let taken = p.arrived();
        p.start_over("timely").unwrap();
        (taken, values(&mut p).unwrap())
    };
    let timely = |n: u64| vec![("timely".to_string(), n)];
    assert_eq!(asked(), (timely(1), vec![1001]));
    assert_eq!(asked(), (timely(2), vec![1001]));
    drop(p);
    drop(side);
}

/// Nor for a node running each time in the section it stands in: it is asked in the first run, and
/// in the one after a node there started over or a knob of it was set.
#[test]
fn a_far_machine_all_of_which_waits_is_not_asked_for_another_of_its_section() {
    let side = start_built("far-timed_beside-a", "k", "crossing timed_beside");
    far::reach("far-timed_beside-a", side.1, key("k"));
    let mut p = compile(&crossing("timed_beside", true)).unwrap();
    // The runs of ten it is asked in, and the count there in each: the far side runs as if what it
    // asked for were due in every run it is asked for.
    let mut before = vec![];
    let mut asked = |p: &mut CompiledPipeline| {
        let (mut runs, mut counts) = (vec![], vec![]);
        for run in 0..10 {
            let now = values(p).unwrap();
            assert_ne!(now[1..], before, "what runs here stood");
            before = now[1..].to_vec();
            counts.push(now[0]);
            if p.ran().iter().any(|f| f.starts_with("far run of ")) {
                runs.push(run);
            }
        }
        (runs, counts)
    };
    assert_eq!(asked(&mut p), (vec![0], vec![1; 10]));
    p.start_over("timely").unwrap();
    assert_eq!(asked(&mut p), (vec![0], vec![1; 10]));
    p.set_knob("timely", "wait", 1_800_000.0).unwrap();
    assert_eq!(asked(&mut p), (vec![0], vec![1; 10]));
    drop(p);
    drop(side);
}

/// Support is asked of an output by the input reading it: a node there that has not a feature its
/// view requests is refused no more than here where its reader brings the feature itself.
#[test]
fn a_far_node_lacking_a_feature_its_reader_here_brings_is_no_refusal() {
    let given = alike("brought", &["a"], 2, |_, _| {});
    assert_eq!(given[1][0].1, [2 + 12 + 1000 + 2, 4 + 12 + 1000 + 2, 7 + 12 + 1000 + 2]);
}

/// A colour above full white crosses to a node there and back as it was written, on both ways.
#[test]
fn a_colour_above_full_white_crosses_to_a_far_machine_and_back_as_written() {
    let given = alike("bright", &["a"], 2, |_, _| {});
    let first = [0, 1, 2].map(|k| f32::from_bits(given[1][0].1[k]));
    assert_eq!(first, [-0.5, 0.25, 2.0], "half of the colour saturated at the headroom's top, 4");
}

/// A value going there, back here and there again in one run is a gap, said so before anything
/// connects; across a run it is none.
#[test]
fn a_far_machine_running_twice_in_a_run_is_refused_and_by_a_late_edge_it_runs_once() {
    assert_refused("again", Why::NotBuilt, "here.more -> back.now", &["`far-again-a`", "mark an edge late or asynchronous"]);
    let given = alike("again_late", &["a"], 3, |_, _| {});
    assert_eq!(given[2][0].1, [3002, 3004, 3007, 2003, 2006, 2007]);
    // Two nodes there that no edge there joins run apart: the one, what is here, then the other.
    let given = alike("again_apart", &["a"], 3, |_, _| {});
    assert_eq!(given[2][0].1, [4003, 4006, 4007]);
}

#[test]
fn a_type_with_parts_crosses_holding_what_is_read_here() {
    for reader in ["narrow", "wide"] {
        let machine = format!("far-{reader}");
        let mut one = compile(&compiled(None, "paired", reader)).unwrap();
        let side = start_built(&machine, "k", &format!("paired {reader}"));
        far::reach(&machine, side.1, key("k"));
        let mut two = compile(&compiled(Some(&machine), "paired", reader)).unwrap();
        for run in 1..=2 {
            let (a, b) = (values(&mut one).unwrap(), values(&mut two));
            assert_eq!(Ok(a), b, "{reader}, run {run}");
        }
    }
}

#[test]
fn a_wrong_key_is_refused() {
    let side = start("far-key", "the right key");
    far::reach("far-key", side.1, key("a wrong key"));
    let refused = compile(&compiled(Some("far-key"), "counter", "plus")).err().expect("refused");
    assert!(refused.contains("refused the connection: the key shown is not the one it was started with"), "{refused}");
}

#[test]
fn a_type_with_no_stored_form_between_machines_is_refused_before_anything_runs() {
    assert_refused("loose", Why::TypeMismatch, "counted.loose -> there.loose", &["from this machine to machine `far-loose-a`"]);
    // No far side is started, nor reached: refused before anything connects.
    let a = compiled(Some("far-loose"), "loose", "tight");
    let e = CompiledPipeline::refused(&a.pipeline, &a.library, Options::default());
    let named = "from machine `far-loose` to this machine";
    assert!(e.iter().any(|e| *e == (Why::TypeMismatch, "counted.loose -> more.loose") && e.reason.contains(named)), "{e:?}");
}

#[test]
fn a_work_group_on_a_far_machine_runs_there() {
    let mut one = compile(&grouped(None)).unwrap();
    let side = start_built("far-group", "k", "grouped");
    far::reach("far-group", side.1, key("k"));
    let mut two = compile(&grouped(Some("far-group"))).unwrap();
    let shown = two.edges().iter().find(|e| e.edge == "joined.whole -> more.numbers").expect("shown").clone();
    assert_eq!(shown.gates, ["far end on machine `far-group`"], "{shown:?}");
    for run in 1..=3 {
        let (a, b) = (values(&mut one).unwrap(), values(&mut two));
        assert_eq!(a, [2000 + run, 2000 + 2 * run, 2007]);
        assert_eq!(Ok(a), b, "run {run}");
    }
}

/// What an input node holds, as the editor asks it, is what the compiled pipeline holds, also
/// where a work group's split and join are among its parts.
#[test]
fn an_input_holds_what_the_compiled_pipeline_holds_beside_a_work_group() {
    let s = Pipeline::default();
    let all = s.work_group(&[s.unit(&["cpu"]).cores(1).named("a"), s.unit(&["cpu"]).cores(1).named("b")]).named("all");
    let cut = s.add(generic::Split).named("cut");
    cut.whole(s.add(Planted::Counter).named("counted").out(Out::numbers));
    let pieces = s.add(Planted::Piecewise).named("pieces").within(all);
    pieces.read(In::numbers, cut.pieces);
    let joined = s.add(generic::Join).named("joined");
    joined.pieces(pieces.out(Out::more));
    let more = s.add(Planted::Runs).named("more");
    more.read(In::numbers, joined.whole);
    more.read(In::camera, s.input("camera data").named("cam"));
    s.output(more.out(Out::more)).named("o");
    let a = s.assembled(library()).unwrap_or_else(|e| panic!("{e}"));
    let p = compile(&a).unwrap();
    let held = p.input_element("cam").unwrap();
    assert!(!held.parts.is_empty(), "the camera holds no part: the test shows nothing");
    assert_eq!(&mr_parts::input_held(&a.pipeline, &a.library, "cam").unwrap().0, held);
}

/// The numbers' count this run: the far counter's (the second number less the first).
/// A far side that ended and runs again is connected to anew by whatever is compiled from then on,
/// also while a pipeline still holds the connection lost; not running, the compile is refused,
/// naming the machine.
#[test]
fn a_connection_lost_is_handed_to_no_pipeline_compiled_after() {
    let there = compiled(Some("far-again"), "counter", "plus");
    let serve = || {
        let side = start("far-again", "k");
        far::reach("far-again", side.1, key("k"));
        side
    };
    let side = serve();
    let (mut one, mut two) = (compile(&there).unwrap(), compile(&there).unwrap());
    assert_eq!((values(&mut one).unwrap()[0], values(&mut two).unwrap()[0]), (1001, 1002));
    drop(side);
    // Found by nobody yet: no run was made since.
    let refused = compile(&there).err().expect("nothing serves the machine");
    assert!(refused.contains("machine `far-again` at ") && !refused.contains("the connection failed"), "{refused}");
    let side = serve();
    assert_eq!(values(&mut compile(&there).unwrap()).unwrap()[0], 1001);
    // Found by a run of one, both holding it: one made again runs, the other's stays lost.
    let lost = values(&mut one).expect_err("its far side is gone");
    assert!(lost.contains("machine `far-again` at ") && lost.contains("the connection failed"), "{lost}");
    drop(one);
    let mut one = compile(&there).unwrap();
    assert_eq!(values(&mut one).unwrap()[0], 1001);
    values(&mut two).expect_err("its far side is gone");
    drop(side);
}

/// A connection whose pipeline over there failed, the machine answering still, is handed to no
/// pipeline compiled from then on, also while another pipeline holds it: each runs one of its own,
/// begun afresh. The one that held it fails by the same failure, no machine lost.
#[test]
fn a_far_pipeline_that_failed_is_handed_to_no_pipeline_compiled_after() {
    let there = compiled(Some("far-failed"), "failing", "plus");
    let side = start_built("far-failed", "k", "failing plus");
    far::reach("far-failed", side.1, key("k"));
    let (mut one, mut two) = (compile(&there).unwrap(), compile(&there).unwrap());
    assert_eq!((values(&mut one).unwrap()[0], values(&mut two).unwrap()[0]), (1001, 1002));
    let failed = values(&mut one).expect_err("the third number");
    assert!(failed.contains("machine `far-failed` at ") && failed.contains("planted: no third number"), "{failed}");
    assert!(one.failure().unwrap().lost.is_none(), "{failed}");
    drop(one);
    let mut one = compile(&there).unwrap();
    assert_eq!(values(&mut one).unwrap()[0], 1001);
    let failed = values(&mut two).expect_err("its far pipeline failed");
    assert!(failed.contains("planted: no third number"), "{failed}");
    // Those compiled since share the one begun since; a knob failing it is a failure too, one
    // refused is none.
    let mut three = compile(&there).unwrap();
    assert_eq!(values(&mut three).unwrap()[0], 1002);
    three.set_knob("counted", "none", 0.0).expect_err("no such knob");
    assert_eq!(values(&mut one).unwrap_err().matches("planted: no third number").count(), 1);
    let (mut one, mut two) = (compile(&there).unwrap(), compile(&there).unwrap());
    assert_eq!(values(&mut one).unwrap()[0], 1001);
    one.set_knob("counted", "none", 0.0).expect_err("no such knob");
    assert_eq!(values(&mut two).unwrap()[0], 1002);
    let failed = one.set_knob("counted", "made", 0.0).expect_err("it is not made");
    assert!(failed.contains("planted: not made"), "{failed}");
    assert_eq!(values(&mut compile(&there).unwrap()).unwrap()[0], 1001);
}

/// A pipeline stopped by a failure over there restarts there, over the connection it has: its node
/// instances there begin afresh. With the connection ended it is refused, saying so, and the
/// renderer holding it compiles it anew.
#[test]
fn a_far_pipeline_that_failed_restarts_with_the_pipeline_it_runs_for() {
    let there = || compiled(Some("far-over"), "failing", "plus");
    let side = start_built("far-over", "k", "failing plus");
    far::reach("far-over", side.1, key("k"));
    let mut r = mr_core::RendererThread::start("over", move || compile(&there()));
    for _ in 0..2 {
        let ran = r.ask(|p| [0; 3].map(|_| values(p).map(|v| v[0]))).wait().unwrap();
        assert_eq!((&ran[0], &ran[1]), (&Ok(1001), &Ok(1002)));
        assert!(ran[2].as_ref().is_err_and(|f| f.contains("planted: no third number")), "{ran:?}");
        assert_eq!(r.restart().wait().map(|r| r.compiled), Ok(None));
    }
    assert_eq!(r.ask(|p| values(p).unwrap()[0]).wait(), Ok(1001));
    drop(side);
    let refused = r.ask(|p| p.restart()).wait().unwrap().expect_err("its machine is gone");
    assert!(refused.contains("machine `far-over` at "), "{refused}");
    let side = start_built("far-over", "k", "failing plus");
    far::reach("far-over", side.1, key("k"));
    let compiled = r.restart().wait().unwrap().compiled.expect("compiled anew");
    assert!(compiled.contains("machine `far-over` at "), "{compiled}");
    assert_eq!(r.ask(|p| values(p).unwrap()[0]).wait(), Ok(1001));
    drop(side);
}

/// A pipeline handed to a pipeline's code whose far side ended and runs again is refused, naming
/// the machine: the state there is lost, which is that pipeline's failure, found by its next run.
#[test]
fn a_pipeline_handed_goes_on_with_no_far_side_begun_again() {
    let serve = || {
        let side = start_built("far-begun", "k", "switched");
        far::reach("far-begun", side.1, key("k"));
        side
    };
    let side = serve();
    let there = switched("far-begun", "counted");
    let mut p = waited(&there).unwrap();
    assert_eq!((count(&mut p), count(&mut p)), (1, 2));
    drop(side);
    let _side = serve();
    let mut g = there.pipeline.clone();
    g.inputs.iter_mut().find(|i| i.name == "v").expect("the view").fields.retain(|(k, _)| k != "switchable.shine");
    p.take_pipeline(&g);
    p.finish_builds();
    let refused = p.took_pipeline().expect("compiled").expect_err("the count there is lost");
    assert!(refused.contains("machine `far-begun` at "), "{refused}");
    let lost = values(&mut p).expect_err("its far side is gone");
    assert!(lost.contains("machine `far-begun` at ") && lost.contains("the connection failed"), "{lost}");
}

/// A machine that takes the connection and says nothing holds up the pipeline naming it alone:
/// one naming another machine compiles and runs meanwhile.
#[test]
fn a_silent_machine_holds_up_no_pipeline_that_does_not_name_it() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    far::reach("far-silent", silent.local_addr().unwrap(), key("k"));
    let side = start("far-beside", "k");
    far::reach("far-beside", side.1, key("k"));
    let held = std::thread::spawn(|| compile(&compiled(Some("far-silent"), "counter", "plus")).err());
    // Connected to, it is being waited for.
    let (connected, _) = silent.accept().unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    let beside = std::thread::spawn(move || {
        let _ = tell.send(values(&mut compile(&compiled(Some("far-beside"), "counter", "plus")).unwrap()));
    });
    let ran = told.recv_timeout(std::time::Duration::from_secs(30));
    let waits = !held.is_finished();
    // Let go before anything is held against what is expected, so that no thread is left waiting.
    drop((connected, silent));
    let refused = held.join().unwrap().expect("it never answered");
    beside.join().unwrap();
    assert_eq!(ran.expect("held up by the silent machine"), Ok(vec![1001, 1002, 1007]));
    assert!(waits, "the silent machine was not waited for");
    assert!(refused.contains("machine `far-silent` at "), "{refused}");
}

/// A machine that takes the connection and says nothing is lost once it was waited for as long as
/// is set, though the network reports nothing.
#[test]
fn a_listener_that_never_answers_is_lost_after_the_wait_set() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    far::reach("far-waited", silent.local_addr().unwrap(), key("k"));
    let a = compiled(Some("far-waited"), "counter", "plus");
    let options = Options { machine_wait: 1, ..Options::default() };
    let start = std::time::Instant::now();
    let refused = CompiledPipeline::compile_with(&a.pipeline, &a.library, options).err().expect("it never answers");
    let took = start.elapsed();
    assert!(refused[0].why == Why::Failed && refused[0].reason.contains("machine `far-waited` at ") && refused[0].reason.ends_with("did not answer within 1 s"), "{refused:?}");
    assert!((1..20).contains(&took.as_secs()), "{took:?}");
    // Naming a fallback, what was to run there runs on that.
    let a = falling_back("far-waited", "cpu");
    let mut p = CompiledPipeline::compile_with(&a.pipeline, &a.library, options).unwrap();
    assert_eq!(values(&mut p).unwrap(), [1001, 1002, 1007]);
    assert!(p.diverted()[0].contains("(did not answer within 1 s)"), "{:?}", p.diverted());
}

/// A machine that does not answer as the pipeline is compiled is run without where it names a
/// fallback: what was to run there runs on that, with a warning naming both, and gives what the
/// pipeline with it written here gives. With none, it is refused.
#[test]
fn a_machine_silent_at_compile_runs_on_its_fallback_with_a_warning() {
    // Port 1, which only the system may serve and nothing does: one opened and closed here would be
    // free for the far side of another test to take.
    let closed: std::net::SocketAddr = "127.0.0.1:1".parse().unwrap();
    far::reach("far-closed", closed, key("k"));
    let refused = compile(&compiled(Some("far-closed"), "counter", "plus")).err().expect("nothing serves the machine");
    assert!(refused.contains("machine `far-closed` at "), "{refused}");
    let mut one = compile(&compiled(None, "counter", "plus")).unwrap();
    let mut two = compile(&falling_back("far-closed", "cpu")).unwrap();
    for run in 1..=3 {
        assert_eq!(values(&mut one).unwrap(), values(&mut two).unwrap(), "run {run}");
    }
    let said = two.diverted();
    let [warning] = &said[..] else { panic!("one machine: {said:?}") };
    assert!(warning.starts_with(&format!("machine `far-closed` at {closed} does not answer (")), "{warning}");
    let rest = "): what stood on it runs on unit `spare` of this machine, started fresh; a restart tries `far-closed` again";
    assert!(warning.ends_with(rest), "{warning}");
    assert_eq!(mr_core::Status::of(&two).diverted, said);
    assert_eq!(one.diverted(), Vec::<String>::new());
}

/// [`compiled`] on far machine `machine`, its fallback a unit here living on `device`.
fn falling_back(machine: &str, device: &str) -> mr_core::pipeline::Assembled {
    let mut a = compiled(Some(machine), "counter", "plus");
    a.pipeline.topology.units.push(mr_core::UnitSpec::on("spare", &[device]));
    a.pipeline.topology.fallbacks.push(mr_core::Fallback { machine: machine.into(), unit: "spare".into(), ..Default::default() });
    a
}

/// A machine names a fallback only where every node there has code for it: one that has not is
/// refused by its name, the machine answering or not.
#[test]
fn a_node_with_no_code_for_the_fallback_is_refused_while_the_machine_answers() {
    let side = start("far-codeless", "k");
    let a = falling_back("far-codeless", "gpu");
    if CompiledPipeline::refused(&a.pipeline, &a.library, Options::default()).iter().any(|e| e.why == Why::Unreachable) {
        return eprintln!("SKIPPED: no device opens here for the fallback");
    }
    let refused = |a: &mr_core::pipeline::Assembled| {
        CompiledPipeline::refused(&a.pipeline, &a.library, Options::default())
    };
    let unanswered = refused(&a);
    assert_eq!(unanswered, [(Why::Unfit, "counted.f")]);
    assert!(["`far-codeless`", "`spare`"].iter().all(|n| unanswered[0].reason.contains(n)), "{unanswered:?}");
    far::reach("far-codeless", side.1, key("k"));
    assert_eq!(refused(&a), unanswered);
    assert!(compile(&a).err().expect("refused").contains("on its fallback unit `spare`"));
    // What is wrong of the pipeline anyway is said once.
    let mut wrong = falling_back("far-codeless", "cpu");
    assert!(refused(&wrong).is_empty(), "{:?}", refused(&wrong));
    wrong.pipeline.edges.clear();
    assert_eq!(refused(&wrong), [(Why::MissingInput, "more")]);
    drop(side);
}

/// A far side serving [`resting`] `case` as machine `machine`, reached.
fn rested(case: &str, machine: &str) -> FarSide {
    let side = start_built(machine, "k", &format!("resting {case}"));
    far::reach(machine, side.1, key("k"));
    side
}

/// What a run gives; nothing yet, where what is read at its own pace has not arrived.
fn shown(p: &mut CompiledPipeline) -> Vec<u32> {
    values(p).unwrap_or_else(|f| panic!("{f}"))
}

/// The machine lost between two runs: the next gives its values all the same. What stood on it and
/// what is made of that starts over; a counter here goes on, and what it gave last is held.
#[test]
fn a_machine_lost_between_runs_is_diverted_and_only_its_sections_start_fresh() {
    let side = rested("counter", "far-rest");
    let mut p = waited(&resting("counter", Some("far-rest"))).unwrap();
    // The counter there gives `n`, summed to `sum`; the one here `own`.
    let mut run = |n: u32, sum: u32, own: u32| {
        let given = shown(&mut p);
        let last = (own - 1).max(1);
        assert_eq!(given, [1000 + n, 1000 + 2 * n, 1007, sum, 2 * sum, 7 * n, own, 2 * own, 7, last, 2 * last, 7]);
        p.diverted()
    };
    for (n, sum) in [(1, 1), (2, 3), (3, 6)] {
        assert_eq!(run(n, sum, n), Vec::<String>::new());
    }
    drop(side);
    let said = run(1, 1, 4);
    assert!(said.len() == 1 && said[0].starts_with("machine `far-rest` at "), "{said:?}");
    assert_eq!(run(2, 3, 5), said);
}

/// The same, the machine lost while a run asks it: the run is made again, and its caller sees no
/// failure. A counter here that ran before the machine was asked is not run again: each run has its
/// next number, and holds that of the run before.
#[test]
fn a_machine_lost_in_a_run_is_diverted_and_only_its_sections_start_fresh() {
    let _side = rested("ending", "far-ending");
    let mut p = waited(&resting("ending", Some("far-ending"))).unwrap();
    for run in 1..=2 {
        assert_eq!(shown(&mut p)[..3], [1000 + run, 1000 + 2 * run, 1007]);
    }
    assert_eq!(p.diverted(), Vec::<String>::new());
    for (n, sum) in [(1, 1), (2, 3), (3, 6), (4, 10)] {
        let own = n + 2;
        assert_eq!(shown(&mut p), [1000 + n, 1000 + 2 * n, 1007, sum, 2 * sum, 7 * n, own, 2 * own, 7, own - 1, 2 * (own - 1), 7]);
    }
    assert_eq!(p.diverted().len(), 1);
}

/// What stands here goes through a run in which its machine is lost as through any other, what ran
/// before the machine was asked, what was to run after it, what took a change that arrived, and what
/// sums in another section what it is given: with a loss in the third run each gives, run by run,
/// what it gives with all of it here. Nothing is counted or summed twice, and nothing is missing.
#[test]
fn a_run_left_as_its_machine_is_lost_leaves_nothing_twice_and_nothing_out() {
    let mut wrong = vec![];
    // Each with where what is made there stands, which starts afresh.
    for (case, there) in [("beside", 10..13), ("beside_paced", 10..13), ("apart", 3..6), ("steps", 1..2)] {
        let machine = format!("far-left-{case}");
        let _side = rested(case, &machine);
        let mut here = waited(&resting(case, None)).unwrap();
        let mut far = waited(&resting(case, Some(&machine))).unwrap();
        // Each once: read at its own pace, a value may be held for a run.
        let given = |p: &mut CompiledPipeline| {
            let mut all: Vec<Vec<u32>> = (0..8).map(|_| shown(p)).filter(|v| v.len() > 3).collect();
            all.iter_mut().for_each(|v| _ = v.drain(there.clone()));
            all.dedup();
            all
        };
        let (one, two) = (given(&mut here), given(&mut far));
        let both = one.len().min(two.len());
        assert!(both > 4, "{case}: {one:?}, {two:?}");
        assert_eq!((here.diverted().len(), far.diverted().len()), (0, 1), "{case}");
        if two[..both] != one[..both] {
            wrong.push(format!("{case}: {two:?}, and all of it here {one:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A machine that answered in the run another is lost in, and reads what that one made the run
/// before, is asked again in that run and goes on with it as this side does: what it makes of
/// nothing lost gives, run by run, what it gives with all of it here; what is made of the machine
/// lost begins again in that run, with the changes of that run.
#[test]
fn a_machine_that_answered_in_a_run_left_counts_nothing_twice() {
    let given = |case: &str, machine: Option<&str>| {
        let _sides = machine.map(|m| [rested(case, m), rested(case, &format!("{m}-b"))]);
        let mut p = waited(&resting(case, machine)).unwrap();
        let all = (0..8).map(|_| shown(&mut p)).collect::<Vec<_>>();
        (all, p.diverted().len())
    };
    let of = |all: &[Vec<u32>], at: std::ops::Range<usize>| all.iter().map(|v| v[at.clone()].to_vec()).collect::<Vec<_>>();
    let ((here, _), (far, lost)) = (given("answered", None), given("answered", Some("far-answered")));
    assert_eq!(lost, 1);
    assert_eq!(of(&far, 0..5), of(&here, 0..5));
    // What a function there took that runs apart, as with neither machine lost: here it is of the
    // section that gives it the steps entering.
    let (alive, lost) = given("answering", Some("far-answering"));
    assert_eq!(lost, 0);
    assert_eq!(of(&far, 0..6), of(&alive, 0..6));
    // The steps entering, and those of the machine lost, taken the run after they were made; read
    // from the end, as the function apart gives no number before it ran.
    let begins = |all: &[Vec<u32>]| all.iter().map(|v| v[v.len() - 6..v.len() - 3].to_vec()).collect::<Vec<_>>();
    assert_eq!(begins(&here), (1..=8).map(|n| vec![n, n - 1, 2 * n - 1]).collect::<Vec<_>>());
    let again = (1..=2).chain(1..=6).map(|n| vec![n, n - 1, 2 * n - 1]).collect::<Vec<_>>();
    assert_eq!(begins(&far), again);
}

/// A run left as its machine is lost is gone on with by what runs in rounds before the machine is
/// asked, and by open functions past gates, called before it and after it, over a late edge too.
#[test]
fn rounds_and_open_functions_past_gates_go_on_with_a_run_left() {
    for (case, own) in [("gated", 3), ("rounds", 2)] {
        let machine = format!("far-left-{case}");
        let _side = rested(case, &machine);
        let mut here = waited(&resting(case, None)).unwrap();
        let mut far = waited(&resting(case, Some(&machine))).unwrap();
        let given = |p: &mut CompiledPipeline| (0..8).map(|_| shown(p)[..own].to_vec()).collect::<Vec<_>>();
        let (one, two) = (given(&mut here), given(&mut far));
        assert_eq!((here.diverted().len(), far.diverted().len()), (0, 1), "{case}");
        assert!(one.windows(2).all(|w| w[0] != w[1]), "{case}: {one:?}");
        assert_eq!(two, one, "{case}");
    }
}

/// So is it by changes a node takes by turns, as some are none for a state begun again and the rest
/// are not: begun again before the run the machine is lost in, in it, or after it, each of the two
/// states made of them takes what it takes with all of it here.
#[test]
fn changes_taken_by_turns_go_on_with_a_run_left() {
    let element = mr_core::InputElement::of("Steps", &[]);
    for over in 2..=4 {
        let machine = format!("far-left-turned-{over}");
        let _sides = [rested("turned", &machine), rested("turned", &format!("{machine}-b"))];
        let mut here = waited(&resting("turned", None)).unwrap();
        let mut far = waited(&resting("turned", Some(&machine))).unwrap();
        let given = |p: &mut CompiledPipeline| {
            let run = |n: u32| {
                if n == over {
                    p.start_over("one").unwrap();
                }
                // Whole where it is asked for so, else the change of the run.
                let whole = p.restarted().contains(&"k".to_string());
                let steps = if whole { (1..=n).sum() } else { n };
                p.set_input("k", &element, vec![1; steps as usize]).unwrap();
                shown(p)[..3].to_vec()
            };
            (1..=8).map(run).collect::<Vec<_>>()
        };
        let (one, two) = (given(&mut here), given(&mut far));
        assert_eq!((here.diverted().len(), far.diverted().len()), (0, 1), "begun again at {over}");
        assert_eq!(two, one, "begun again at {over}");
    }
}

/// So is it past gates by open functions calling others late: past one that let them through before
/// the machine was asked, called again once it is lost, and past one that had not yet; the late ones
/// are those of the run before in both, and none where their node was started over since.
#[test]
fn late_functions_past_gates_go_on_with_a_run_left() {
    for over in [None, Some(3)] {
        let machine = format!("far-left-gated-late-{}", over.unwrap_or(0));
        let _sides = [rested("gated_late", &machine), rested("gated_late", &format!("{machine}-b"))];
        let given = |machine: Option<&str>| {
            let mut p = waited(&resting("gated_late", machine)).unwrap();
            let run = |n: u32| {
                if over == Some(n) {
                    p.start_over("opens").unwrap();
                }
                shown(&mut p)[..3].to_vec()
            };
            let all = (1..=8).map(run).collect::<Vec<_>>();
            (all, p.diverted().len())
        };
        let ((here, _), (far, lost)) = (given(None), given(Some(&machine)));
        assert_eq!(lost, 1, "begun again at {over:?}");
        assert_eq!(far, here, "begun again at {over:?}");
    }
}

/// A switch still being compiled as the machine is lost comes in with the run gone on with. A late
/// edge of open functions it brings holds those of the run before where they are made of values;
/// over a state that ran on in the run left, which none kept as it was, it holds nothing yet, never
/// those of the run itself.
#[test]
fn a_late_edge_brought_into_a_run_left_never_holds_that_run() {
    let _alone = HOLDS.lock();
    let machine = "far-left-shone-late";
    let _sides = [rested("shone_late", machine), rested("shone_late", &format!("{machine}-b"))];
    let mut p = waited(&resting("shone_late", Some(machine))).unwrap();
    p.finish_preparing().unwrap();
    // Of a state, of one past a gate, of a value, of a state late, of one past a gate that had let
    // nothing through as the machine was lost, and of one arriving from another section: whether
    // what it was the run before is still there.
    let there = [false, false, true, false, true, false];
    let mut before = vec![];
    for n in 1..=8 {
        if n == 3 {
            // Compiled again for the knob, held until this run lets it go.
            *HELD.0.lock().unwrap() = true;
            p.set_knob("own", "scale", 2.0).unwrap();
            p.set_knob("v", "shine", 1.0).unwrap();
            assert!(p.switching().unwrap().waiting.is_some());
        }
        let v = shown(&mut p);
        assert_eq!(p.diverted().len(), usize::from(n >= 3), "run {n}");
        // Of each what it gives now and, once switched, late.
        let each = if n < 3 { 1 } else { 2 };
        let now: Vec<u32> = v.chunks(each).take(there.len()).map(|c| c[0]).collect();
        if n >= 3 {
            let late: Vec<u32> = v.chunks(each).take(there.len()).map(|c| c[1]).collect();
            let was = before.iter().zip(there).map(|(was, there)| if there || n > 3 { *was } else { 0 });
            assert_eq!(late, was.collect::<Vec<_>>(), "run {n}: {before:?}, then {now:?}");
            assert!(now.iter().zip(&before).all(|(now, was)| now > was), "run {n}: {before:?}, then {now:?}");
        }
        before = now;
    }
}

/// So is the first run there is: a late edge of open functions made of values alone that a switch
/// brings into it holds nothing yet, as in any first run, its caller here or on a device; from the
/// next run on it holds those of the run before.
#[test]
fn a_late_edge_brought_into_a_first_run_left_holds_nothing_yet() {
    let _alone = HOLDS.lock();
    let mut wrong = vec![];
    for on in ["cpu", "gpu"] {
        let (case, machine) = (format!("first_late {on}"), format!("far-first-late-{on}"));
        let a = resting(&case, None);
        if CompiledPipeline::refused(&a.pipeline, &a.library, Options::default()).iter().any(|e| e.why == Why::Unreachable) {
            eprintln!("SKIPPED: {on}");
            continue;
        }
        let _side = rested(&case, &machine);
        let mut p = waited(&resting(&case, Some(&machine))).unwrap_or_else(|e| panic!("{on}: {e}"));
        p.finish_preparing().unwrap();
        // Compiled again for the knob, held until this run lets it go.
        *HELD.0.lock().unwrap() = true;
        p.set_knob("own", "scale", 2.0).unwrap();
        p.set_knob("v", "shine", 1.0).unwrap();
        assert!(p.switching().unwrap().waiting.is_some());
        let given = (1..=4).map(|_| shown(&mut p)[..2].to_vec()).collect::<Vec<_>>();
        // What is still compiled beside it holds a device, which is not to close as the process ends.
        p.finish_preparing().unwrap();
        assert_eq!(p.diverted().len(), 1, "{on}");
        let now_and_late = (1..=4).map(|n| vec![7 + n, if n == 1 { 0 } else { 6 + n }]).collect::<Vec<_>>();
        if given != now_and_late {
            wrong.push(format!("{on}: {given:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// So is it by a section joined to another, or parted from one, while its run left waits to go on,
/// at once with what runs without the machine or after it: the numbers of both counters, each with
/// the sum of those so far, are what they are with all of it here.
#[test]
fn sections_joined_or_parted_go_on_with_a_run_left() {
    // Per section, each once: the number of its counter and the sum of those so far; and of `one`
    // how many runs open functions past a gate, called once the machine is asked, count.
    let given = |machine: Option<&str>, (joined, at, prepared): (bool, u32, bool)| {
        let mut p = waited(&resting("sections", machine)).unwrap();
        p.set_knob("v", "shine", f64::from(u8::from(!joined))).unwrap();
        p.finish_preparing().unwrap();
        let (mut all, mut on, mut found) = ([vec![], vec![]], vec![], false);
        for run in 1..=14 {
            if run == at {
                if prepared {
                    p.finish_preparing().unwrap();
                }
                let before = p.diverted().len();
                p.set_knob("v", "shine", f64::from(u8::from(joined))).unwrap();
                found = p.diverted().len() > before;
                p.finish_preparing().unwrap();
            }
            let v = shown(&mut p);
            // Last what each section gives, read by nodes the switch leaves as they are; before
            // that what it makes otherwise, where that is there, the feature adding one number to
            // each.
            let of = |k: usize| [v[k + 1] - v[k], v[k + 4] - v[k + 3]];
            if v.len() >= 13 {
                all[0].push([&of(v.len() - 13)[..], &[v[v.len() - 7] - 1007]].concat());
                all[1].push(of(v.len() - 6).to_vec());
            }
            if v.len() == 20 {
                on.push(v[0] - 2000 > of(0)[0]);
            }
        }
        assert_eq!(p.diverted().len(), usize::from(machine.is_some()));
        assert_eq!((on.first(), on.last()), (Some(&!joined), Some(&joined)), "never switched");
        all.iter_mut().for_each(Vec::dedup);
        (all, found)
    };
    let cases = [true, false].into_iter().flat_map(|joined| (3..=5).map(move |at| (joined, at)));
    let mut waited = [0, 0];
    for (joined, at) in cases {
        let (here, _) = given(None, (joined, at, true));
        for prepared in [false, true] {
            let machine = format!("far-left-sections-{joined}-{at}-{prepared}");
            let _side = rested("sections", &machine);
            let (far, found) = given(Some(&machine), (joined, at, prepared));
            waited[usize::from(joined)] += usize::from(found);
            for (one, two) in here.iter().zip(&far) {
                let both = one.len().min(two.len());
                assert!(both > 9, "joined {joined}, at {at}: {one:?}, {two:?}");
                assert_eq!(two[..both], one[..both], "joined {joined}, at {at}, prepared {prepared}");
            }
        }
    }
    assert!(waited.iter().all(|n| *n > 0), "no run left waited as it was switched: {waited:?}");
}

/// A pipeline's code running without its machine stays so, through an edge observed and a pipeline
/// handed, though the machine can be reached again; restarted, it runs on the machine.
#[test]
fn a_diverted_pipeline_stays_so_until_restarted() {
    let side = rested("counter", "far-stays");
    let given = || resting("counter", Some("far-stays"));
    let mut r = mr_core::RendererThread::start("stays", move || waited(&given()));
    assert_eq!(r.ask(|p| shown(p)[0]).wait(), Ok(1001));
    drop(side);
    let asked = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    asked.set_nonblocking(true).unwrap();
    far::reach("far-stays", asked.local_addr().unwrap(), key("k"));
    let stayed = r.ask(move |p| {
        assert_eq!((shown(p)[0], p.diverted().len()), (1001, 1));
        p.observe(0, Some("seen")).unwrap();
        assert_eq!((shown(p)[0], p.diverted().len()), (1002, 1));
        p.take_pipeline(&given().pipeline);
        p.finish_builds();
        p.took_pipeline().expect("compiled").unwrap();
        assert_eq!((shown(p)[0], p.diverted().len()), (1003, 1));
    });
    stayed.wait().unwrap();
    let nobody = asked.accept().expect_err("the machine was asked again");
    assert_eq!(nobody.kind(), std::io::ErrorKind::WouldBlock);
    let _side = rested("counter", "far-stays");
    assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
    assert_eq!(r.ask(|p| (shown(p)[0], p.diverted())).wait(), Ok((1001, vec![])));
}

/// A section read at its own pace, its machine lost: what is to run without it is compiled
/// beside the pipeline, whose runs go on meanwhile, each its own counter's next number.
#[test]
fn a_far_section_read_at_its_own_pace_is_diverted_and_holds_up_no_run() {
    let side = rested("slow", "far-slow");
    let mut p = compile(&resting("slow", Some("far-slow"))).unwrap();
    let start = std::time::Instant::now();
    let (mut own, mut longest) = (0, std::time::Duration::ZERO);
    let mut run = |p: &mut CompiledPipeline| {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "never shown");
        let began = std::time::Instant::now();
        let given = shown(p);
        longest = longest.max(began.elapsed());
        own += 1;
        assert_eq!(given[0], own);
        given.get(3).copied().unwrap_or(0)
    };
    // Its second number, so that one begun anew is told from it.
    while run(&mut p) < 1002 {}
    drop(side);
    while run(&mut p) != 1001 {}
    assert_eq!(p.diverted().len(), 1);
    while run(&mut p) != 1002 {}
    assert!(longest < std::time::Duration::from_secs(1), "a run took {longest:?}: it waited for the slow node instance");
}

/// All sections of a lost machine go together: one the runs themselves need, and one read at its own
/// pace.
#[test]
fn both_sections_of_a_lost_machine_are_diverted_together() {
    let side = rested("both", "far-both");
    let mut p = waited(&resting("both", Some("far-both"))).unwrap();
    while shown(&mut p).get(3) != Some(&1002) {}
    drop(side);
    let given: Vec<(u32, u32)> = (0..5).map(|_| shown(&mut p)).map(|g| (g[0], g.get(3).copied().unwrap_or(0))).collect();
    assert_eq!(p.diverted().len(), 1);
    // Nothing arrives of the slow one until its new first number does.
    assert_eq!(given, [(1, 0), (2, 1001), (3, 1002), (4, 1003), (5, 1004)]);
}

/// A part read at its own pace with a node on the lost machine and one here: the one here goes on,
/// the other starts fresh, and no number of either is seen twice.
#[test]
fn a_part_partly_on_a_lost_machine_keeps_what_runs_here() {
    partly_lost("mixed", "far-mixed", 1000);
}

/// So is one with nodes there that a feature turned off leaves out.
#[test]
fn a_part_partly_on_a_lost_machine_keeps_what_runs_here_though_a_feature_there_is_off() {
    partly_lost("mixed_led", "far-mixed_led", 2000);
}

/// [`resting`] `case`, its machine lost; the numbers of the counter here come with `more` added.
fn partly_lost(case: &str, machine: &str, more: u32) {
    let side = rested(case, machine);
    let mut p = waited(&resting(case, Some(machine))).unwrap();
    // The number of the counter here, and of the one there.
    let mut run = || {
        let given = shown(&mut p);
        given.first().map(|own| (own - more, given[3] - 1000))
    };
    let before: Vec<(u32, u32)> = (0..4).filter_map(|_| run()).collect();
    assert!(before.iter().all(|(own, there)| own == there) && before.len() > 1, "{before:?}");
    drop(side);
    let mut after: Vec<(u32, u32)> = (0..6).filter_map(|_| run()).collect();
    after.dedup();
    let fresh = after.iter().position(|&(_, there)| there == 1).unwrap_or_else(|| panic!("it never started fresh: {after:?}"));
    let (arriving, after) = after.split_at(fresh);
    let last = arriving.last().or(before.last()).unwrap().0;
    assert_eq!(after[0].0, last + 1, "{before:?}, {arriving:?}, then {after:?}");
    assert!(after.windows(2).all(|w| w[1] == (w[0].0 + 1, w[0].1 + 1)) && after.len() > 2, "{after:?}");
    assert_eq!(p.diverted().len(), 1);
}

/// Two machines lost one after the other: each is run without as it is lost, what is made of it on
/// the other starting over there, and a knob set there is held by the node standing in, set before
/// the machine was lost or after.
#[test]
fn a_second_machine_lost_is_diverted_too_and_its_knobs_stay_set() {
    let sides = ["far-two", "far-two-b"].map(|m| rested("two", m));
    let mut p = waited(&resting("two", Some("far-two"))).unwrap();
    p.set_knob("summed", "scale", 3.0).unwrap();
    let run = |p: &mut CompiledPipeline| (shown(p)[0] - 1000, p.diverted().len());
    assert_eq!([run(&mut p), run(&mut p)], [(3, 0), (9, 0)]);
    let [one, other] = sides;
    drop(one);
    assert_eq!([run(&mut p), run(&mut p)], [(3, 1), (9, 1)]);
    drop(other);
    // Asked between two runs, it is found lost before the next: the counter goes on, summed anew.
    p.start_over("summed").unwrap();
    assert_eq!([run(&mut p), run(&mut p)], [(9, 2), (21, 2)]);
    let sides = ["far-two", "far-two-b"].map(|m| rested("two", m));
    let mut p = waited(&resting("two", Some("far-two"))).unwrap();
    assert_eq!([run(&mut p), run(&mut p)], [(1, 0), (3, 0)]);
    drop(sides);
    p.set_knob("summed", "scale", 2.0).unwrap();
    assert_eq!([run(&mut p), run(&mut p)], [(2, 2), (6, 2)]);
}

/// A counter gives as the machine summing it is lost what it gives in any run, whenever that is
/// found: before a run, or in it, after the counter ran, the run is given its next number; in a run
/// the machine had answered, that run is whole and the next is as the first case. No number is ever
/// summed twice, and none left out.
#[test]
fn whenever_a_machine_is_found_lost_each_run_has_the_next_number() {
    let run = |p: &mut CompiledPipeline| (shown(p)[0] - 1000, p.diverted().len());
    let begun = |case: &str, machine: &str| {
        let sides = [machine.to_string(), format!("{machine}-b")].map(|m| rested(case, &m));
        let mut p = waited(&resting(case, Some(machine))).unwrap();
        assert_eq!([run(&mut p), run(&mut p)], [(1, 0), (3, 0)]);
        (p, sides)
    };
    // Before the third run: asked something between two runs, the machine is found lost there.
    let (mut p, [_one, other]) = begun("two", "far-before");
    drop(other);
    p.start_over("summed").unwrap();
    assert_eq!([run(&mut p), run(&mut p)], [(3, 1), (3 + 4, 1)]);
    // In it: the machine ends as it is asked for its sums.
    let (mut p, _sides) = begun("two_ending", "far-during");
    assert_eq!([run(&mut p), run(&mut p)], [(3, 1), (3 + 4, 1)]);
    // After it answered in it.
    let (mut p, [_one, other]) = begun("two_ended", "far-after");
    *TO_END.lock().unwrap() = Some(other);
    assert_eq!(run(&mut p), (1 + 2 + 3, 0));
    p.start_over("summed").unwrap();
    assert_eq!([run(&mut p), run(&mut p)], [(4, 1), (4 + 5, 1)]);
}

/// A section on a far machine whose functions are all pure stands as one here: a constant there is
/// given once, once more for a node of it started over, and the machine's loss makes it no other.
/// Where the machine ends in the one run it makes, what stands in for it makes that run.
#[test]
fn a_constant_on_a_far_machine_is_given_once_and_not_lost_with_it() {
    let arrived = |p: &CompiledPipeline| p.arrived().iter().find(|a| a.0 == "counted").map_or(0, |a| a.1);
    let ask = |p: &mut CompiledPipeline| (0..10).map(|_| shown(p)).last().unwrap();
    let side = rested("still", "far-still");
    let mut p = waited(&resting("still", Some("far-still"))).unwrap();
    assert_eq!((ask(&mut p), arrived(&p)), (vec![1001, 1002, 1007], 1));
    assert_eq!((ask(&mut p), arrived(&p)), (vec![1001, 1002, 1007], 1));
    p.start_over("counted").unwrap();
    assert_eq!((ask(&mut p), arrived(&p)), (vec![1001, 1002, 1007], 2));
    drop(side);
    assert_eq!(ask(&mut p), [1001, 1002, 1007]);
    let _side = rested("seven_ending", "far-seven");
    let mut p = waited(&resting("seven_ending", Some("far-seven"))).unwrap();
    assert_eq!((ask(&mut p), p.diverted().len()), (vec![1007], 1));
}

/// A machine found lost by being asked for a knob, or to start a node over, is run without as one
/// found by a run: what was asked is done by the node standing in, and the caller sees no failure.
#[test]
fn a_machine_found_lost_by_a_change_is_diverted_and_the_change_made() {
    for (case, change) in [("parting", "knob"), ("parting", "over"), ("parting_paced", "knob"), ("parting_paced", "over")] {
        let machine = format!("far-{case}-{change}");
        let _side = rested(case, &machine);
        let mut p = waited(&resting(case, Some(&machine))).unwrap();
        (0..3).for_each(|_| drop(shown(&mut p)));
        assert_eq!(p.diverted(), Vec::<String>::new(), "{case}, {change}");
        let (changed, scale) = match change {
            "knob" => (p.set_knob("summed", "scale", 2.0), 2),
            _ => (p.start_over("summed"), 1),
        };
        assert_eq!(changed, Ok(()), "{case}, {change}");
        assert_eq!(p.diverted().len(), 1, "{case}, {change}");
        // Summed anew by the node here, of the counter's next numbers. Read at its own pace, the
        // first run after may have nothing of it yet.
        let given: Vec<u32> = (0..4).filter_map(|_| shown(&mut p).first().copied()).collect();
        let sums = |more: u32| (4..8).scan(0, move |sum, n| { *sum += scale * n; Some(*sum + more) }).collect::<Vec<u32>>();
        match case {
            "parting" => assert_eq!(given, sums(0), "{change}"),
            _ => assert!(sums(1000).starts_with(&given[given.len() - 3..]), "{change}: {given:?}, not {:?}", sums(1000)),
        }
    }
}

/// A machine found lost as it is told of an edge observed, or of a pipeline handed, is run without
/// as well: the edge is observed, the pipeline runs, and the caller sees no failure.
#[test]
fn a_machine_found_lost_as_it_is_told_is_diverted_and_the_change_made() {
    let _pairs = rested("parting_pairs", "far-told-pairs");
    let g = resting("parting_pairs", Some("far-told-pairs"));
    let mut p = waited(&g).unwrap();
    (0..2).for_each(|_| drop(shown(&mut p)));
    assert_eq!(p.diverted(), Vec::<String>::new());
    let edge = g.pipeline.edges.iter().position(|e| e.from.instance == "made").expect("the pairs' edge");
    assert_eq!(p.observe(edge, Some("seen")), Ok(()));
    assert_eq!(p.diverted().len(), 1);
    assert_eq!(p.next_values().unwrap()[0].words[..], [1001, 1002, 1007, 2, 4, 14]);
    let _side = rested("parting", "far-told-handed");
    let g = resting("parting", Some("far-told-handed"));
    let mut p = waited(&g).unwrap();
    (0..2).for_each(|_| drop(shown(&mut p)));
    assert_eq!(p.diverted(), Vec::<String>::new());
    let mut other = g.pipeline.clone();
    other.instances.iter_mut().find(|n| n.id == "own").expect("the counter").node = "still".into();
    p.take_pipeline(&other);
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!(p.diverted().len(), 1);
    assert_eq!([shown(&mut p)[0], shown(&mut p)[0]], [1, 2]);
}

/// Where what is to run without the machine cannot be made after all, the loss is the pipeline's
/// failure, as where the machine names no fallback, and says why.
#[test]
fn a_machine_lost_whose_fallback_fails_is_a_failure_saying_both() {
    let side = rested("elsewhere", "far-elsewhere");
    let mut p = waited(&resting("elsewhere", Some("far-elsewhere"))).unwrap();
    assert_eq!(shown(&mut p)[0], 1001);
    drop(side);
    let failed = values(&mut p).expect_err("its counter is made only there");
    for said in ["machine `far-elsewhere` at ", "cannot run on its fallback, unit `spare`: ", "made only on a far machine"] {
        assert!(failed.contains(said), "{failed}");
    }
    assert_eq!(values(&mut p), Err(failed));
    assert_eq!(p.diverted(), Vec::<String>::new());
}

/// What the caller set at an input that only the lost machine read is given to the nodes standing in.
#[test]
fn an_input_set_before_a_machine_was_lost_is_held_by_what_stands_in() {
    let side = rested("input", "far-input");
    let mut one = waited(&resting("input", None)).unwrap();
    let mut two = waited(&resting("input", Some("far-input"))).unwrap();
    // By its fourth run what was set has arrived.
    let settled = |p: &mut CompiledPipeline| (0..4).fold(vec![], |_, _| shown(p));
    let first = settled(&mut one);
    assert_eq!(settled(&mut two), first);
    for p in [&mut one, &mut two] {
        p.set_input_field("cam", "x", 5.0).unwrap();
    }
    let set = settled(&mut one);
    assert_eq!(settled(&mut two), set);
    assert_ne!(set, first);
    drop(side);
    assert_eq!(settled(&mut two), set);
    assert_eq!(two.diverted().len(), 1);
}

/// A machine lost once a run was fed, its own nodes on it: that run gives its values, made of what it
/// was fed, whichever way its feed came, and of nothing given in runs before it; the inputs filling
/// what began again are named after it, once, for the next run. Lost before a run is fed, they are
/// named as it is, and the machine is run without from the start of the feed.
#[test]
fn a_machine_lost_once_a_run_was_fed_gives_that_run_of_all_it_was_fed() {
    let element = mr_core::InputElement::of(&numbers("in").category_name(), &[]);
    for asked in [false, true] {
        let side = rested("fed", "far-fed");
        let mut p = waited(&resting("fed", Some("far-fed"))).unwrap();
        let feed = |p: &mut CompiledPipeline, n: u32| p.set_input("given", &element, vec![n, 2 * n]).unwrap();
        for (n, sum) in [(1, 1), (2, 3)] {
            feed(&mut p, n);
            assert_eq!(shown(&mut p), [sum, 2 * sum]);
        }
        if asked {
            assert_eq!(p.restarted(), Vec::<String>::new());
        }
        feed(&mut p, 5);
        drop(side);
        assert_eq!((shown(&mut p), p.diverted().len()), (vec![5, 10], 1), "asked {asked}");
        assert_eq!(p.restarted(), ["given"], "asked {asked}");
        feed(&mut p, 7);
        assert_eq!(shown(&mut p), [12, 24], "asked {asked}");
        assert_eq!(p.restarted(), Vec::<String>::new());
    }
    let side = rested("fed", "far-fed");
    let mut p = waited(&resting("fed", Some("far-fed"))).unwrap();
    p.set_input("given", &element, vec![1]).unwrap();
    assert_eq!(shown(&mut p), [1]);
    drop(side);
    assert_eq!((p.restarted(), p.diverted().len()), (vec!["given".to_string()], 1));
    p.set_input("given", &element, vec![4]).unwrap();
    assert_eq!(shown(&mut p), [4]);
}

/// Nodes on a device here, run before the machine lost in the same run is asked: the run made
/// again gives what it gives with all of it here, each run's own view.
#[test]
fn a_run_made_again_after_nodes_on_a_device_gives_what_it_gives_here() {
    let here = resting("rays", None);
    let mut one = match CompiledPipeline::compile_with(&here.pipeline, &here.library, Options::default()) {
        Ok(p) => p,
        Err(e) if mr_core::compile::unreachable(&e) => return eprintln!("no device here: {e:?}"),
        Err(e) => panic!("{e:?}"),
    };
    let _side = rested("rays", "far-rays-ending");
    let mut two = compile(&resting("rays", Some("far-rays-ending"))).unwrap();
    let mut seen = vec![];
    for run in 1..=5 {
        for p in [&mut one, &mut two] {
            p.set_knob("given", "x", f64::from(run)).unwrap();
        }
        let given = shown(&mut one);
        assert_eq!(shown(&mut two), given, "run {run}");
        assert_eq!(two.diverted().len(), usize::from(run >= 3), "run {run}");
        assert!(!seen.contains(&given), "run {run} shows another's view");
        seen.push(given);
    }
}

fn count(p: &mut CompiledPipeline) -> u32 {
    let v = values(p).unwrap();
    v[1] - v[0]
}

#[test]
fn a_session_outlives_a_switch_and_an_edit_here_and_an_edit_there_is_refused() {
    let side = start_built("far-switch", "k", "switched");
    far::reach("far-switch", side.1, key("k"));
    let mut p = compile(&switched("far-switch", "counted")).unwrap();
    assert_eq!(count(&mut p), 1);
    // A switch: the combination beside it is compiled, and the far counter counts on.
    p.finish_preparing().unwrap();
    assert_eq!(p.switching().unwrap().refused, Vec::<(Vec<bool>, String)>::new());
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().present, vec![true]);
    assert_eq!(count(&mut p), 2);
    // An edit here (the view's request) compiled anew: the far counter counts on.
    let mut edited = switched("far-switch", "counted");
    let v = edited.pipeline.inputs.iter_mut().find(|i| i.name == "v").expect("the view");
    v.fields.retain(|(k, _)| k != "switchable.shine");
    let mut q = compile(&edited).unwrap();
    assert_eq!(count(&mut q), 3);
    drop(p);
    assert_eq!(count(&mut q), 4);
    // An edit of what runs there: refused, naming the machine and what differs.
    let refused = compile(&switched("far-switch", "tallied")).err().expect("refused");
    assert!(refused.contains("machine `far-switch`") && refused.contains("tallied") && refused.contains("counted"), "{refused}");
}

/// A pipeline handed to a running pipeline's code that differs here alone takes over, the far
/// counter counting on; one running something else on the far machine is refused, naming the
/// machine, and the pipeline runs on, the far counter with it.
#[test]
fn a_pipeline_handed_with_something_else_on_a_far_machine_is_refused() {
    let side = start_built("far-handed", "k", "switched");
    far::reach("far-handed", side.1, key("k"));
    let present = switched("far-handed", "counted");
    let options = Options::default();
    let mut p = CompiledPipeline::compile_with(&present.pipeline, &present.library, options).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(count(&mut p), 1);
    let mut hand = |far: &str, shine: &str| {
        let mut g = switched("far-handed", far).pipeline;
        g.inputs.iter_mut().find(|i| i.name == "v").expect("the view").fields.retain(|(k, _)| k != shine);
        p.take_pipeline(&g);
        p.finish_builds();
        let took = p.took_pipeline().expect("compiled");
        (took, count(&mut p))
    };
    assert_eq!(hand("counted", "switchable.shine"), (Ok(()), 2));
    let (refused, counted) = hand("tallied", "");
    let refused = refused.expect_err("something else there");
    assert!(refused.contains("something else on far machine `far-handed`"), "{refused}");
    assert_eq!(counted, 3);
}

/// A pipeline handed that changes only how a value enters a far machine takes over: what is made
/// of it there starts over, as here, and the counter beside it counts on.
#[test]
fn a_pipeline_handed_reading_a_value_late_there_starts_over_what_is_made_of_it() {
    let late = |far: bool| {
        let mut g = crossing("entering_late", far).pipeline;
        // On the machine of the one running.
        g.topology.units.iter_mut().filter(|_| far).for_each(|u| u.machine = mr_core::Machine::Far("far-entering-a".into()));
        g
    };
    let mut runs = [false, true].into_iter();
    let given = std::cell::RefCell::new(vec![]);
    alike("entering", &["a"], 4, |run, p| {
        if run == 3 {
            p.take_pipeline(&late(runs.next().expect("two pipelines")));
            p.finish_builds();
            given.borrow_mut().push(p.took_pipeline().expect("compiled"));
        }
    });
    assert_eq!(given.into_inner(), [Ok(()), Ok(())]);
}

/// What the views ask of the system is asked of the far side too, as it is when first
/// asked and as it is set while running: a counter said pure counts there in every run while
/// skipping what did not change is off, once more when it is on again, and then no more.
#[test]
fn a_far_side_follows_what_is_asked_of_the_system() {
    const SKIP: &str = mr_core::compile::SKIP_UNCHANGED.name;
    let side = start_built("far-asked", "k", "still plus");
    far::reach("far-asked", side.1, key("k"));
    let mut p = compile(&compiled(Some("far-asked"), "still", "plus")).unwrap();
    let mut counts = |set: Option<f64>| {
        set.iter().for_each(|&v| p.set_knob("asks", SKIP, v).unwrap());
        [count(&mut p), count(&mut p), count(&mut p)]
    };
    assert_eq!(counts(None), [1, 1, 1]);
    assert_eq!(counts(Some(0.0)), [2, 3, 4]);
    assert_eq!(counts(Some(1.0)), [5, 5, 5]);
}

// ---- A type of changes across a far crossing.

/// What a far side started by the test of changes serves: the machine its pipeline names.
const CHANGES_CHILD: &str = "MR_FAR_CHANGES_CHILD";

/// A planted list of steps, a type of changes.
pub struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Steps(w.to_vec())) as mr_core::Value;
    Port::of::<Steps>(name).stored(Stored::new(1, up, down)).changes(mr_core::end_to_end)
}

/// Gives `[n]` in its nth run.
#[derive(Default)]
struct Stepper(u32);

impl DynInstance for Stepper {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.write(Out::steps, Steps(vec![self.0]));
    }
}

/// Hands on the steps it takes.
struct Passed;

impl DynInstance for Passed {
    fn call(&mut self, _: usize, io: &mut Io) {
        let took = io.read::<Steps>(In::steps).0.clone();
        io.write(Out::passed, Steps(took));
    }
}

/// The library with the planted `stepper` and `passed`.
fn changes_library() -> Library {
    let mut lib = mr_parts::library();
    let f = |reads, pure| FnDecl { reads, writes: vec![Write::Output { port: 0, how: mr_core::Out::One }], pure, apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) };
    let stepper = Node {
        outputs: vec![steps("steps")],
        functions: vec![f(vec![], false)],
        doc: "A step each run.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Stepper::default())))
    };
    let passed = Node {
        inputs: vec![steps("steps")],
        outputs: vec![steps("passed")],
        functions: vec![f(vec![In::steps.read(Access::AtAny)], true)],
        doc: "The steps it takes.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Passed)))
    };
    lib.nodes_mut().extend([
        (Planted::Stepper.name(), mr_core::node_maker(move || stepper.clone())),
        (Planted::Passed.name(), mr_core::node_maker(move || passed.clone())),
    ]);
    derived(lib, &["stepper", "passed"])
}

/// `stepper` on a unit of machine `machine` (`None`: this one), read here asynchronously by
/// `passed`, four values let wait; `entering`, `stepper` here and `passed` there.
fn changes_pipeline(machine: Option<&str>, entering: bool) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        there = there.on_machine(m);
    }
    let (mut stepper, mut passed) = (s.add(Planted::Stepper).named("stepper"), s.add(Planted::Passed).named("passed"));
    match entering {
        true => passed = passed.within(there),
        false => stepper = stepper.within(there),
    }
    passed.read(In::steps, stepper.out(Out::steps)).asynchronous().knob("waiting", 4.0);
    s.output(passed.out(Out::passed)).named("o");
    s.assembled(changes_library()).unwrap_or_else(|e| panic!("{e}"))
}

/// Serves as the far machine named by [`CHANGES_CHILD`], when this test binary is run again as
/// one.
#[test]
fn changes_child() {
    let Ok(machine) = env::var(CHANGES_CHILD) else { return };
    let key = Key::from_env(KEY).unwrap();
    far::serve(None, key, move || Ok(changes_pipeline(Some(&machine), env::var(BUILT).is_ok())), compile).unwrap();
}

/// The pipeline of [`changes_pipeline`], its far side served by a process of its own.
fn changes_served(machine: &str, entering: bool) -> (CompiledPipeline, FarSide) {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", mr_testing::test_name(module_path!(), "changes_child").as_str(), "--nocapture", "--test-threads=1"]);
    command.env(CHANGES_CHILD, machine).env(KEY, "k").stdout(Stdio::piped());
    if entering {
        command.env(BUILT, "entering");
    }
    let side = listening(command.spawn().unwrap());
    far::reach(machine, side.1, key("k"));
    (compile(&changes_pipeline(Some(machine), entering)).unwrap(), side)
}

#[test]
fn a_type_of_changes_crosses_to_a_slower_reader_every_value_once_in_order() {
    // Out of a far machine, and into one.
    for (machine, entering) in [("far-changes", false), ("far-changes-in", true)] {
        let (mut p, side) = changes_served(machine, entering);
        // A reader slower than its source: each run takes what waits, every value once, in order.
        let (mut all, mut most) = (vec![], 0);
        let start = std::time::Instant::now();
        while all.len() < 12 {
            assert!(start.elapsed() < std::time::Duration::from_secs(30), "values stopped arriving: {all:?}");
            let took = values(&mut p).unwrap();
            most = most.max(took.len());
            all.extend(took);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(all.iter().copied().eq(1..=all.len() as u32), "{machine}: {all:?}");
        assert!(most > 1, "{machine}: no run took more than one: {all:?}");
        drop(side);
    }
}

#[test]
fn the_build_derives_what_each_node_of_the_library_runs() {
    let lib = mr_parts::library();
    let code = lib.code();
    assert_eq!(code.always, ["mr-core"]);
    assert!(code.digest("mr-core").is_some_and(|d| d.len() == 32), "{:?}", code.digest("mr-core"));
    for (name, _) in lib.nodes() {
        let runs = code.runs(name).unwrap_or_else(|| panic!("{name}: no code derived"));
        // Its own code, wherever it lies, of one file or a directory: named by the node, as the JSON
        // beside it, by which the build finds it.
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(&runs[0]);
        let own = Some(at.with_extension("rs")).filter(|f| f.is_file()).unwrap_or_else(|| at.join("mod.rs"));
        let stated = own.is_file() && at.with_extension("json").is_file();
        assert!(runs[0].rsplit('/').next() == Some(name) && stated, "{name}: {runs:?}");
        assert!(runs.iter().all(|p| code.digest(p).is_some()), "{name}: {runs:?}");
    }
    // A technique whose node is a generator's technique runs the generator's own code.
    let own = &code.runs("dda_query").unwrap()[0];
    assert!(code.runs("dda").unwrap().contains(own), "{:?}", code.runs("dda"));
}

#[test]
fn a_far_side_running_other_code_is_refused_naming_the_part_that_differs() {
    let code = library().code().clone();
    // A part no node on the far machine runs: no refusal of its own.
    let used: Vec<&str> = ["counter", "piecewise"].iter().flat_map(|c| code.runs(c).unwrap().iter().map(String::as_str)).collect();
    let unused = code.parts.iter().map(|(p, _)| p.as_str()).find(|p| !used.contains(p)).expect("a part not run there");
    for (k, older) in ["tests/far.rs counter", "tests/far.rs", "mr-core", "tests/far.rs plus", unused].into_iter().enumerate() {
        let machine = format!("far-older-{k}");
        let side = start_older(&machine, "k", "grouped", Some(older));
        far::reach(&machine, side.1, key("k"));
        match compile(&grouped(Some(&machine))) {
            Ok(mut two) if !used.contains(&older) => {
                let mut one = compile(&grouped(None)).unwrap();
                let (a, b) = (values(&mut one).unwrap(), values(&mut two));
                assert_eq!(Ok(a), b, "{older}");
            }
            Ok(_) => panic!("{older}: a far side of other code is not refused"),
            Err(refused) => {
                assert!(used.contains(&older), "{older}: refused for a part not run there: {refused}");
                let said = format!("it has `the code of {older} is older` where this pipeline has `the code of {older} is ");
                assert!(refused.contains(&format!("machine `{machine}`")) && refused.contains(&said), "{refused}");
            }
        }
    }
}

#[test]
fn an_edge_of_a_type_of_members_leaving_a_far_machine_crosses_member_by_member() {
    let mut one = compile(&compiled(None, "dueted", "duet")).unwrap();
    let side = start_built("far-duo", "k", "dueted duet");
    far::reach("far-duo", side.1, key("k"));
    let mut two = compile(&compiled(Some("far-duo"), "dueted", "duet")).unwrap();
    for run in 1..=3 {
        let (a, b) = (values(&mut one).unwrap(), values(&mut two));
        assert_eq!(a, [1000 + 3 * run, 1000 + 6 * run, 1021]);
        assert_eq!(Ok(a), b, "run {run}");
    }
}

/// The source of a renderer with a node of its own on a far machine.
fn far_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources/far_own.rs")
}

/// The pipeline of the host of `source` serving as a far machine, with the key `key`.
fn start_hosted(source: &Path, key: &str) -> FarSide {
    let host = mr_parts::host::build(source).unwrap_or_else(|d| panic!("{d:?}"));
    let mut command = mr_parts::host::far_side(&host, &Options::default());
    listening(command.env(mr_parts::host::FAR_KEY, key).spawn().unwrap())
}

/// The renderer of [`far_source`] as built here, its own node running what its host's
/// build derives of that source.
fn hosted_here() -> mr_core::pipeline::Assembled {
    let mut a = mr_parts::assembled(mr_core::pipeline::build::<far_own::Renderer>).unwrap();
    mr_parts::host::derived(&far_source()).put(&mut a);
    a
}

#[test]
fn a_far_side_built_from_source_states_its_own_node_s_code_and_its_features() {
    let derived = mr_parts::host::derived(&far_source());
    assert_eq!((derived.part.as_str(), derived.digest.len()), ("source/far_own.rs", 32), "{derived:?}");
    assert!(derived.runs.iter().any(|p| p == "edges/camera_data") && derived.runs.contains(&"mr-core".to_string()), "{derived:?}");
    assert_eq!(mr_parts::library().code().features, [""; 0], "the features this test's library is built with");
    let machine = far_own::MACHINE;
    // The host's worker reports the way the source gives its nodes, as it is given here.
    {
        let (here, there) = (hosted_here(), mr_parts::host::reported(&far_source()).unwrap());
        assert_eq!(there, mr_core::worker::Reported::of(&here));
        let lib = mr_parts::host::library(&there);
        let knobs = |g, lib| mr_core::split::node_of(g, lib, "read").unwrap().knobs;
        assert_eq!(knobs(&there.pipeline, &lib), knobs(&here.pipeline, &here.library));
        assert!(knobs(&there.pipeline, &lib)[0].modes.iter().any(|m| m.name == "backwards"));
    }
    // The same source: what it runs there is what runs here.
    {
        let side = start_hosted(&far_source(), "k");
        far::reach(machine, side.1, key("k"));
        let mut p = compile(&hosted_here()).unwrap_or_else(|e| panic!("{e}"));
        let given = p.next_stored().map_err(|f| f.to_string()).unwrap().remove(0).1.to_vec();
        assert!(given.starts_with(&far_own::GIVEN.words()), "{given:?}");
    }
    // Here, a library of other features.
    {
        let side = start_hosted(&far_source(), "k");
        far::reach(machine, side.1, key("k"));
        let mut a = hosted_here();
        a.library.code_mut().features.push("another".into());
        let refused = compile(&a).err().expect("a far side of other features is refused");
        let said = "it has `the library is built with the features none` where this pipeline has `the library is built with the features another`";
        assert!(refused.contains(&format!("machine `{machine}`")) && refused.contains(said), "{refused}");
    }
    // There, a changed copy of the source: its own node runs other code.
    let changed = mr_testing::Scratch::new("far-hosted").file("far_own.rs");
    let text = std::fs::read_to_string(far_source()).unwrap().replace("eye: [1.0, 2.0, 3.0]", "eye: [1.0, 2.0, 3.5]");
    std::fs::write(&changed, &text).unwrap();
    let side = start_hosted(&changed, "k");
    far::reach(machine, side.1, key("k"));
    let refused = compile(&hosted_here()).err().expect("a far side of a changed source is refused");
    let said = "it has `the code of source/far_own.rs is ";
    assert!(refused.contains(&format!("machine `{machine}`")) && refused.contains(said), "{refused}");
    assert!(refused.contains(&format!("where this pipeline has `the code of source/far_own.rs is {}`", mr_parts::host::derived(&far_source()).digest)), "{refused}");
}

/// A number, the same declaration whatever it is.
struct Given(u32);

impl DynInstance for Given {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::numbers, Arc::new(vec![self.0]) as Numbers);
    }
}

/// The hosted source's node, the eye's place a knob: at its default, the same view.
fn far_view() -> Node {
    let x = mr_core::KnobDecl { name: "x", default: Some(1.0), doc: "where the eye stands", ..Default::default() };
    Node { knobs: vec![x], new: mr_core::instance_maker(|k| Box::new(ViewFrom(k.get("x") as f32))), ..far_own::given() }
}

struct ViewFrom(f32);

impl DynInstance for ViewFrom {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut view = far_own::GIVEN;
        view.eye[0] = self.0;
        io.write(Out::view, view);
    }
}

/// The pipeline's own node giving `n` on machine `machine`, read by `plus` here: made in
/// this process, so its code is not known.
fn own_on(machine: &str, n: u32) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let there = s.unit(&["cpu"]).named("there").on_machine(machine);
    let made = move || Node {
        outputs: vec![numbers("numbers")],
        functions: vec![FnDecl { writes: vec![Out::numbers.write(mr_core::Out::One)], apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) }],
        doc: "A number.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Given(n))))
    };
    let given = s.own_instance("my_number", made).named("given").within(there);
    let more = s.add(Planted::Plus).named("more");
    more.read(In::numbers, given.out(Out::numbers));
    s.output(more.out(Out::more)).named("o");
    s.assembled(library()).unwrap_or_else(|e| panic!("{e}"))
}

/// A node made in this process, its code not known, is refused from standing on a far
/// machine by name, before anything runs, by the caller and by the far side alike, saying how it
/// can stand there. (Before, a far side giving 8 where this pipeline's own gives 7 was accepted,
/// and its value arrived.)
#[test]
fn a_node_whose_code_is_not_known_stands_on_no_far_machine() {
    let said = "on machine `far-unknown` it runs `my_number`, whose code the build did not derive";
    let how = "its pipeline built from source through the host, or the node shipped in the library";
    let refused = compile(&own_on("far-unknown", 7)).err().expect("refused here");
    assert!(refused.contains("given") && refused.contains(said) && refused.contains(how), "{refused}");
    let serving = far::serve(None, key("k"), || Ok(own_on("far-unknown", 8)), compile);
    let refused = serving.expect_err("the far side refuses to serve it");
    assert!(refused.starts_with("given: ") && refused.contains(said) && refused.contains(how), "{refused}");
}

/// Numbers, one added to each; and under the same name none, with a knob of its own.
struct Raised;
struct Unraised;

impl mr_core::Way for Raised {
    const NAME: &'static str = "raised";
    type Value = Numbers;
    fn write(v: &Numbers, _: &mr_core::Knobs) -> Vec<u8> {
        v.iter().flat_map(|n| n.wrapping_add(1).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], _: &mr_core::Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b).wrapping_sub(1)).collect()))
    }
}

impl mr_core::Way for Unraised {
    const NAME: &'static str = "raised";
    const KNOBS: &'static [mr_core::KnobDecl] = &[mr_core::KnobDecl { name: "sum", default: Some(0.0), doc: "nothing", ..mr_core::KnobDecl::NONE }];
    type Value = Numbers;
    fn write(v: &Numbers, _: &mr_core::Knobs) -> Vec<u8> {
        v.iter().flat_map(|n| n.to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], _: &mr_core::Knobs) -> Result<Numbers, String> {
        Ok(Arc::new(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect()))
    }
}

/// A count written as a raw stream on machine `machine` (`None`: here) by the way `there`, and read
/// back here by [`Raised`], ways of the pipeline's own; `code`: what their code is, where known.
fn given_a_way(machine: Option<&str>, there: mr_core::Choice, code: Option<&str>) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let unit = s.unit(&["cpu"]).named("there");
    machine.iter().for_each(|m| _ = unit.on_machine(m));
    let source = s.add(Planted::Counter).named("source");
    let written = s.add(generic::Write).named("written").within(unit).choice(there).knob("way", "raised");
    written.value(source.out(Out::numbers));
    let read = s.add(generic::Read).named("read").of(&numbers("value").category_name()).choice(mr_core::way::<Raised>()).knob("way", "raised");
    read.stream(written.stream);
    s.output(read.value).named("o");
    let mut a = s.assembled(library()).unwrap_or_else(|e| panic!("{e}"));
    if let Some(code) = code {
        a.library.code_mut().parts.push(("tests/far.rs ways".into(), code.into()));
        a.running(&["tests/far.rs ways".into()]);
    }
    a
}

/// A way a pipeline gives a node, made in this process, its code not known, is refused from a far
/// machine by name, before anything runs, by the caller and by the far side alike; its code known, it
/// runs there, and a far side whose nodes are given another way, or one of other code, is refused
/// naming it.
#[test]
fn a_choice_made_in_the_process_stands_on_no_far_machine() {
    let raised = mr_core::way::<Raised>;
    let a = given_a_way(Some("far-choice"), raised(), None);
    let all = CompiledPipeline::refused(&a.pipeline, &a.library, Options::default());
    assert!(all.len() == 1 && all[0] == (Why::Placement, "written"), "{all:?}");
    let said = "on machine `far-choice` it is given the way `raised`, whose code the build did not derive";
    assert!(all[0].reason.contains(said) && all[0].reason.contains("built from source through the host"), "{all:?}");
    let serving = far::serve(None, key("k"), || Ok(given_a_way(Some("far-choice"), mr_core::way::<Raised>(), None)), compile);
    let refused = serving.expect_err("the far side refuses to serve it");
    assert!(refused.starts_with("written: ") && refused.contains(said), "{refused}");

    let mut one = compile(&given_a_way(None, raised(), None)).unwrap();
    let cases = [
        ("far-choice-same", "a way", None),
        ("far-choice-code", "older way", Some("the code of tests/far.rs ways is older")),
        ("far-choice-other", "other way", Some("choice way raised: KnobDecl { name: \"sum\"")),
    ];
    for (machine, built, differs) in cases {
        let side = start_built(machine, "k", built);
        far::reach(machine, side.1, key("k"));
        let made = compile(&given_a_way(Some(machine), raised(), Some("known")));
        match differs {
            None => {
                let mut p = made.unwrap_or_else(|e| panic!("{e}"));
                for _ in 0..3 {
                    assert_eq!(values(&mut p).unwrap(), values(&mut one).unwrap());
                }
            }
            Some(named) => {
                let refused = made.err().expect("another way there is refused");
                assert!(refused.contains(machine) && refused.replace("\\\"", "\"").contains(named), "{refused}");
            }
        }
    }
}

/// The far side running other than this pipeline puts there is refused naming the line that
/// differs, both values in it: a setting given on one side only, a knob differing. Given the
/// same on both, the values are the one-machine pipeline's.
#[test]
fn a_far_side_given_other_settings_is_refused_naming_the_node_and_both_values() {
    let set = ["cam=orthographic_camera", "given.x=3"];
    let mut one = compile(&rays_pipeline(None, &set)).unwrap();
    let want = one.next_stored().unwrap().remove(0).1.to_vec();
    // Per case: the machine, the settings here and there, and the lines it has and this pipeline
    // has where they differ.
    type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], Option<[&'a str; 2]>);
    let (ortho, pinhole) = ("node instance cam runs orthographic_camera on unit there", "node instance cam runs pinhole_camera on unit there");
    let (three, five) = ("node instance given runs far_view on unit there, knobs x 3", "node instance given runs far_view on unit there, knobs x 5");
    let cases: [Case; 4] = [
        ("far-set-both", &set, &set, None),
        ("far-set-here", &set[..1], &[], Some([pinhole, ortho])),
        ("far-set-there", &[], &set[..1], Some([ortho, pinhole])),
        ("far-set-knob", &set, &["cam=orthographic_camera", "given.x=5"], Some([five, three])),
    ];
    for (machine, here, there, differs) in cases {
        let side = start_built(machine, "k", &["rays"].iter().chain(there).copied().collect::<Vec<_>>().join(","));
        far::reach(machine, side.1, key("k"));
        let made = compile(&rays_pipeline(Some(machine), here));
        match differs {
            None => assert_eq!(made.unwrap().next_stored().unwrap().remove(0).1.to_vec(), want, "{machine}"),
            Some([has, ours]) => {
                let refused = made.err().expect("refused");
                let said = format!("machine `{machine}` runs other than this pipeline puts there: it has `{has}` where this pipeline has `{ours}`");
                assert!(refused.contains(&said), "{machine}: {refused}");
                assert!(refused.len() < 400, "{machine}: {} characters: {refused}", refused.len());
            }
        }
    }
}

// ---- What is said over an edge, across a far crossing.

/// What a far side started by the tests of what is said serves: the machine its pipeline names.
const SAYS_CHILD: &str = "MR_FAR_SAYS_CHILD";

/// How many numbers a state standing still is of: more than all else that crosses for a shot.
const STILL: usize = 1000;

/// The values of a planted edge, and what is said over it: a state, of changes made one after
/// another the newest, of several receivers all.
struct Sayable(Vec<u32>);
struct Saying(Vec<u32>);

fn sayable(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Sayable>().expect("numbers").0.clone();
    Port::of::<Sayable>(name).stored(Stored::new(1, up, |w, _, _| Box::new(Sayable(w.to_vec())))).back(|role| saying(mr_core::Role::name(role)))
}

fn saying(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Saying>().expect("something said").0.clone();
    let newest = |all: &[&[u32]], into: &mut Vec<u32>| into.extend(all.iter().rfind(|w| !w.is_empty()).copied().unwrap_or_default());
    let stored = Stored::new(1, up, |w, _, _| Box::new(Saying(w.to_vec())));
    Port::of::<Saying>(name).stored(stored).changes(newest).together(mr_core::end_to_end)
}

/// Either end of the edge: its runs so far, what it heard last, and its knob `says`.
struct Speaks {
    source: bool,
    runs: u32,
    heard: Vec<u32>,
    says: u32,
}

impl DynInstance for Speaks {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.runs += 1;
        let heard = io.read_value(if self.source { In::heard } else { In::told }).map(|v| v.downcast_ref::<Saying>().expect("something said").0.clone());
        if let Some(heard) = heard.filter(|h| !h.is_empty()) {
            self.heard = heard;
        }
        let took = if self.source { vec![self.runs] } else { io.read::<Sayable>(In::r#in).0.clone() };
        // How much it heard, and the first and last of it.
        let of = |w: Option<&u32>| w.copied().unwrap_or(0);
        let heard = [self.heard.len() as u32, of(self.heard.first()), of(self.heard.last())];
        io.write(Out::out, Sayable([took, heard.to_vec()].concat()));
        // A state of its runs where the knob is below ten; of ten and above, one standing still.
        let says = if self.says < 10 { vec![self.runs * 10 + self.says] } else { vec![self.says; STILL] };
        io.write(if self.source { Out::tells } else { Out::wish }, Saying(says));
    }
}

/// The library with the planted `speaks` and `answers`, the source and the receiver of the edge.
fn says_library() -> Library {
    let speaks = |source: bool, shone: bool| {
        let (mut inputs, mut reads) = (vec![saying("heard").hears("out")], vec![Read::Input { input: 0, how: Access::AtAny }]);
        if !source {
            inputs = vec![sayable("in").strategies([mr_core::Choice::new::<Speaks>(mr_core::strategy::STRATEGY, "some", &[], ())]), saying("told").hears("in")];
            reads.push(Read::Input { input: 1, how: Access::AtAny });
        }
        // The receiver made otherwise with `shine`; the source's runs its state, which it declares.
        if shone && !source {
            inputs.extend([numbers("glow").only_with(SHINE), mr_testing::planted::sight::sight("view", apis().0, apis().1).reads(SHINE.name)]);
        }
        if shone && source {
            reads.push(Read::State);
        }
        let outputs = vec![sayable("out"), if source { saying("tells").says("out") } else { saying("wish").says("in") }];
        let mut writes: Vec<Write> = (0..2).map(|port| Write::Output { port, how: mr_core::Out::One }).collect();
        writes.extend((shone && source).then_some(Write::State));
        let functions = vec![FnDecl { reads, writes, pure: false, apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) }];
        let knobs = vec![mr_core::KnobDecl { name: "says", ..mr_core::KnobDecl::NONE }];
        let new = mr_core::instance_maker(move |k| Box::new(Speaks { source, runs: 0, heard: vec![], says: k.get("says") as u32 }));
        Node { inputs, outputs, functions, knobs, doc: "One end of an edge said over.", ..Node::new(new) }
    };
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([("speaks", true, false), ("answers", false, false), ("speaks_kept", true, true), ("answers_shone", false, true)].map(|(n, source, shone)| {
        let c = speaks(source, shone);
        (n, mr_core::node_maker(move || c.clone()))
    }));
    let glows = Node {
        outputs: vec![numbers("numbers")],
        functions: vec![FnDecl { writes: vec![Out::numbers.write(mr_core::Out::One)], pure: false, apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) }],
        doc: "Other numbers each run.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Counter::default())))
    };
    lib.nodes_mut().extend([(Planted::Glows.name(), mr_core::node_maker(move || glows.clone()))]);
    derived(lib, &["speaks", "answers", "speaks_kept", "answers_shone", "glows"])
}

/// The source `source` read by `one` and, where `case` has the word `two`, by a second receiver
/// here. Those of the first two it names are on machine `machine` (`None`: this one), with a unit
/// here in its place. `apart`: each edge asynchronous. `still`: what each says stands still.
/// `shone`: the first receiver is made otherwise where the view `v` requests `shine` (off, and
/// switchable).
fn says_pipeline(case: &str, machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let has = |word: &str| case.split(' ').any(|w| w == word);
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        there = there.on_machine(m);
        s.fallback(m, s.unit(&["cpu"]).named("spare"));
    }
    let says = |of: f64| if has("still") { 10.0 * of } else { of };
    let mut source = s.add(if has("shone") { Planted::SpeaksKept } else { Planted::Speaks }).named("source").knob("says", says(7.0));
    if has("source") {
        source = source.within(there);
    }
    for (name, of) in [("one", 3.0), ("two", 5.0)].into_iter().filter(|(n, _)| *n == "one" || has(n)) {
        let shone = name == "one" && has("shone");
        let mut reader = s.add(if shone { Planted::AnswersShone } else { Planted::Answers }).named(name).knob("says", says(of));
        if name == "one" && has("one") {
            reader = reader.within(there);
        }
        if shone {
            reader.read(In::glow, s.add(Planted::Glows).named("glowing").out(Out::numbers));
            reader.read(In::view, s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1));
        }
        let edge = reader.read(In::r#in, source.out(Out::out));
        if has("apart") {
            edge.asynchronous();
        }
        s.output(reader.out(Out::out)).named(name);
    }
    s.assembled(says_library()).unwrap_or_else(|e| panic!("{e}"))
}

/// Serves as the far machine named by [`SAYS_CHILD`], when this test binary is run again as one.
#[test]
fn says_child() {
    let Ok(machine) = env::var(SAYS_CHILD) else { return };
    let key = Key::from_env(KEY).unwrap();
    if env::var(BUILT).unwrap() == STORAGE {
        return far::serve(None, key, move || Ok(storage_pipeline(Some(&machine))), waited).unwrap();
    }
    if let Some(there) = env::var(BUILT).unwrap().strip_prefix(TRAILING).map(str::to_string) {
        return far::serve(None, key, move || Ok(trailing_pipeline(&there, &machine)), compile).unwrap();
    }
    if env::var(BUILT).unwrap() == ASKING {
        return far::serve(None, key, move || Ok(asking_pipeline(Some(&machine))), compile).unwrap();
    }
    if env::var(BUILT).unwrap() == MESHES {
        return far::serve(None, key, move || Ok(meshes_pipeline(Some(&machine))), compile).unwrap();
    }
    if let Some(there) = env::var(BUILT).unwrap().strip_prefix(SAVED).map(str::to_string) {
        return far::serve(None, key, move || Ok(saved_pipeline(&there, Some(&machine))), waited).unwrap();
    }
    far::serve(None, key, move || Ok(says_pipeline(&env::var(BUILT).unwrap(), Some(&machine))), waited).unwrap();
}

/// A far side serving [`says_pipeline`] `case` as machine `machine`, not yet reached.
fn says_served(case: &str, machine: &str) -> FarSide {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", mr_testing::test_name(module_path!(), "says_child").as_str(), "--nocapture", "--test-threads=1"]);
    listening(command.env(SAYS_CHILD, machine).env(KEY, "k").env(BUILT, case).stdout(Stdio::piped()).spawn().unwrap())
}

/// The outputs of a run, in the order of the pipeline's.
fn says_given(p: &mut CompiledPipeline) -> Vec<Vec<u32>> {
    p.next_stored().unwrap_or_else(|f| panic!("{f}")).into_iter().map(|(_, words, _)| words.to_vec()).collect()
}

/// What each end of an edge says reaches the other as in the pipeline all here, run by run,
/// whichever of them is on the far machine, over an edge of a run and over an asynchronous one.
#[test]
fn a_wish_crosses_an_asynchronous_edge_and_a_far_machine() {
    let places = ["source", "one", "source one", "source two", "one two", "source one two"];
    let cases = places.iter().flat_map(|c| [c.to_string(), format!("{c} apart")]);
    std::thread::scope(|scope| {
        for (k, case) in cases.enumerate() {
            scope.spawn(move || {
                let machine = format!("far-says-{k}");
                let side = says_served(&case, &machine);
                far::reach(&machine, side.1, key("k"));
                let mut here = waited(&says_pipeline(&case, None)).unwrap();
                let mut far = waited(&says_pipeline(&case, Some(&machine))).unwrap_or_else(|e| panic!("{case}: {e}"));
                let mut given = vec![];
                for run in 1..=10 {
                    let (a, b) = (says_given(&mut here), says_given(&mut far));
                    assert_eq!(a, b, "{case}, run {run}");
                    given.push(a);
                }
                // What the source took of each, and what each was told: the number of a run.
                let last = given.iter().rev().find(|g| g[0].len() == 7).unwrap_or_else(|| panic!("{case}: {given:?}"));
                let receivers = if case.contains("two") { 2 } else { 1 };
                let [run, heard, first, end, told, number, _] = last[0][..] else { panic!("{case}: {last:?}") };
                assert_eq!((heard, first % 10, end % 10), (receivers, 3, if receivers == 2 { 5 } else { 3 }), "{case}: {given:?}");
                assert!(first > 20 && told == 1 && number == run * 10 + 7, "{case}: told with its value: {given:?}");
            });
        }
    });
}

/// A switch making a receiver otherwise, and with it what is asked of its source, leaves the
/// source as it is, whichever of them is on the far machine, over an edge of a run and over an
/// asynchronous one: its runs count on, nothing is to be given again, and it hears what is asked now.
#[test]
fn a_switch_at_a_receiver_leaves_its_source_as_it_is_across_a_far_machine() {
    let places = ["source shone", "one shone", "source one shone"];
    let cases = places.iter().flat_map(|c| [c.to_string(), format!("{c} apart")]);
    std::thread::scope(|scope| {
        for (k, case) in cases.enumerate() {
            scope.spawn(move || {
                let machine = format!("far-shone-{k}");
                let side = says_served(&case, &machine);
                far::reach(&machine, side.1, key("k"));
                // Here, then there: each judged, so that neither hides the other.
                let wrong: Vec<String> = [None, Some(machine.as_str())].into_iter().filter_map(|machine| {
                    let said = format!("{case}, on {machine:?}");
                    let mut p = waited(&says_pipeline(&case, machine)).unwrap_or_else(|e| panic!("{said}: {e}"));
                    let mut given = vec![];
                    for run in 1..=24u32 {
                        p.finish_preparing().unwrap();
                        if run % 6 == 0 {
                            p.set_knob("v", "shine", f64::from(run / 6 % 2)).unwrap();
                        }
                        given.extend(says_given(&mut p).swap_remove(0).get(..4).map(<[u32]>::to_vec));
                        assert_eq!(p.restarted(), Vec::<String>::new(), "{said}, run {run}: {given:?}");
                    }
                    // Of the source: its runs, how many it heard, and what, as the receiver took them.
                    let last = given.last().unwrap_or_else(|| panic!("{said}: nothing taken"));
                    let counts_on = given.windows(2).all(|w| w[0][0] <= w[1][0]);
                    let hears = last[0] > 12 && (last[1], last[2] % 10) == (1, 3);
                    (!counts_on || !hears).then(|| format!("{said}: the source started over, or hears not what is asked now: {given:?}"))
                }).collect();
                drop(side);
                assert_eq!(wrong, Vec::<String>::new());
            });
        }
    });
}

/// What a far side serves as [`storage_pipeline`].
const STORAGE: &str = "storage";

/// A storage of the library on machine `machine` (`None`: here), wanting by priority what an input
/// here names, and giving all it holds.
fn storage_pipeline(machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut there = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        there = there.on_machine(m);
        s.fallback(m, s.unit(&["cpu"]).named("spare"));
    }
    let storage = s.add(ChangesVolume::BrickMap).named("storage").within(there).knob("strategy", "by_priority");
    storage.changes(s.input("world").named("world"));
    storage.heuristic(s.input("world state").named("matters"));
    s.output(storage.held).named("held");
    s.assembled(mr_parts::library()).unwrap_or_else(|e| panic!("{e}"))
}

/// What a far side serves as [`asking_pipeline`].
const ASKING: &str = "asking";

/// The plain pipeline, its world made here and its storage, with what casts rays through it, on
/// machine `machine` (`None`: here).
fn asking_pipeline(machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let mut pipeline = mr_testing::pipeline("plain");
    if let Some(m) = machine {
        pipeline.topology.units.push(mr_core::UnitSpec { machine: mr_core::Machine::Far(m.into()), ..mr_core::UnitSpec::on("there", &["cpu"]) });
        let there = ["store", "walk", "prim"];
        let moved = pipeline.instances.iter_mut().filter(|n| there.contains(&n.id.as_str())).map(|n| n.unit = Some("there".into())).count();
        assert_eq!(moved, there.len());
    }
    mr_core::pipeline::Assembled { pipeline, library: mr_parts::library(), own: vec![], chained: vec![], unchained: None }
}

/// What a far side serves as [`trailing_pipeline`], and after it the node instances there.
const TRAILING: &str = "trailing ";

/// The plain pipeline, its picture gone into a history, `there` (node instances by id, a space
/// between) on machine `machine`.
fn trailing_pipeline(there: &str, machine: &str) -> mr_core::pipeline::Assembled {
    let mut pipeline = crate::world_inside::trailing(mr_testing::pipeline("plain"));
    pipeline.topology.units.push(mr_core::UnitSpec { machine: mr_core::Machine::Far(machine.into()), ..mr_core::UnitSpec::on("there", &["cpu"]) });
    let moved = pipeline.instances.iter_mut().filter(|n| there.split(' ').any(|t| t == n.id)).map(|n| n.unit = Some("there".into())).count();
    assert_eq!(moved, there.split(' ').count(), "{there}");
    mr_core::pipeline::Assembled { pipeline, library: mr_parts::library(), own: vec![], chained: vec![], unchained: None }
}

/// A history begins with the first the world gives, whichever of them is on a far machine: the
/// world, the storage before the history, or the history itself.
#[test]
fn a_history_begins_as_the_world_first_comes_across_machines() {
    let image = |p: &mut CompiledPipeline| {
        p.set_knob("view", "w", 64.0).unwrap();
        p.set_knob("view", "h", 40.0).unwrap();
    };
    let mut p = compile(&asking_pipeline(None)).unwrap();
    image(&mut p);
    let want = p.settled_values().unwrap_or_else(|f| panic!("{f}")).remove(0).words;
    for (k, there) in ["world", "store walk prim", "trail"].into_iter().enumerate() {
        let machine = format!("far-trailing-{k}");
        let side = says_served(&format!("{TRAILING}{there}"), &machine);
        far::reach(&machine, side.1, key("k"));
        let mut p = compile(&trailing_pipeline(there, &machine)).unwrap_or_else(|e| panic!("{there}: {e}"));
        image(&mut p);
        crate::world_inside::history_begins_with(&mut p, &want, there);
    }
}

/// A storage on a far machine asking a world made here by one strategy after another, each three of
/// them, comes to hold the world as it does here.
#[test]
fn a_far_storage_asking_by_one_strategy_after_another_holds_the_world() {
    let side = says_served(ASKING, "far-asking");
    far::reach("far-asking", side.1, key("k"));
    let image = |p: &mut CompiledPipeline| {
        p.set_knob("view", "w", 64.0).unwrap();
        p.set_knob("view", "h", 40.0).unwrap();
        p.settled_values().unwrap_or_else(|f| panic!("{f}")).remove(0).words
    };
    let want = image(&mut compile(&asking_pipeline(None)).unwrap());
    assert!(want.chunks(3).any(|p| p != &want[..3]), "one colour");
    let mut p = compile(&asking_pipeline(Some("far-asking"))).unwrap_or_else(|e| panic!("{e}"));
    assert!(image(&mut p) == want, "as begun");
    for (n, strategy) in crate::world_inside::WALK.into_iter().enumerate() {
        p.set_knob("store", "strategy", strategy as f64).unwrap();
        p.finish_builds();
        // Until it shows the world and goes on so, not until it says it does: a strategy there hears
        // in a run what its storage took in the one before, which nobody here is told of.
        let mut shown = 0;
        for _ in 0..1500 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let shows = p.next_values().unwrap_or_else(|f| panic!("{f}")).remove(0).words == want;
            shown = if shows { shown + 1 } else { 0 };
            if shown == 5 {
                break;
            }
        }
        assert_eq!(shown, 5, "strategy {strategy}, number {n} of the walk");
    }
}

/// A storage on a far machine wants by its strategy as one here does: what the heuristic set here
/// names is heard here; and what it names next, of a value the storage took in there since.
#[test]
fn a_storage_on_a_far_machine_wants_by_its_strategy() {
    let side = says_served(STORAGE, "far-storage");
    far::reach("far-storage", side.1, key("k"));
    // A state's words: a head of seven, of a serial and none taken in, and an entry of ten.
    let state = |serial: u32, more: &[u32]| [&[serial, 0, 0, 0, 0, 0, 0][..], more].concat();
    let entries = [[1, 2, 3, 4, 7, 12, 0, 1.0f32.to_bits(), 3, 0], [2, 9, 3, 7, 10, 8, 0, 2.0f32.to_bits(), 3, 0]];
    for machine in [None, Some("far-storage")] {
        let mut p = waited(&storage_pipeline(machine)).unwrap_or_else(|e| panic!("{machine:?}: {e}"));
        let (changes, matters) = (p.input_element("world.volume").unwrap().clone(), p.input_element("matters").unwrap().clone());
        let (mut run, mut of) = (0, 0);
        for (named, entry) in (1..).zip(&entries) {
            p.set_input("matters", &matters, state(named, entry)).unwrap();
            let mut said = vec![];
            // Its wish comes at a pace of its own.
            while said.get(7..15) != Some(&entry[..8]) {
                run += 1;
                assert!(run < 3000, "{machine:?}: nothing heard of it: {said:?}");
                p.set_input(&mr_core::asking::told("world.volume"), &matters, state(run, &[])).unwrap();
                p.set_input("world.volume", &changes, vec![run, 0, 0, 1]).unwrap();
                let held = says_given(&mut p).remove(0);
                assert_eq!(held.len(), 4 * run as usize, "{machine:?}: the world of each run");
                let wanted = p.carry(vec![]).into_iter().find(|r| r.0 == "world.volume").and_then(|r| r.1.wants);
                said = wanted.map_or(said, |w| w.to_vec());
            }
            assert_eq!(said.len(), 17, "{machine:?}: {said:?}");
            // The first may be made before the storage took any.
            assert!(said[1] <= run && (named == 1 || said[1] > of), "{machine:?}: of a value given since {of}: {said:?}");
            of = said[1];
        }
    }
}

/// What a far side serves as [`saved_pipeline`], before the nodes there.
const SAVED: &str = "saved ";

/// What a storage of the library holds saved in pieces of 8 cells a side, as what was written is
/// read back; the node instances `there` names on machine `machine` (`None`: all here), and, where it
/// names `readers`, two here that ask nothing and keep what the storage gives.
fn saved_pipeline(there: &str, machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let s = Pipeline::default();
    let mut unit = s.unit(&["cpu"]).named("there");
    if let Some(m) = machine {
        unit = unit.on_machine(m);
        s.fallback(m, s.unit(&["cpu"]).named("spare"));
    }
    let on = |name| there.contains(name).then_some(unit);
    let storage = mr_testing::placed(s.add(ChangesVolume::BrickMap).named("storage"), on("storage"));
    storage.changes(s.input("world").named("world"));
    let write = mr_testing::placed(s.add(generic::Write).named("write"), on("write")).knob("way", "runs").knob("strategy", "in_pieces").knob("piece", 8.0);
    write.value(storage.instance().out(Out::held));
    let read = s.add(generic::Read).named("read").of("world changes").knob("way", "runs");
    read.stream(write.stream);
    s.output(read.value).named("pieces");
    let mut lib = mr_parts::library();
    if there.contains("readers") {
        let keeper = crate::told::keeper(&lib.node("brick_map").expect("listed"), "held");
        lib.nodes_mut().push(("keeps", keeper));
        crate::told::read_by_two(&s, storage.instance().out(Out::held), "of");
    }
    s.assembled(lib).unwrap_or_else(|e| panic!("{e}"))
}

/// Beside what asks a storage on a far machine for what it holds, a reader here that asks nothing and
/// begins over is given again what that says it holds, and one that asks begins over beside them.
#[test]
fn a_reader_here_that_asks_a_far_storage_nothing_holds_what_it_held() {
    let (there, name) = ("storage readers", "far-saved-readers");
    let side = says_served(&format!("{SAVED}{there}"), name);
    far::reach(name, side.1, key("k"));
    let mut p = waited(&saved_pipeline(there, Some(name))).unwrap_or_else(|e| panic!("{e}"));
    let element = p.input_element("world.volume").unwrap().clone();
    let cells: Vec<[u32; 4]> = (0..20).map(|x| [40 * x, x % 7, 500 * (x % 3), 1 + x]).collect();
    p.set_input("world.volume", &element, cells.concat()).unwrap();
    let held = mr_parts::library().node("brick_map").unwrap().outputs.into_iter().find(|o| o.name == "held").unwrap();
    for begins in [false, true] {
        if begins {
            p.start_over("write").unwrap();
        }
        let mut saved = std::collections::BTreeSet::new();
        let whole = (0..3000).any(|_| {
            saved.extend(says_given(&mut p).remove(0).as_chunks::<4>().0.iter().copied());
            saved.len() == cells.len()
        });
        assert!(whole, "{} cells saved, what saves them begun over: {begins}", saved.len());
        crate::told::hold_the_same(&mut p, "of", &held, "the far storage");
        let kept = says_given(&mut p).remove(1);
        let kept: std::collections::BTreeSet<[u32; 4]> = kept.as_chunks::<4>().0.iter().copied().collect();
        assert_eq!(kept, cells.iter().copied().collect(), "what the reader holds is the world");
    }
}

/// A storage is saved in pieces across machines as here, whichever of it and what writes it is on
/// the far one: its cells, far apart, each come once, and then every change alone, a cell cleared too.
#[test]
fn a_storage_is_saved_in_pieces_across_a_far_machine() {
    for (k, there) in ["storage", "write"].into_iter().enumerate() {
        let name = format!("far-saved-{k}");
        let side = says_served(&format!("{SAVED}{there}"), &name);
        far::reach(&name, side.1, key("k"));
        let mut p = waited(&saved_pipeline(there, Some(&name))).unwrap_or_else(|e| panic!("{there}: {e}"));
        let element = p.input_element("world.volume").unwrap().clone();
        let cells = |of: std::ops::Range<u32>| of.map(|x| [40 * x, x % 7, 500 * (x % 3), 1 + x]).collect::<Vec<_>>();
        let mut world: std::collections::BTreeMap<[u32; 3], u32> = Default::default();
        let mut saved = world.clone();
        let edit = [vec![[0, 0, 0, 0], [40, 1, 500, 9]], cells(20..23)].concat();
        for changes in [cells(0..20), edit, vec![[80, 2, 1000, 0]]] {
            world.extend(changes.iter().map(|&[x, y, z, m]| ([x, y, z], m)));
            world.retain(|_, m| *m != 0);
            p.set_input("world.volume", &element, changes.concat()).unwrap();
            let mut runs = 0;
            while saved != world {
                runs += 1;
                assert!(runs < 3000, "{there} there: {} cells of {}", saved.len(), world.len());
                for &[x, y, z, m] in says_given(&mut p).remove(0).as_chunks::<4>().0 {
                    saved.insert([x, y, z], m);
                }
                saved.retain(|_, m| *m != 0);
            }
        }
        let quiet = (0..8).map(|_| says_given(&mut p).remove(0)).collect::<Vec<_>>();
        assert!(quiet.iter().all(Vec::is_empty), "{there} there: {quiet:?}");
    }
}

/// A strategy switched while its storage runs on a far machine is another wish, as here: the storage
/// there starts nothing over, holds the world of each run, and says what the strategy picked wants.
#[test]
fn a_strategy_switched_while_running_keeps_its_storage_and_its_world() {
    let side = says_served(STORAGE, "far-switched");
    far::reach("far-switched", side.1, key("k"));
    let state = |serial: u32, more: &[u32]| [&[serial, 0, 0, 0, 0, 0, 0][..], more].concat();
    let entry = [1, 2, 3, 4, 7, 12, 0, 1.0f32.to_bits(), 3, 0];
    for machine in [None, Some("far-switched")] {
        let mut p = waited(&storage_pipeline(machine)).unwrap_or_else(|e| panic!("{machine:?}: {e}"));
        let (changes, matters) = (p.input_element("world.volume").unwrap().clone(), p.input_element("matters").unwrap().clone());
        p.set_input("matters", &matters, state(1, &entry)).unwrap();
        let mut run = 0;
        // By priority as it is stated, everything, and by priority again.
        for (strategy, wanted) in [(None, Some(&entry[..6])), (Some(0.0), None), (Some(1.0), Some(&entry[..6]))] {
            if let Some(strategy) = strategy {
                p.set_knob("storage", "strategy", strategy).unwrap_or_else(|e| panic!("{machine:?}: {e}"));
            }
            let (mut said, last) = (None, run + 3000);
            // Its wish comes at a pace of its own; what is not wanted by name is wanted whole.
            while said != Some(wanted) {
                run += 1;
                assert!(run < last, "{machine:?}, {strategy:?}: it says {said:?}");
                p.set_input(&mr_core::asking::told("world.volume"), &matters, state(run, &[])).unwrap();
                p.set_input("world.volume", &changes, vec![run, 0, 0, 1]).unwrap();
                let held = says_given(&mut p).remove(0);
                assert_eq!(p.restarted(), Vec::<String>::new(), "{machine:?}, {strategy:?}, run {run}");
                assert_eq!(held.len(), 4 * run as usize, "{machine:?}, {strategy:?}: the world of each run");
                let wants = p.carry(vec![]).into_iter().find(|r| r.0 == "world.volume").and_then(|r| r.1.wants).map(|w| w.to_vec());
                let boxed = |w: &Vec<u32>| w.get(7..13).map(<[u32]>::to_vec);
                let named = wants.as_ref().and_then(boxed).filter(|b| b[..] == entry[..6]);
                said = Some(named.map(|_| &entry[..6]));
            }
        }
    }
}

/// Where a far side is reached by way of this: what passes, counted before it goes on.
struct Counted(SocketAddr, Arc<std::sync::atomic::AtomicUsize>);

impl Counted {
    fn to(side: SocketAddr) -> Counted {
        Counted::changing(side, |_| {})
    }

    /// [`Counted::to`], what passes changed by `change`.
    fn changing(side: SocketAddr, change: impl Fn(&mut [u8]) + Clone + Send + 'static) -> Counted {
        use std::io::{Read as _, Write as _};
        use std::net::{TcpListener, TcpStream};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (address, bytes) = (listener.local_addr().unwrap(), Arc::<std::sync::atomic::AtomicUsize>::default());
        let count = bytes.clone();
        std::thread::spawn(move || {
            while let Ok((near, _)) = listener.accept() {
                let Ok(far) = TcpStream::connect(side) else { return };
                let ways = [(near.try_clone().unwrap(), far.try_clone().unwrap()), (far, near)];
                for (mut from, mut to) in ways {
                    let (count, change) = (count.clone(), change.clone());
                    std::thread::spawn(move || {
                        let mut buffer = [0; 4096];
                        while let Ok(n @ 1..) = from.read(&mut buffer) {
                            change(&mut buffer[..n]);
                            count.fetch_add(n, std::sync::atomic::Ordering::SeqCst);
                            if to.write_all(&buffer[..n]).is_err() {
                                break;
                            }
                        }
                        let _ = to.shutdown(std::net::Shutdown::Both);
                    });
                }
            }
        });
        Counted(address, bytes)
    }

    /// The bytes that passed since this was last asked.
    fn since(&self) -> usize {
        self.1.swap(0, std::sync::atomic::Ordering::SeqCst)
    }
}

/// What a far side serves as [`meshes_pipeline`].
const MESHES: &str = "meshes";

/// A view of a world's meshes, their storage on machine `machine` (`None`: here), wanting what an
/// input here names; what is seen, and what the storage holds.
fn meshes_pipeline(machine: Option<&str>) -> mr_core::pipeline::Assembled {
    let mut g = crate::planted_meshes::walked("mesh_lists", true, false);
    if let Some(m) = machine {
        g.topology.units.push(mr_core::UnitSpec { machine: mr_core::Machine::Far(m.into()), ..mr_core::UnitSpec::on("there", &["cpu"]) });
        mr_testing::instance_mut(&mut g, "meshes").unit = Some("there".into());
    }
    mr_core::pipeline::Assembled { pipeline: g, library: mr_parts::library(), own: vec![], chained: vec![], unchained: None }
}

/// A view going through a world of copies of a mesh, and through one of a large mesh standing once,
/// both going on meanwhile, their storage on a far machine: parts are asked for from there and let
/// go as the view leaves them, and at every step, also after the pipeline is started over, what is
/// seen and what the storage holds are those of the pipeline all here. A number of the mesh changed
/// as it crosses is seen.
#[test]
fn a_view_going_through_a_world_whose_meshes_a_far_machine_holds_sees_it_as_here() {
    // The sign of each 0.25: the height of a corner of every triangle.
    let sunk = |bytes: &mut [u8]| {
        for at in 0..bytes.len().saturating_sub(3) {
            if bytes[at..at + 4] == 0.25f32.to_le_bytes() {
                bytes[at + 3] ^= 0x80;
            }
        }
    };
    for (k, world) in crate::planted_meshes::copies_and_ground().into_iter().enumerate() {
        for changed in [false, true] {
            let machine = format!("far-meshes-{k}-{changed}");
            let side = says_served(MESHES, &machine);
            let way = if changed { Counted::changing(side.1, sunk) } else { Counted::to(side.1) };
            far::reach(&machine, way.0, key("k"));
            let [mut here, mut there] = [None, Some(&*machine)].map(|m| {
                let p = compile(&meshes_pipeline(m)).unwrap_or_else(|e| panic!("{m:?}: {e}"));
                let feeder = mr_parts::Feeder::among(&[("planted", world.clone())], &p.inputs(), &[]).unwrap();
                let mut fed = mr_parts::Fed::of(p, feeder);
                mr_parts::set_size(&mut fed, crate::planted_meshes::PIXELS).unwrap();
                fed
            });
            let (mut unlike, mut seen) = (0, std::collections::BTreeSet::new());
            for step in 0..8 {
                let [a, b] = [&mut here, &mut there].map(|p| {
                    if step == 5 {
                        p.restart().unwrap();
                    }
                    crate::planted_meshes::goes_to(p, step);
                    let given = p.run_settled().unwrap_or_else(|e| panic!("world {k}, step {step}: {e}"));
                    given.into_iter().map(|o| (o.name, o.words.to_vec())).collect::<Vec<_>>()
                });
                for (a, b) in a.iter().zip(&b) {
                    assert!(changed || a == b, "world {k}, step {step}: another `{}` than here", a.0);
                }
                assert!(a.iter().all(|o| !o.1.is_empty()), "world {k}, step {step}: something is held");
                unlike += u32::from(a[0] != b[0]);
                seen.insert(a[0].1.clone());
            }
            assert!(seen.len() > 6, "world {k}: every step sees another picture");
            assert_eq!(unlike > 0, changed, "world {k}: {unlike} pictures of 8 are others");
        }
    }
}

/// A number whose highest bit is changed on the way to another machine, or on the way back, is a
/// value like any other to what reads the message: the type's check finds it where it arrives, for
/// who reads it there. One that cannot go on ends the pipeline, named with its input; ones that go
/// on do, each a warning of the pipeline here, on whichever side it is read, until the next value
/// or a restart.
#[test]
fn a_number_changed_between_machines_is_found_where_it_arrives() {
    // The last two numbers of the run whose message is to be changed; none: 0.
    let served = |case: &str| {
        let wanted = Arc::new(Mutex::new([0u32; 2]));
        let of = wanted.clone();
        let change = move |bytes: &mut [u8]| {
            let [before, last] = *of.lock().unwrap();
            let told: Vec<u8> = [before, last].iter().flat_map(|w| w.to_le_bytes()).collect();
            if last != 0 && let Some(at) = bytes.windows(8).position(|w| w == told) {
                bytes[at + 7] ^= 0x80;
            }
        };
        let machine = format!("far-{case}-a");
        let side = start_built(&machine, "k", &format!("crossing {case}"));
        far::reach(&machine, Counted::changing(side.1, change).0, key("k"));
        (side, wanted)
    };
    // Of the second run: what enters there, and what comes back.
    let (there, back) = ([4, 7], [1004, 1007]);
    for (changed, instance, given) in [(there, "there", "given by input node `counted.numbers`"), (back, "more", "given by `there.more` on machine `far-broken-a`")] {
        let (_side, wanted) = served("broken");
        let mut p = waited(&crossing("broken", true)).unwrap();
        assert_eq!(values(&mut p).unwrap(), [2001, 2002, 2007]);
        *wanted.lock().unwrap() = changed;
        for _ in 0..2 {
            let f = p.next_stored().expect_err("a broken number was read");
            let said = f.to_string();
            let wrong = format!("number 2 is {}", changed[1] | 1 << 31);
            assert!([instance, "refused: its input `numbers`", given, &wrong].iter().all(|w| said.contains(w)), "{said}");
            assert!(changed == there || f.at == instance, "{said}");
        }
        *wanted.lock().unwrap() = [0; 2];
        p.restart().unwrap();
        assert_eq!(values(&mut p).unwrap(), [2001, 2002, 2007], "restarted");
    }
    let (_side, wanted) = served("borne");
    let mut p = waited(&crossing("borne", true)).unwrap();
    let run = |p: &mut CompiledPipeline, changed: [u32; 2]| {
        *wanted.lock().unwrap() = changed;
        let last = values(p).unwrap()[2];
        (last, p.warned().into_iter().map(|w| w.0).collect::<Vec<_>>())
    };
    assert_eq!(run(&mut p, [0; 2]), (2007, vec![]));
    // Broken there, it is broken still as it comes back.
    assert_eq!(run(&mut p, [4, 7]), (2007 | 1 << 31, vec!["there".into(), "more".into()]));
    assert_eq!(run(&mut p, [1006, 1007]), (2007 | 1 << 31, vec!["more".into()]));
    p.restart().unwrap();
    assert_eq!(p.warned(), [], "restarted, nothing was given yet");
    assert_eq!(run(&mut p, [0; 2]), (2007, vec![]));
}

/// A state said again as it was crosses no more, into the far machine or out of it, though the
/// edge's own values do each run; another crosses once.
#[test]
fn a_state_standing_still_sends_nothing() {
    for (k, place) in ["source", "one"].into_iter().enumerate() {
        let (case, machine) = (format!("{place} still"), format!("far-still-{k}"));
        let side = says_served(&case, &machine);
        let counted = Counted::to(side.1);
        far::reach(&machine, counted.0, key("k"));
        let mut p = waited(&says_pipeline(&case, Some(&machine))).unwrap();
        counted.since();
        let runs = |p: &mut CompiledPipeline| -> Vec<usize> {
            let crossed = |_| {
                says_given(p);
                counted.since() / (4 * STILL)
            };
            (0..5).map(crossed).collect()
        };
        // What the source tells crosses in the first run; what the receiver wants, in it or the
        // next.
        let first = runs(&mut p);
        assert_eq!((first.iter().sum::<usize>(), &first[2..]), (2, &[0, 0, 0][..]), "{case}: {first:?}");
        p.set_knob("one", "says", 40.0).unwrap();
        let then = runs(&mut p);
        assert!(then.iter().sum::<usize>() >= 1 && then[2..] == [0, 0, 0], "{case}: another state: {then:?}");
        let given = says_given(&mut p);
        assert_eq!(given[0][1..], [STILL as u32, 40, 40, STILL as u32, 70, 70], "{case}: in force on both sides");
    }
}

/// A far machine lost, one back again, and a node there that starts over leave nothing said before
/// in force: what the new one says stands though it counts from less, and what stands still is said
/// to the new one again.
#[test]
fn a_far_machine_lost_back_or_started_over_leaves_no_stale_state() {
    // What the source heard, and what the receiver was told, in each of `n` runs.
    let runs = |p: &mut CompiledPipeline, n: u32| -> Vec<(u32, u32)> {
        let given = (0..n).map(|_| says_given(p).remove(0));
        given.filter(|g| g.len() == 7).map(|g| (g[2], g[5])).collect()
    };
    // `case` on a machine of its own: begun, `there` started over, lost, and back again; each time
    // what `n` runs give.
    let through = |case: &str, there: &str, n: u32| -> [Vec<(u32, u32)>; 4] {
        let machine = format!("far-stale-{}", case.replace(' ', "-"));
        let g = says_pipeline(case, Some(&machine));
        let served = || {
            let side = says_served(case, &machine);
            far::reach(&machine, side.1, key("k"));
            (waited(&g).unwrap_or_else(|e| panic!("{case}: {e}")), side)
        };
        let (mut p, side) = served();
        let begun = runs(&mut p, n);
        p.start_over(there).unwrap();
        let over = runs(&mut p, n);
        assert_eq!(p.diverted(), Vec::<String>::new());
        drop(side);
        let lost = runs(&mut p, n);
        assert_eq!(p.diverted().len(), 1, "{case}");
        let (mut p, _side) = served();
        let back = runs(&mut p, n);
        assert_eq!(p.diverted(), Vec::<String>::new());
        [begun, over, lost, back]
    };
    // Over edges of a run: what was said in the run before is heard in the next, then the new.
    let counting = [(0, 17), (13, 27), (23, 37)];
    let still = [(0, 70), (30, 70), (30, 70)];
    for (case, there, over, lost, begun) in [
        ("one", "one", [(33, 47), (13, 57), (23, 67)], [(33, 77), (13, 87), (23, 97)], counting),
        // The request stands here: the source begun on the fallback hears it in its first run.
        ("source", "source", [(33, 17), (43, 27), (53, 37)], [(63, 17), (73, 27), (83, 37)], counting),
        ("one still", "one", [(30, 70); 3], [(30, 70); 3], still),
        ("source still", "source", [(30, 70); 3], [(30, 70); 3], still),
    ] {
        let given = through(case, there, 3);
        assert_eq!(given, [begun, over, lost, begun].map(Vec::from), "{case}");
    }
    // At their own pace: what is in force in the end is of the new one.
    for (case, there) in [("one apart", "one"), ("source apart", "source"), ("one still apart", "one"), ("source still apart", "source")] {
        let given = through(case, there, 12);
        let last = given.each_ref().map(|g| *g.last().unwrap_or_else(|| panic!("{case}: {given:?}")));
        if case.contains("still") {
            assert_eq!(last, [(30, 70); 4], "{case}: {given:?}");
            continue;
        }
        // The end begun again counts from less each time, the other goes on.
        let of = |(heard, told): (u32, u32)| if there == "one" { (heard, told) } else { (told, heard) };
        let [begun, over, lost, back] = last.map(of);
        assert!([begun, over, lost, back].iter().all(|l| (50..130).contains(&l.0)), "{case}: {given:?}");
        assert!(begun.1 < over.1 && over.1 < lost.1 && back.1 < over.1, "{case}: {given:?}");
    }
}
