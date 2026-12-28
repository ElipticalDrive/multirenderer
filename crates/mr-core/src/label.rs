//! What a value is known by: its label, a digest of all it was made from and by, so that what is
//! kept of it is found again only where the same would be made ([`crate::on_disk`]).
//!
//! Nobody states one. A value entering at an input node is labelled by its content; one of a type
//! of changes ([`crate::Port::changes`]) by the content of every change since the first, each not
//! empty chained to those before as it enters, so how a run finds them joined changes nothing. A
//! node instance's output is labelled by the code of its maker ([`crate::far::Code`]), what the
//! maker is made with (its knobs, the features it does without, the parts its values hold), and the
//! labels of the inputs it reads, the empty value of an input nothing came for among them. Two
//! values of one label hold the same; two holding the same may have two labels (a world edited and
//! edited back). What was kept of the very value and given back
//! ([`crate::Port::kept_as`](fn@crate::Port::kept_as)) is that value, and no input of the label;
//! what another node kept is, so a value made from it says so.
//!
//! What depends on more than that has no label, and why is said: a value over a late edge or made
//! on a cycle, a state going on from itself by anything but changes, what one run alone received of
//! changes, a function stated not pure, code the build derived no digest of. So has the state of a
//! node made partly before and partly after a knob was set further back, and one that started over,
//! until its changes are given whole ([`crate::CompiledPipeline::restarted`]).
//!
//! Digested is only what a node asks for ([`crate::Port::labelled`](fn@crate::Port::labelled)) and
//! what that is made of: where none asks, no value is looked at.
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::{Display, Formatter},
    sync::Arc,
};

use crate::{
    Node, Library,
    input::{Input, InputElement},
    pipeline::{BuiltPipeline, InstanceSpec},
};

/// A digest of all a value was made from and by, the same in every process. Shown as 32 hexadecimal
/// digits, as [`crate::on_disk::Data`] takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Label(u128);

impl Display for Label {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// A label being made: two sums of 64 bits over the same words, a step of each per two words. One
/// undoes neither what came before nor the words, the other multiplies in full.
pub(crate) struct Digest {
    one: u64,
    two: u64,
}

impl Digest {
    /// Of a value of the kind `what`: two of different kinds differ whatever they hold.
    pub(crate) fn of(what: &str) -> Digest {
        #[cfg(test)]
        DIGESTED.set(DIGESTED.get() + 1);
        Digest { one: 0xcbf2_9ce4_8422_2325, two: 0x8422_2325_cbf2_9ce4 }.text(what)
    }

