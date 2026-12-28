//! A pipeline a test runs, holding its world: what a node makes of one arrives some runs after the
//! first, so the first asked for is waited for until it is made of all the pipeline holds
//! ([`CompiledPipeline::settled_values`]), and one showing nothing is refused here, for every test.
use std::{collections::BTreeMap, ops::{Deref, DerefMut}, time::Instant};

use mr_core::{CompiledPipeline, Failure, compile::{Output, StoredOutput}, renderer::{InputValue, Isolated, Knob, Shot}};

use crate::Runs;

/// The output every pipeline shows its picture as.
const PICTURE: &str = "image";

/// A pipeline and the runs asked of it, each given the view's number where an input holds it
/// ([`mr_parts::view_number`]). Otherwise it is the pipeline.
pub struct Running {
    pub compiled: CompiledPipeline,
    /// The runs asked of it so far.
    runs: u32,
    /// Whether the next is waited for: the first, and the first of a world set anew.
    waits: bool,
    /// Whether its world goes on with every run, the schedule deterministic: it never settles.
    goes_on: bool,
    /// How many cells change with each value of the world whose parts are given it by hand, where they
    /// are ([`crate::by_parts`]).
    edits: Option<f64>,
    /// Per part of the world given by hand, by the name of its input, what makes its values.
    parts: BTreeMap<String, mr_parts::Feed>,
}

impl Running {
    /// `compiled`, its first run to come numbered 1.
    pub fn of(compiled: CompiledPipeline) -> Running {
        Running { compiled, runs: 0, waits: true, goes_on: false, edits: None, parts: BTreeMap::new() }
    }

    /// [`Running::of`] of one compiled deterministic whose world goes on ([`crate::going_on`]): each
    /// run after the first that shows it takes its next value.
    pub fn going_on(compiled: CompiledPipeline) -> Running {
        Running { goes_on: true, ..Running::of(compiled) }
    }

    /// [`Running::of`] of one of [`crate::by_parts`], whose world changes `edits` cells a value: a value
    /// with each run, so that a test of what stands between the world and its readers knows which
    /// value a run may show, one before any arrives too: it may be black.
    pub fn by_parts(compiled: CompiledPipeline, edits: f64) -> Running {
        Running { waits: false, edits: Some(edits), ..Running::of(compiled) }
    }

    /// Gives the world's next value, by its parts: of the standing ones, those not given yet, and of a
    /// part whose readers' state started over ([`CompiledPipeline::restarted`]) its first value.
    pub fn hand(&mut self) {
        let Some(edits) = self.edits else { return };
        // A pipeline ready to take over does so as this is asked: its inputs are those given.
        let restarted = self.compiled.restarted();
        let inputs: Vec<String> = self.compiled.inputs().into_iter().map(|i| i.0).filter(|n| n.starts_with(crate::PART)).collect();
        assert!(edits == 0.0 || self.parts.is_empty() || !restarted.iter().any(|n| n == crate::CELLS), "the edits given before are lost");
        self.parts.retain(|name, _| inputs.contains(name) && !restarted.contains(name));
        for name in inputs {
            let given = self.parts.contains_key(&name);
            if given && name != crate::CELLS {
                continue;
            }
            let value = self.parts.entry(name.clone()).or_insert_with_key(|name| crate::values_of(name, edits))();
            crate::give(&mut self.compiled, &name, value);
        }
    }

    /// Has the next run given every part of the world from its first value, those standing too.
    pub fn hands_anew(&mut self) {
        self.parts.clear();
    }

    /// Sets `knob` of the node making the pipeline's world, whose picture the next run waits for.
    pub fn set_world(&mut self, knob: &str, value: f64) {
        self.compiled.set_knob(crate::WORLD, knob, value).unwrap_or_else(|e| panic!("{e}"));
        self.waits = true;
    }

    /// The next run's outputs, the first waited for.
    pub fn run_once(&mut self) -> Result<Vec<Output>, Failure> {
        match self.begins()? {
            Waits::No => self.compiled.next_values(),
            Waits::Settled if self.edits.is_some() => self.compiled.settled_values(),
            Waits::Settled => self.compiled.settled_values().map(shown),
            Waits::Shown => first_shown(&mut self.compiled, CompiledPipeline::next_values, |o| (&o.name[..], &o.words[..])),
        }
    }

    /// [`Running::run_once`], made of all given and set so far, whatever the pace of its sections; of
    /// a world going on, the next run.
    pub fn run_settled(&mut self) -> Result<Vec<Output>, Failure> {
        self.waits |= !self.goes_on;
        self.run_once()
    }

