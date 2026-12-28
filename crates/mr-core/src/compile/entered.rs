//! What enters at the input nodes, and what arrives from another machine, held against its type's
//! checks for whoever reads it ([`crate::DataCheck`]).
//!
//! Each reader of an input node, in whatever part of the pipeline, says what it does where a check
//! finds something. Where it cannot go on the pipeline fails, at that reader's node instance, in
//! the words a node instance refusing an input while it runs gives ([`crate::refuse`]); where it
//! goes on, what is wrong and what it goes on with is a warning at that node instance
//! ([`CompiledPipeline::warned`]), standing until the input is given another value. Nothing is
//! mended on the way.
//!
//! A value is looked at once, as it enters, however many read it and however many runs do: one set
//! whole where it is set, before any part has it; one whose fields are set, and one held beside
//! another input's, as the next run begins, all set for it being there then. An input node nobody
//! gave a value is held to nothing.
//!
//! Two input nodes holding values of two members of one type are held against each other as that
//! type says ([`crate::Meets`]), once for the pipeline, whoever reads them: a warning at the one
//! naming what the other lacks ([`Meeting`]). Changes are held so as they enter, against what the
//! other holds then; the warning stays, as any of a change does.
//!
//! What crosses between machines is looked at once more, where it arrives, by those reading it
//! there: a message cut short is refused as it is read ([`crate::wire`]), but one whose bits were
//! changed on the way is a value like any other. On a far machine it enters at an input node, as
//! above; what comes back is looked at by the run bringing it ([`arriving`], [`Arrivals`]), once
//! per value sent.
use std::{any::TypeId, collections::{BTreeMap, BTreeSet}, sync::Arc};

use crate::{
    DataCheck, DataTest, InputElement, Library, Meets, OnBroken, Port, Stored, far,
    input::Input,
    pipeline::{BuiltPipeline, End, INPUT_PORT},
};
use super::{Failure, CompiledPipeline};

/// An input node of the pipeline and who reads it.
pub(super) struct Entering {
    input: Input,
    readers: Vec<Reader>,
}

/// One input reading a value entering or arriving.
#[derive(Clone, PartialEq)]
struct Reader {
    instance: String,
    port: String,
    checks: Vec<(DataCheck, OnBroken)>,
    /// The other such values the same node instance reads, each by its type and what gives it.
    others: Vec<(TypeId, String)>,
}

impl Reader {
    /// The input `to` of `pipeline`, reading a value of `port`'s form beside `others`.
    fn of(pipeline: &BuiltPipeline, lib: &Library, to: &End, port: &Port, others: Vec<(TypeId, String)>) -> Reader {
        let node = pipeline.instances.iter().find(|n| n.id == to.instance).and_then(|n| crate::parts::node(lib, pipeline, n));
        let own = node.and_then(|c| c.inputs.into_iter().find(|p| p.name == to.port));
        Reader {
            instance: to.instance.clone(),
            port: to.port.split('.').next().unwrap_or(&to.port).into(),
            // The value is of the form it is given in, whatever of it this one reads.
            checks: Port { on_broken: own.map_or(vec![], |p| p.on_broken), ..port.clone() }.data_checks(),
            others,
        }
    }

    /// Whether it asks of the value beside another.
    fn asks_beside(&self) -> bool {
        self.checks.iter().any(|c| matches!(c.0.test, DataTest::Beside(..)))
    }
}

/// Two input nodes whose values are held against each other, being of two members' types.
#[derive(Clone)]
pub(super) struct Meeting {
    /// Their names, each with what its value is made of: the one naming, the one named from.
    values: [(String, InputElement); 2],
    check: Meets,
}

impl Meeting {
    /// Whether `s` was found by it (or by another check of the same two).
    fn found(&self, s: &Standing) -> bool {
        s.input == self.values[0].0 && s.look == Look::Met(self.values[1].0.clone())
    }
}

/// What a warning standing was found by looking at.
#[derive(Clone, PartialEq)]
enum Look {
    /// The value alone.
    Alone,
    /// The value beside another its reader reads.
    Beside,
    /// The value and that of this input node, where they meet.
    Met(String),
}

impl Look {
    /// Beside others, or alone.
    fn at(others: Option<&[Other]>) -> Look {
        if others.is_some() { Look::Beside } else { Look::Alone }
    }
}

/// A warning standing ([`CompiledPipeline::warned`]).
#[derive(Clone, PartialEq)]
pub(super) struct Standing {
    input: String,
    look: Look,
    instance: String,
    said: String,
}

