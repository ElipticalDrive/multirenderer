//! What enters at the input nodes, held against its type's checks for whoever reads it
//! ([`crate::DataCheck`]).
//!
//! Each reader of an input node, in whatever part of the program, says what it does where a check
//! finds something. Where it cannot go on the program fails, at that reader's node, in the words a
//! node refusing an input while it runs gives ([`crate::refuse`]); where it goes on, what is wrong
//! and what it goes on with is a warning at that node ([`Program::warned`]), standing until the
//! input is given another value. Nothing is mended on the way.
//!
//! A value is looked at once, as it enters, however many read it and however many runs do: one set
//! whole where it is set, before any part has it; one whose fields are set, and one held beside
//! another input's, as the next run begins, all set for it being there then. An input node nobody
//! gave a value is held to nothing, and what enters a far machine's program was looked at by the
//! program it runs for.
use std::{any::TypeId, sync::Arc};

use crate::{DataCheck, DataTest, InputElement, Library, OnBroken, input::Input, structure::{BuiltStructure, INPUT_PORT}};
use super::{Failure, Program};

/// An input node of the structure and who reads it.
pub(super) struct Entering {
    input: Input,
    readers: Vec<Reader>,
}

/// One input reading it.
#[derive(PartialEq)]
struct Reader {
    node: String,
    port: String,
    checks: Vec<(DataCheck, OnBroken)>,
    /// The other input nodes the same node reads, each with its type.
    others: Vec<(TypeId, String)>,
}

/// A warning standing ([`Program::warned`]).
#[derive(Clone, PartialEq)]
pub(super) struct Standing {
    input: String,
    /// Of a check beside another input's value.
    beside: bool,
    node: String,
    said: String,
}

/// A value another input node holds, and that node's name.
type Other = (Arc<[u32]>, String);

/// A check asked, of which other input's value, and what it found.
type Asked = (DataCheck, Option<String>, Option<String>);

/// What of a value set is looked at as the next run begins.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Due {
    /// Itself, and beside the others.
    All,
    /// Beside the others: it was looked at itself.
    Beside,
}

/// The input nodes `inputs` of `structure`, standing as nodes there ([`crate::input::expand`]),
/// each with its readers.
pub(super) fn entering(structure: &BuiltStructure, lib: &Library, inputs: &[Input]) -> Vec<Entering> {
    // A far machine's program: its input nodes hand on what the program it runs for has.
    if structure.given.is_some() {
        return vec![];
    }
    let given = |i: &&Input| i.opened().is_none() && i.port().stored.is_some();
    let edges = |i: &Input| structure.edges.iter().filter(|e| e.from.node == i.name() && e.from.port == INPUT_PORT).collect::<Vec<_>>();
    let reader = |i: &Input, to: &crate::structure::End| {
        let component = structure.nodes.iter().find(|n| n.id == to.node).and_then(|n| crate::parts::component(lib, structure, n));
        let port = component.and_then(|c| c.inputs.into_iter().find(|p| p.name == to.port));
        let of_node = |j: &&Input| edges(j).iter().any(|e| e.to.node == to.node);
        Reader {
            node: to.node.clone(),
            port: to.port.split('.').next().unwrap_or(&to.port).into(),
            // The value entering is of the input node's form, whatever of it this one reads.
            checks: crate::Port { on_broken: port.map_or(vec![], |p| p.on_broken), ..i.port().clone() }.data_checks(),
            others: inputs.iter().filter(given).filter(of_node).map(|j| (j.port().ty, j.name().into())).collect(),
        }
    };
    inputs.iter().filter(given).map(|i| Entering { input: i.clone(), readers: edges(i).iter().map(|e| reader(i, &e.to)).collect() }).collect()
}

impl Program {
    /// What stands wrong in the values its input nodes were given and their readers go on without:
    /// per warning the node reading it, and the warning.
    pub fn warned(&self) -> Vec<(String, String)> {
        self.caller.warned.iter().map(|s| (s.node.clone(), s.said.clone())).collect()
    }

    /// `words`, of `element`, about to be set whole at input node `name`: what is wrong in them for
    /// who reads them. An error is the program's failure from here on.
    pub(super) fn look_at(&mut self, name: &str, element: &InputElement, words: &Arc<[u32]>) -> Result<(), String> {
        let Some(at) = self.entering.iter().position(|e| e.input.name() == name).filter(|_| self.failed.is_none()) else { return Ok(()) };
        let input = &self.entering[at].input;
        // One that is no value of the input is refused where it is given.
        let Ok(words) = crate::input::taken(input.port(), input.element(), name, element, words) else { return Ok(()) };
        self.ask_checks(at, &words, None);
        self.due(name, Due::Beside);
        self.failed.as_ref().map_or(Ok(()), |f| Err(f.to_string()))
    }

    /// The next run is to look at what input node `name` holds.
    pub(super) fn due(&mut self, name: &str, what: Due) {
        let due = self.caller.due.entry(name.into()).or_insert(what);
        if what == Due::All {
            *due = what;
        }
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
            let others = e.readers.iter().filter(|r| r.checks.iter().any(|c| matches!(c.0.test, DataTest::Beside(..)))).flat_map(|r| &r.others);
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
    }

    /// What input node `name` was given, by its caller or in the structure; `None` where nothing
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
        let mut found: Vec<Asked> = vec![];
        let (mut standing, mut stops) = (vec![], None);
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
                let known = found.iter().find(|f| f.0 == *check && f.1 == of).map(|f| f.2.clone());
                let wrong = known.unwrap_or_else(|| {
                    let wrong = match (check.test, other) {
                        (DataTest::Alone(test), _) => test(&form, words),
                        (DataTest::Beside(_, test), Some((beside, _))) => test(words, beside),
                        (DataTest::Beside(..), None) => None,
                    };
                    found.push((*check, of, wrong.clone()));
                    wrong
                });
                let Some(wrong) = wrong else { continue };
                let read = format!("its input `{}`, given by input node `{name}`: {wrong}", r.port);
                match does {
                    OnBroken::Stops => _ = stops.get_or_insert_with(|| Failure::new(&*r.node, format!("refused: {read}"))),
                    OnBroken::GoesOn(with) => {
                        let said = format!("`{}` goes on with {with}: {read}", r.node);
                        standing.push(Standing { input: name.into(), beside: others.is_some(), node: r.node.clone(), said });
                    }
                }
            }
        }
        // A change leaves what those before it brought.
        let (name, stays) = (name.to_string(), input.port().changes.is_some());
        let was = self.caller.warned.clone();
        self.caller.warned.retain(|s| stays || s.input != name || s.beside != others.is_some());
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

    /// It is made, taking over from a program whose input nodes were read as `was` says (none: from
    /// none): what an input node holds is looked at for readers it had not, and what was said of
    /// one it has no more is gone.
    pub(super) fn entering_anew(&mut self, was: &[Entering]) {
        let had = |e: &Entering| was.iter().any(|w| w.input.name() == e.input.name() && w.readers == e.readers);
        let new: Vec<String> = self.entering.iter().filter(|e| !had(e)).map(|e| e.input.name().into()).collect();
        new.iter().for_each(|name| self.due(name, Due::All));
        let entering = &self.entering;
        let read = |s: &Standing| entering.iter().any(|e| e.input.name() == s.input && e.readers.iter().any(|r| r.node == s.node));
        self.caller.warned.retain(read);
    }
}