    /// [`Running::run_once`], every output's words.
    pub fn run_stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        match self.begins()? {
            Waits::No => self.compiled.next_stored(),
            Waits::Settled if self.edits.is_some() => self.compiled.settled_stored(),
            Waits::Settled => self.compiled.settled_stored().map(shown_stored),
            Waits::Shown => first_shown(&mut self.compiled, CompiledPipeline::next_stored, |o| (&o.0[..], &o.1[..])),
        }
    }

    /// [`Running::run_settled`], every output's words.
    pub fn settled_stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.waits |= !self.goes_on;
        self.run_stored()
    }

    /// The next run, numbered; what it waits for.
    fn begins(&mut self) -> Result<Waits, Failure> {
        self.runs = self.runs.wrapping_add(1);
        if self.compiled.failure().is_none() {
            self.hand();
        }
        match mr_parts::view_number::number(&mut self.compiled, self.runs) {
            // A failed pipeline refuses every value: its run says why.
            Err(reason) if self.compiled.failure().is_none() => Err(Failure::new("the pipeline's inputs", reason)),
            _ => Ok(match (std::mem::take(&mut self.waits), self.goes_on) {
                (false, _) => Waits::No,
                (true, false) => Waits::Settled,
                (true, true) => Waits::Shown,
            }),
        }
    }
}

/// What a run waits for: nothing; all the pipeline holds; or, where that never ends, a picture.
enum Waits {
    No,
    Settled,
    Shown,
}

/// The first of the runs `run` whose picture shows something, of a pipeline whose world goes on.
fn first_shown<T>(p: &mut CompiledPipeline, run: fn(&mut CompiledPipeline) -> Result<Vec<T>, Failure>, words: fn(&T) -> (&str, &[u32])) -> Result<Vec<T>, Failure> {
    for _ in 0..MOST {
        let out = run(p)?;
        if out.iter().map(words).all(|(name, words)| !is_empty(name, words)) {
            return Ok(out);
        }
    }
    panic!("no world in {MOST} runs")
}

/// The runs a world may take to come, each section it crosses giving on in one.
const MOST: usize = 50;

/// Whether output `name` is a picture black all over, as it is before its world, whose sky is seen
/// where nothing stands, arrives.
fn is_empty(name: &str, words: &[u32]) -> bool {
    name == PICTURE && !words.is_empty() && words.iter().all(|w| *w == 0)
}

/// Refuses a picture among `outputs` (name, words) black all over: no world is in it.
fn shows<'a>(outputs: impl Iterator<Item = (&'a str, &'a [u32])>) {
    for (name, words) in outputs {
        assert!(!is_empty(name, words), "`{name}` is black all over: no world");
    }
}

fn shown(out: Vec<Output>) -> Vec<Output> {
    shows(out.iter().map(|o| (o.name.as_str(), &o.words[..])));
    out
}

fn shown_stored(out: Vec<StoredOutput>) -> Vec<StoredOutput> {
    shows(out.iter().map(|o| (o.0.as_str(), &o.1[..])));
    out
}

impl Runs for Running {
    fn compiled(&mut self) -> &mut CompiledPipeline {
        &mut self.compiled
    }
    fn outputs(&mut self) -> Result<Vec<Output>, Failure> {
        self.run_once()
    }
    fn settled(&mut self) -> Result<Vec<Output>, Failure> {
        self.run_settled()
    }
    fn stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.run_stored()
    }
}

/// One asked as it is: waited for wherever something given it is not in its values yet.
impl Runs for CompiledPipeline {
    fn compiled(&mut self) -> &mut CompiledPipeline {
        self
    }
    fn outputs(&mut self) -> Result<Vec<Output>, Failure> {
        self.settled_values().map(shown)
    }
    fn settled(&mut self) -> Result<Vec<Output>, Failure> {
        self.settled_values().map(shown)
    }
    fn stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.settled_stored().map(shown_stored)
    }
}

/// A renderer asked for a picture made of its world, as [`Running`] waits for one here.
pub trait SettledShot: Isolated {
    /// The shot of [`Isolated::shoot_with`], waited for: more are asked for until one is made of all
    /// the renderer was given. What the first refused is this one's; a failed run ends it.
    fn settled_shot(&self, knobs: Vec<Knob>, inputs: Vec<InputValue>) -> Result<Shot, Failure> {
        let mut shot = self.shoot_with(knobs, inputs, true).wait()?;
        let (refused, began) = (std::mem::take(&mut shot.refused), Instant::now());
        while shot.outputs.is_ok() && !self.status().wait()?.holds_all {
            assert!(began.elapsed() < CompiledPipeline::MOST, "no run was made of everything given");
            shot = self.shoot(vec![], true).wait()?;
        }
        Ok(Shot { outputs: shot.outputs.map(shown), refused, ..shot })
    }
}

impl<R: Isolated + ?Sized> SettledShot for R {}

impl Deref for Running {
    type Target = CompiledPipeline;
    fn deref(&self) -> &CompiledPipeline {
        &self.compiled
    }
}

impl DerefMut for Running {
    fn deref_mut(&mut self) -> &mut CompiledPipeline {
        &mut self.compiled
    }
}