/// Another value read beside one, and what gives it.
type Other = (Arc<[u32]>, String);

/// A check asked, beside which other value, and what it found.
type Asked = (DataCheck, Option<String>, Option<String>);

/// What of a value set is looked at as the next run begins.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Due {
    /// Itself, and beside the others.
    All,
    /// Beside the others: it was looked at itself.
    Beside,
}

/// The input nodes `inputs` of `pipeline`, standing as node instances there
/// ([`crate::input::expand`]), each with its readers.
pub(super) fn entering(pipeline: &BuiltPipeline, lib: &Library, inputs: &[Input]) -> Vec<Entering> {
    let given = |i: &&Input| i.opened().is_none() && i.port().stored.is_some();
    let edges = |i: &Input| pipeline.edges.iter().filter(|e| e.from.instance == i.name() && e.from.port == INPUT_PORT).collect::<Vec<_>>();
    let reader = |i: &Input, to: &End| {
        let of_instance = |j: &&Input| edges(j).iter().any(|e| e.to.instance == to.instance);
        let others = inputs.iter().filter(given).filter(of_instance).map(|j| (j.port().ty, j.name().into())).collect();
        Reader::of(pipeline, lib, to, i.port(), others)
    };
    inputs.iter().filter(given).map(|i| Entering { input: i.clone(), readers: edges(i).iter().map(|e| reader(i, &e.to)).collect() }).collect()
}

/// The pairs of `entering`, input nodes of `pipeline`, that a type of members has checks of. None in
/// a far machine's part: the pipeline it is of looks at them.
pub(super) fn meetings(pipeline: &BuiltPipeline, lib: &Library, entering: &[Entering]) -> Vec<Meeting> {
    if pipeline.given.is_some() {
        return vec![];
    }
    let made = lib.made();
    let of = |ty: TypeId| entering.iter().map(|e| &e.input).filter(move |i| i.port().declared_ty() == ty);
    let value = |i: &Input| (i.name().to_string(), i.element().clone());
    let pairs = |check: &Meets| {
        let [a, b] = check.of.map(|ty| ty());
        of(a).flat_map(|a| of(b).map(move |b| Meeting { values: [value(a), value(b)], check: *check })).collect::<Vec<_>>()
    };
    made.edges.iter().flat_map(|p| p.meets).flat_map(pairs).collect()
}

/// What far run `run` of `pipeline` gives, each value with those of this machine reading it.
pub(super) fn arriving(pipeline: &BuiltPipeline, lib: &Library, run: &far::Run) -> Arrivals {
    let values = run.values();
    let here = |e: &&crate::pipeline::EdgeSpec| far::machine_of(pipeline, &e.to.instance).far().is_none();
    let edges = |from: &End| pipeline.edges.iter().filter(|e| e.from == *from).filter(here).collect::<Vec<_>>();
    let readers = |from: &End, port: &Port| {
        let reader = |e: &crate::pipeline::EdgeSpec| {
            let of_instance = |(o, _): &&(&End, &Port)| edges(o).iter().any(|d| d.to.instance == e.to.instance);
            let others = values.iter().filter(of_instance).map(|(o, p)| (p.ty, o.to_string())).collect();
            Reader::of(pipeline, lib, &e.to, port, others)
        };
        edges(from).into_iter().map(reader).collect()
    };
    let one = |(from, port): &(&End, &Port)| Arriving { from: from.to_string(), readers: readers(from, port), looked: None, warned: vec![] };
    Arrivals { machine: run.machine().into(), values: values.iter().map(one).collect(), there: vec![] }
}

/// The values a far run gives, as those reading them here find them.
#[derive(Default)]
pub(crate) struct Arrivals {
    machine: String,
    values: Vec<Arriving>,
    /// What stands wrong in what the far machine's own node instances were given
    /// ([`CompiledPipeline::warned`] there).
    there: Vec<(String, String)>,
}

/// One of them.
struct Arriving {
    /// The output there it is of.
    from: String,
    readers: Vec<Reader>,
    /// The value last looked at.
    looked: Option<Arc<[u32]>>,
    /// Per check looking at it alone (`false`) or beside another (`true`): the node instance, the
    /// warning.
    warned: Vec<(bool, String, String)>,
}