    fn step(&mut self, w: u64) {
        self.one = (self.one ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        let full = u128::from(self.two ^ w ^ 0xe703_7ed1_a0b4_28db) * u128::from(self.one | 1);
        self.two = (full as u64) ^ ((full >> 64) as u64);
    }

    /// `words` and how many they are.
    pub(crate) fn words(mut self, words: &[u32]) -> Digest {
        self.step(words.len() as u64);
        let (pairs, last) = words.as_chunks::<2>();
        pairs.iter().for_each(|[a, b]| self.step(u64::from(*a) | u64::from(*b) << 32));
        last.iter().for_each(|&w| self.step(u64::from(w)));
        self
    }

    /// It with a set of parts put in.
    pub(crate) fn held(mut self, held: crate::PartBits) -> Digest {
        self.step(1);
        self.step(held.into());
        self
    }

    /// `text` and how long it is.
    pub(crate) fn text(mut self, text: &str) -> Digest {
        self.step(text.len() as u64);
        for bytes in text.as_bytes().chunks(8) {
            let mut eight = [0; 8];
            eight[..bytes.len()].copy_from_slice(bytes);
            self.step(u64::from_le_bytes(eight));
        }
        self
    }

    pub(crate) fn label(mut self, label: Label) -> Digest {
        self.step(label.0 as u64);
        self.step((label.0 >> 64) as u64);
        self
    }

    /// `values`, by name in any order.
    fn named(self, values: &[(String, f64)]) -> Digest {
        let mut values: Vec<_> = values.iter().collect();
        values.sort_by(|a, b| a.0.cmp(&b.0));
        values.into_iter().fold(self, |d, (name, v)| d.text(name).bits(*v))
    }

    pub(crate) fn bits(mut self, v: f64) -> Digest {
        self.step(v.to_bits());
        self
    }

    pub(crate) fn end(self) -> Label {
        let mixed = |mut h: u64| {
            h = (h ^ (h >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
            h = (h ^ (h >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
            h ^ (h >> 33)
        };
        Label(u128::from(mixed(self.one)) << 64 | u128::from(mixed(self.two)))
    }
}

#[cfg(test)]
thread_local! {
    static DIGESTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many digests this thread began.
#[cfg(test)]
pub(crate) fn digested() -> usize {
    DIGESTED.get()
}

/// What is known of a value's label.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Labelled {
    /// No node asks for it.
    #[default]
    Unasked,
    As(Made),
    /// It has none, and why.
    Not(Arc<str>),
}

/// A label, and what tells whether a state folded from such values still is what it says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) label: Label,
    /// The digest of what makes it alone, whatever changes entered: a state goes on only from
    /// values of one. None where nothing came yet.
    pub(crate) by: Option<Label>,
    /// Per input node of changes it is made of, when that was last given whole
    /// ([`crate::CompiledPipeline::restarted`]), by a number growing with each (0: never but at the
    /// start).
    pub(crate) whole: Arc<BTreeMap<String, u64>>,
    /// Whether anything but empty changes, and what arrived of nothing, is in it.
    pub(crate) any: bool,
}

impl Labelled {
    pub(crate) fn not(why: impl Into<Arc<str>>) -> Labelled {
        Labelled::Not(why.into())
    }

    pub(crate) fn is_asked(&self) -> bool {
        !matches!(self, Labelled::Unasked)
    }

    /// The label, or why there is none.
    pub(crate) fn said(&self) -> Result<Label, String> {
        match self {
            Labelled::As(made) => Ok(made.label),
            Labelled::Not(why) => Err(why.to_string()),
            Labelled::Unasked => Err("it was made before its label was asked for".into()),
        }
    }
}

/// The nodes and input nodes of a pipeline whose values are labelled: those stating so, those
/// keeping what they make on disk, and all they are made of. None where no node does.
#[derive(Debug, Default)]
pub(crate) struct Asking {
    instances: HashSet<String>,
    inputs: HashMap<String, Start>,
}

/// What an input node whose value is labelled starts from.
#[derive(Debug)]
struct Start {
    /// Its values are changes.
    changes: bool,
    /// Open functions enter by it.
    opened: bool,
    /// The digest of its value as the pipeline gives it.
    given: Label,
    /// That value is empty.
    empty: bool,
    /// The digest of its knobs, which act on whatever enters.
    knobs: Label,
}

/// What entered at an input node, by the caller's hand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entered {
    /// The digest of its value set whole or, of changes, of all that entered; none: changes
    /// entered while no node asked.
    of: Option<Label>,
    /// When it was last given whole ([`Made::whole`]).
    whole: u64,
}

impl Entered {
    /// Something, while no node asked.
    pub(crate) const UNSEEN: Entered = Entered { of: None, whole: 0 };
}

impl Asking {
    /// Of `pipeline`, its input nodes `inputs` nodes of it, `node` declaring each node.
    pub(crate) fn of(pipeline: &BuiltPipeline, inputs: &[Input], node: impl Fn(&InstanceSpec) -> Option<Node>) -> Asking {
        let asks = |n: &&InstanceSpec| node(n).is_some_and(|c| c.outputs.iter().any(|o| o.labelled) || c.inputs.iter().any(|i| i.kept_as.is_some()));
        let mut todo: Vec<&str> = pipeline.instances.iter().filter(asks).map(|n| n.id.as_str()).collect();
        let mut instances = HashSet::new();
        while let Some(id) = todo.pop() {
            if instances.insert(id.to_string()) {
                todo.extend(pipeline.edges.iter().filter(|e| e.to.instance == id).map(|e| e.from.instance.as_str()));
            }
        }
        let start = |i: &Input| Start {
            changes: i.port().changes.is_some(),
            opened: i.opened().is_some(),
            given: value(i.element(), i.given().map_or(&[], |w| w)),
            empty: i.given().is_none_or(|w| w.is_empty()),
            knobs: i.knob_values().into_iter().fold(Digest::of("knobs"), Digest::bits).end(),
        };
        let asked = inputs.iter().filter(|i| instances.contains(&i.instance)).map(|i| (i.instance.clone(), start(i))).collect();
        Asking { instances, inputs: asked }
    }

    pub(crate) fn none(&self) -> bool {
        self.instances.is_empty()
    }

    /// Whether the values of node instance `id` are labelled.
    pub(crate) fn has(&self, id: &str) -> bool {
        self.instances.contains(id)
    }

    /// The input nodes labelled, by name.
    pub(crate) fn inputs(&self) -> impl Iterator<Item = &String> {
        self.inputs.keys()
    }

    /// Whether `name` is an input node of changes labelled.
    pub(crate) fn of_changes(&self, name: &str) -> bool {
        self.inputs.get(name).is_some_and(|s| s.changes)
    }

    /// What entered at input node `name` once `words`, a value of `element`, did, `before` having;
    /// `whole`: the number of this giving where they are all there is ([`Made::whole`]). None
    /// where it is not labelled.
    pub(crate) fn entering(
        &self,
        name: &str,
        before: Option<Entered>,
        element: &InputElement,
        words: &[u32],
        whole: Option<u64>,
    ) -> Option<Entered> {
        let start = self.inputs.get(name)?;
        let before = before.unwrap_or(Entered { of: Some(start.given), whole: 0 });
        if !start.changes {
            return Some(Entered { of: Some(value(element, words)), whole: 0 });
        }
        if words.is_empty() && whole.is_none() {
            return Some(before);
        }
        let after = |l: Label| Digest::of("then").label(l).label(value(element, words)).end();
        Some(match whole {
            Some(whole) => Entered { of: Some(after(start.given)), whole },
            None => Entered { of: before.of.map(after), ..before },
        })
    }

    /// What entered at input node `name` once its field `field` was set to `v`, `before` having:
    /// of changes one more, of any other type what it was, the fields told apart
    /// ([`Asking::entry`]).
    pub(crate) fn one_set(&self, name: &str, before: Option<Entered>, field: &str, v: f64) -> Option<Entered> {
        let start = self.inputs.get(name)?;
        let before = before.unwrap_or(Entered { of: Some(start.given), whole: 0 });
        let after = |l| Digest::of("one set in it").label(l).text(field).bits(v).end();
        Some(if start.changes { Entered { of: before.of.map(after), ..before } } else { before })
    }

    /// Input node `name` holds from now on what the pipeline gives it alone, given whole by the
    /// number `whole`.
    pub(crate) fn as_given(&self, name: &str, whole: u64) -> Option<Entered> {
        let start = self.inputs.get(name)?;
        Some(Entered { of: Some(start.given), whole: if start.changes { whole } else { 0 } })
    }

    /// The label of input node `name`, `entered` having entered (none: nothing yet), then its
    /// fields `fields` set.
    pub(crate) fn entry(&self, name: &str, entered: Option<Entered>, fields: &[(String, f64)]) -> Labelled {
        let Some(start) = self.inputs.get(name) else { return Labelled::Unasked };
        if start.opened {
            return Labelled::not(format!("open functions of another machine enter by `{name}`"));
        }
        let entered = entered.unwrap_or(Entered { of: Some(start.given), whole: 0 });
        let Some(of) = entered.of else {
            return Labelled::not(format!("changes entered at `{name}` before a label was asked for"));
        };
        let fields = if start.changes { &[][..] } else { fields };
        let label = Digest::of("input").label(of).label(start.knobs).named(fields).end();
        let whole = start.changes.then(|| (name.to_string(), entered.whole)).into_iter().collect();
        let by = if start.changes { Digest::of("changes").label(start.knobs).end() } else { label };
        let any = !start.changes || !start.empty || of != start.given;
        Labelled::As(Made { label, by: Some(by), whole: Arc::new(whole), any })
    }

    /// The label of input node `name` as it starts.
    pub(crate) fn start(&self, name: &str) -> Labelled {
        self.entry(name, None, &[])
    }
}

/// The digest of `words`, a value of `element`.
fn value(element: &InputElement, words: &[u32]) -> Label {
    let mut parts: Vec<&String> = element.parts.iter().collect();
    parts.sort();
    parts.into_iter().fold(Digest::of("value").text(&element.ty), |d, p| d.text(p)).words(words).end()
}

/// The digest of the code node `name` runs, as `lib`'s build derived it: every part it runs
/// and every part each pipeline does, with the features the library was built with; or that it is
/// not known.
pub(crate) fn code(lib: &Library, name: &str) -> Result<Label, Arc<str>> {
    let code = lib.code();
    let unknown = || Arc::from(format!("the build derived no digest of the code of `{name}`"));
    let mut parts: Vec<&String> = code.runs(name).ok_or_else(unknown)?.iter().chain(&code.always).collect();
    parts.sort();
    parts.dedup();
    let mut digest = Digest::of("code").text(name);
    for part in parts {
        digest = digest.text(part).text(code.digest(part).ok_or_else(unknown)?);
    }
    Ok(code.features.iter().fold(digest, |d, f| d.text(f)).end())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A digest tells apart one bit changed anywhere, an order, a length and where one text ends.
    #[test]
    fn a_digest_tells_apart_whatever_differs() {
        let words: Vec<u32> = (0..67).collect();
        let of = |w: &[u32]| Digest::of("words").words(w).end();
        let mut seen = HashSet::from([of(&words), of(&words[..66]), of(&[]), of(&[0]), of(&[0, 0])]);
        for at in 0..words.len() * 32 {
            let mut other = words.clone();
            other[at / 32] ^= 1 << (at % 32);
            assert!(seen.insert(of(&other)), "bit {at}");
        }
        let mut turned = words.clone();
        turned.swap(3, 40);
        assert!(seen.insert(of(&turned)));
        let texts = |a: &str, b: &str| Digest::of("").text(a).text(b).end();
        assert_ne!(texts("ab", "c"), texts("a", "bc"));
    }
}