impl Arrivals {
    /// Read from now on as `new` says: what a value whose readers are others held is looked at
    /// again as it is next given.
    pub(crate) fn read_as(&mut self, new: &Arrivals) {
        for v in &mut self.values {
            let readers = new.values.iter().find(|n| n.from == v.from).map_or(&[][..], |n| &n.readers);
            if v.readers != readers {
                (v.readers, v.looked, v.warned) = (readers.to_vec(), None, vec![]);
            }
        }
    }

    /// No run gave any value yet.
    pub(crate) fn begin_anew(&mut self) {
        self.there.clear();
        self.values.iter_mut().for_each(|v| (v.looked, v.warned) = (None, vec![]));
    }

    /// What stands wrong, there and here: per warning the node instance reading it, and the
    /// warning.
    pub(crate) fn warned(&self) -> impl Iterator<Item = (String, String)> {
        let here = self.values.iter().flat_map(|v| &v.warned).map(|(_, instance, said)| (instance.clone(), said.clone()));
        self.there.iter().cloned().chain(here)
    }

    /// A run gave `values`, by the output each is of, with its port here, and what stands wrong
    /// `there`. Those not looked at yet are; an error where a reader cannot go on.
    pub(crate) fn arrived(&mut self, values: &[(String, &Port, Arc<[u32]>)], there: Vec<(String, String)>) -> Result<(), Failure> {
        let before: Vec<_> = self.warned().collect();
        self.there = there;
        let value = |from: &str| values.iter().find(|v| v.0 == from);
        let new = |v: &Arriving| value(&v.from).is_some_and(|(_, _, words)| !v.looked.as_ref().is_some_and(|l| Arc::ptr_eq(l, words)));
        let news: Vec<String> = self.values.iter().filter(|v| new(v)).map(|v| v.from.clone()).collect();
        let mut stops = None;
        for v in &mut self.values {
            let Some((_, port, words)) = value(&v.from) else { continue };
            let (form, by) = (port.stored.expect("a value crossing is stored"), format!("`{}` on machine `{}`", v.from, self.machine));
            let is_new = news.contains(&v.from);
            let others = v.readers.iter().filter(|r| r.asks_beside()).flat_map(|r| &r.others).map(|o| &o.1).filter(|o| **o != v.from);
            let others: Vec<Other> = others.collect::<BTreeSet<_>>().into_iter().filter_map(|o| Some((value(o)?.2.clone(), o.clone()))).collect();
            let beside = others.iter().any(|o| is_new || news.contains(&o.1));
            let looks = [is_new.then_some(None), beside.then_some(Some(&others[..]))];
            for others in looks.into_iter().flatten() {
                let found = ask(&v.readers, (&form, &by), words, others);
                // A change leaves what those before it brought.
                v.warned.retain(|w| port.changes.is_some() || w.0 != others.is_some());
                for (instance, said) in found.goes_on {
                    let warning = (others.is_some(), instance, said);
                    if !v.warned.contains(&warning) {
                        v.warned.push(warning);
                    }
                }
                stops = stops.or(found.stops);
            }
            v.looked = Some(words.clone());
        }
        self.warned().filter(|w| !before.contains(w)).for_each(|w| eprintln!("warning: {}", w.1));
        stops.map_or(Ok(()), Err)
    }
}

/// What the checks of a value found.
struct Found {
    /// Per reader going on: its node instance, and the warning.
    goes_on: Vec<(String, String)>,
    /// Where the first that cannot go on stands, and why.
    stops: Option<Failure>,
}

/// Asks the checks `readers` ask of `words`, of the form `form` and given by `by`, once each: those
/// looking at it alone, or those beside a value of `others`.
fn ask(readers: &[Reader], (form, by): (&Stored, &str), words: &[u32], others: Option<&[Other]>) -> Found {
    let mut asked: Vec<Asked> = vec![];
    let mut found = Found { goes_on: vec![], stops: None };
    for r in readers {
        for (check, does) in &r.checks {
            let other = match (check.test, others) {
                (DataTest::Alone(_), None) => None,
                (DataTest::Beside(ty, _), Some(held)) => {
                    let read = r.others.iter().find(|o| o.0 == ty()).map(|o| &o.1);
                    let Some(other) = held.iter().find(|h| Some(&h.1) == read) else { continue };
                    Some(other)
                }
                _ => continue,
            };
            let of = other.map(|o| o.1.clone());
            let known = asked.iter().find(|f| f.0 == *check && f.1 == of).map(|f| f.2.clone());
            let wrong = known.unwrap_or_else(|| {
                let wrong = match (check.test, other) {
                    (DataTest::Alone(test), _) => test(form, words),
                    (DataTest::Beside(_, test), Some((beside, _))) => test(words, beside),
                    (DataTest::Beside(..), None) => None,
                };
                asked.push((*check, of, wrong.clone()));
                wrong
            });
            let Some(wrong) = wrong else { continue };
            let read = format!("its input `{}`, given by {by}: {wrong}", r.port);
            match does {
                OnBroken::Stops => _ = found.stops.get_or_insert_with(|| Failure::new(&*r.instance, format!("refused: {read}"))),
                OnBroken::GoesOn(with) => found.goes_on.push((r.instance.clone(), format!("`{}` goes on with {with}: {read}", r.instance))),
                OnBroken::LeftOut(_) => {}
            }
        }
    }
    found
}

impl CompiledPipeline {
    /// What stands wrong in the values its input nodes were given, or that arrived from another
    /// machine, and their readers go on without: per warning the node instance reading it, and the
    /// warning.
    pub fn warned(&self) -> Vec<(String, String)> {
        let entered = self.caller.warned.iter().map(|s| (s.instance.clone(), s.said.clone()));
        entered.chain(self.every_far_run().flat_map(|run| run.arrivals().warned().collect::<Vec<_>>())).collect()
    }

    /// `words`, of `element`, about to be set whole at input node `name`: what is wrong in them for
    /// who reads them. An error is the pipeline's failure from here on.
    pub(super) fn look_at(&mut self, name: &str, element: &InputElement, words: &Arc<[u32]>) -> Result<(), String> {
        let Some(at) = self.entering.iter().position(|e| e.input.name() == name).filter(|_| self.failed.is_none()) else { return Ok(()) };
        let input = &self.entering[at].input;
        // One that is no value of the input is refused where it is given.
        let Ok(words) = crate::input::taken(input.port(), input.element(), name, element, words) else { return Ok(()) };
        self.ask_checks(at, &words, None);
        // In place of what was set before it, and is gone with its fields.
        self.caller.due.insert(name.into(), Due::Beside);
        self.failed.as_ref().map_or(Ok(()), |f| Err(f.to_string()))
    }

    /// The next run is to look at what input node `name` holds, itself and beside the others.
    pub(super) fn due(&mut self, name: &str) {
        self.caller.due.insert(name.into(), Due::All);
    }

    /// Looks at what was set for the run beginning and is not looked at yet.
    pub(super) fn look_at_due(&mut self) {
        let due = std::mem::take(&mut self.caller.due);
        if due.is_empty() || self.failed.is_some() {
            return;
        }
        for at in 0..self.entering.len() {
            let e = &self.entering[at];
            let name = e.input.name().to_string();
            let others = e.readers.iter().filter(|r| r.asks_beside()).flat_map(|r| &r.others);
            let others: Vec<String> = others.map(|o| o.1.clone()).filter(|o| *o != name).collect();
            let all = due.get(&name) == Some(&Due::All);
            let beside = !others.is_empty() && (due.contains_key(&name) || others.iter().any(|o| due.contains_key(o)));
            if !all && !beside {
                continue;
            }
            let Some(words) = self.held_at(&name) else { continue };
            if all {
                self.ask_checks(at, &words, None);
            }
            if beside {
                let held: Vec<Other> = others.into_iter().filter_map(|o| Some((self.held_at(&o)?, o))).collect();
                self.ask_checks(at, &words, Some(&held));
            }
        }
        self.look_at_met(&due);
    }

    /// Holds against each other the values that meet, of which one is `due`.
    fn look_at_met(&mut self, due: &BTreeMap<String, Due>) {
        let met: Vec<Meeting> = self.meetings.iter().filter(|m| m.values.iter().any(|v| due.contains_key(&v.0))).cloned().collect();
        let was = self.caller.warned.clone();
        let stays = |s: &Standing| self.entering.iter().any(|e| e.input.name() == s.input && e.input.port().changes.is_some());
        let kept = was.iter().filter(|s| stays(s) || !met.iter().any(|m| m.found(s))).cloned().collect();
        self.caller.warned = kept;
        for Meeting { values: [(a, _), (b, _)], check } in met {
            let (Some(named), Some(held)) = (self.held_at(&a).or_else(|| self.changes_at(&a)), self.held_at(&b)) else { continue };
            let form = |name: &str| self.entering.iter().find(|e| e.input.name() == name).and_then(|e| e.input.port().stored);
            let (Some(of_a), Some(of_b)) = (form(&a), form(&b)) else { continue };
            let Some(wrong) = (check.test)((&of_a, &named), (&of_b, &held)) else { continue };
            let said = format!("input node `{a}` goes on with {}: {wrong}, given by input node `{b}`", check.goes_on);
            let standing = Standing { input: a.clone(), look: Look::Met(b), instance: a, said };
            if !was.contains(&standing) {
                eprintln!("warning: {}", standing.said);
            }
            if !self.caller.warned.contains(&standing) {
                self.caller.warned.push(standing);
            }
        }
    }

    /// The changes input node `name` was given that no run took yet, as one.
    fn changes_at(&self, name: &str) -> Option<Arc<[u32]>> {
        let input = &self.entering.iter().find(|e| e.input.name() == name)?.input;
        let (element, words) = self.caller.inputs.iter().find(|s| s.name == name)?.words.as_ref()?;
        input.port().changes?;
        crate::input::taken(input.port(), input.element(), name, element, &words.one()).ok()
    }

    /// What input node `name` was given, by its caller or in the pipeline; `None` where nothing
    /// was, or changes, each looked at as it entered.
    fn held_at(&self, name: &str) -> Option<Arc<[u32]>> {
        let input = &self.entering.iter().find(|e| e.input.name() == name)?.input;
        let set = self.caller.inputs.iter().find(|s| s.name == name);
        let whole = match set.and_then(|s| s.words.as_ref()) {
            Some(_) if input.port().changes.is_some() => return None,
            Some((element, words)) => Some(crate::input::taken(input.port(), input.element(), name, element, &words.one()).ok()?),
            None => input.given().map(|g| g[..].into()),
        };
        match set.map(|s| &s.fields[..]).filter(|f| !f.is_empty()) {
            Some(fields) => Some(crate::input::with_fields(input.port(), whole.map(|w| w.to_vec()), fields).ok()??.into()),
            None => whole,
        }
    }

    /// Asks the checks of the input node at `at` of its value `words`, once each: those looking at
    /// it alone, or those beside a value of `others` (values, by the input nodes holding them).
    fn ask_checks(&mut self, at: usize, words: &[u32], others: Option<&[Other]>) {
        let Entering { input, readers } = &self.entering[at];
        let (name, form) = (input.name(), input.port().stored.expect("an input's type is stored"));
        let Found { goes_on, stops } = ask(readers, (&form, &format!("input node `{name}`")), words, others);
        let standing = |(instance, said)| Standing { input: name.into(), look: Look::at(others), instance, said };
        let standing: Vec<Standing> = goes_on.into_iter().map(standing).collect();
        // A change leaves what those before it brought.
        let (name, stays) = (name.to_string(), input.port().changes.is_some());
        let was = self.caller.warned.clone();
        self.caller.warned.retain(|s| stays || s.input != name || s.look != Look::at(others));
        for s in standing {
            if !was.contains(&s) {
                eprintln!("warning: {}", s.said);
            }
            if !self.caller.warned.contains(&s) {
                self.caller.warned.push(s);
            }
        }
        if self.failed.is_none() {
            self.failed = stops;
        }
    }

    /// It is made, taking over from a pipeline whose input nodes were read as `was` says (none:
    /// from none): what an input node holds is looked at for readers it had not, and what was said
    /// of one it has no more is gone. So too of those that met, `met` before.
    pub(super) fn entering_anew(&mut self, was: &[Entering], met: &[Meeting]) {
        let had = |e: &Entering| was.iter().any(|w| w.input.name() == e.input.name() && w.readers == e.readers);
        let new: Vec<String> = self.entering.iter().filter(|e| !had(e)).map(|e| e.input.name().into()).collect();
        new.iter().for_each(|name| self.due(name));
        let meet = self.meetings.iter().filter(|m| !met.iter().any(|w| w.values == m.values));
        meet.for_each(|m| _ = self.caller.due.entry(m.values[0].0.clone()).or_insert(Due::Beside));
        let (entering, meetings) = (&self.entering, &self.meetings);
        let read = |s: &Standing| entering.iter().any(|e| e.input.name() == s.input && e.readers.iter().any(|r| r.instance == s.instance));
        self.caller.warned.retain(|s| match s.look {
            Look::Met(_) => meetings.iter().any(|m| m.found(s)),
            _ => read(s),
        });
    }
}
