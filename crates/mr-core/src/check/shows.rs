//! What a check's runs with a feature and without it, or with a knob at its default and at each
//! other value tried, show of the feature or knob: whether the component gives anything otherwise,
//! and whether its reference does. The runs are those a check makes anyway (its defaults, each
//! feature left out alone or, one others hide, beside those, each other mode and each end of the
//! range of one knob alone); each keeps a digest of what the two gave ([`Given`]), and runs fed alike
//! are held against each other. So a component declaring a feature or knob and ignoring it is told, a
//! measurement, never a failure. One whose inputs cannot show it fails its check, since nothing was
//! tried, unless the component states for the API that it changes nothing there
//! ([`Component::unmoved`]); and so does one stating that of what does change what it gives.
//!
//! A knob its reference does not state changes how the outcome is reached, not what it should be,
//! so that it changes nothing is no fault: it may change the cost alone (a tile's size). Told of
//! such a knob is only that no code reads it, which the runs say themselves
//! ([`Ideal::read`](super::Ideal::read)).
use std::hash::{Hash, Hasher};

use super::{Score, defaults};
use crate::Component;

/// What one way of a check gave: what fed it, and per output, seed and frame what the component
/// and its reference gave there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// What fed each input of the component.
    pub fed: Vec<FedBy>,
    /// The digests of what was given.
    pub outputs: Vec<Pair>,
}

/// What fed one input of the component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FedBy {
    /// The input, by name.
    pub input: &'static str,
    /// The component whose output it read, or that nothing fed it.
    pub giver: String,
    /// Everything its value was made by, the giver among it, in words: fed alike where the same.
    pub made: String,
}

/// What the component and its reference gave of one output in one frame, a digest each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    /// The output's name.
    pub output: String,
    /// The seed and the frame.
    pub at: (u32, usize),
    /// The digest of the component's value.
    pub ours: u64,
    /// The digest of the reference's.
    pub theirs: u64,
}

/// The digest of `words`, a value holding the parts `held`: with other parts it is another value.
pub(super) fn digest(words: &[u32], held: crate::PartBits) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    (words, held).hash(&mut h);
    h.finish()
}

/// What a check shows of a feature or knob its component declares, where the component gives the
/// same with it set otherwise, on every input of the check, or states so and does not
/// ([`Score::shows`](field@Score::shows)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shows {
    /// The feature or knob, by name.
    pub name: &'static str,
    /// Whether it is a knob, else a feature.
    pub knob: bool,
    /// What the check shows of it.
    pub shown: Shown,
    /// The component's inputs in the runs held against each other, by name, each with every
    /// component whose output it read there ([`FedBy::giver`]).
    pub inputs: Vec<(&'static str, Vec<String>)>,
}

/// What a check shows of a feature or knob ([`Shows`]); of what two runs show, the later of these
/// stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shown {
    /// Nothing: the reference, heeding it too, gives the same as well.
    NotShown,
    /// The component ignores it: its reference gives something else with it set otherwise.
    Ignored,
    /// The component gives something else with it set otherwise: told only where it states that
    /// it does not ([`Component::unmoved`]).
    Misstated,
    /// No code of the component read the knob, at any placement.
    Unread,
}

impl Shows {
    /// What it says of component `component`, judged by `reference`, in words.
    pub fn said(&self, component: &str, reference: &str) -> String {
        let fed: Vec<String> = self.inputs.iter().map(|(i, by)| format!("{i} by {}", by.join(", "))).collect();
        let fed = if fed.is_empty() { String::new() } else { format!(" ({})", fed.join("; ")) };
        let (n, kind) = (self.name, if self.knob { "knob" } else { "feature" });
        let same = if self.knob { "at its default and at every other value tried" } else { "with it and without" };
        match self.shown {
            Shown::Ignored => format!("`{component}` declares {kind} `{n}` and ignores it: it gives the same {same} on every input of its check{fed}, where `{reference}` does not"),
            Shown::NotShown => format!("the inputs of `{component}`'s check do not show {kind} `{n}`: `{reference}` gives the same {same} on every one, as it does{fed}"),
            Shown::Misstated => format!("`{component}` states that {kind} `{n}` changes nothing there, and it does not give the same {same}{fed}"),
            Shown::Unread => format!("`{component}` declares {kind} `{n}` and no code of it reads it, on any input of its check{fed}"),
        }
    }

    /// What it and `other`, of the same feature or knob at another value, show together.
    fn and(mut self, other: Shows) -> Shows {
        self.shown = self.shown.max(other.shown);
        other.inputs.iter().for_each(|(i, by)| by.iter().for_each(|g| read_from(&mut self.inputs, i, g)));
        self
    }
}

/// Adds to `inputs` that `input` read the output of `giver`, once.
fn read_from(inputs: &mut Vec<(&'static str, Vec<String>)>, input: &'static str, giver: &str) {
    match inputs.iter_mut().find(|(i, _)| *i == input) {
        Some((_, all)) if all.iter().any(|g| g == giver) => {}
        Some((_, all)) => all.push(giver.into()),
        None => inputs.push((input, vec![giver.into()])),
    }
}

/// Says on the scores of a check of `c` what they show of each feature and knob it declares: per
/// placement and reference, on the first of the scores setting it otherwise than the check's
/// defaults do ([`super::mode_sets`], [`super::ends`]), those held against the scores differing in
/// it alone; and on the first of all, each knob no code read ([`unread`]). `follows` (a reference,
/// a knob and a mode or end by name): whether the reference is set alike. `unmoved` (a placement and
/// a feature or knob): whether `c` states that it changes nothing there ([`Component::unmoved`]).
pub(super) fn tell(
    scores: &mut [Score], c: &Component, follows: impl Fn(&str, &'static str, &'static str) -> bool, unmoved: impl Fn(&str, &str) -> bool,
) {
    let usual = defaults(c);
    let set = |s: &Score| -> Vec<(&'static str, &'static str)> { s.modes.iter().copied().filter(|e| !usual.iter().any(|(k, m)| (*k, m.name) == *e)).collect() };
    let beside = |s: &Score, name: &str| -> Vec<(&'static str, &'static str)> { s.modes.iter().copied().filter(|(k, _)| *k != name).collect() };
    // The first score of each, whether its reference is set alike at any value, and what is shown.
    let mut told: Vec<(usize, &'static str, bool, Option<Shows>)> = vec![];
    for (i, s) in scores.iter().enumerate() {
        let of = |t: &Score| t.placement == s.placement && t.reference == s.reference && t.cases == s.cases;
        let same = |t: &&Score| of(t) && t.modes == s.modes;
        if scores[..i].iter().any(|t| same(&t)) {
            continue;
        }
        for (name, mode) in set(s) {
            let kept = |t: &&Score| of(t) && beside(t, name) == beside(s, name) && set(t).iter().all(|(k, _)| *k != name);
            let with: Vec<&Score> = scores.iter().filter(kept).collect();
            if with.is_empty() {
                continue;
            }
            let without: Vec<&Score> = scores.iter().filter(same).collect();
            let knob = c.knobs.iter().any(|k| k.name == name);
            let now = shown(name, knob, &with, &without);
            let heeded = !knob || follows(&s.reference, name, mode);
            match told.iter_mut().find(|(j, n, ..)| *n == name && of(&scores[*j])) {
                Some((_, _, all, was)) => {
                    *all |= heeded;
                    *was = was.take().zip(now).map(|(a, b)| a.and(b));
                }
                None => told.push((i, name, heeded, now)),
            }
        }
    }
    let unread = unread(scores, c);
    for (i, name, heeded, shows) in told {
        if heeded && !unread.iter().any(|u| u.name == name) {
            let unmoved = unmoved(&scores[i].placement, name);
            scores[i].shows.extend(shows.filter(|s| match s.shown {
                Shown::NotShown => !unmoved,
                Shown::Misstated => unmoved,
                Shown::Ignored | Shown::Unread => true,
            }));
        }
    }
    if let Some(first) = scores.first_mut() {
        first.shows.extend(unread);
    }
}

/// The knobs of `c` no code of it read in any run of `scores`; none where a score was not made,
/// whose code may read it.
fn unread(scores: &[Score], c: &Component) -> Vec<Shows> {
    let Ok(all) = scores.iter().map(|s| s.outcome.as_ref()).collect::<Result<Vec<_>, _>>() else { return vec![] };
    let mut inputs = vec![];
    for f in all.iter().flat_map(|i| &i.given).flat_map(|g| &g.fed) {
        read_from(&mut inputs, f.input, &f.giver);
    }
    let unread = c.knobs.iter().filter(|k| !crate::strategy::is_of(c, k.name) && !all.iter().any(|i| i.read.contains(&k.name)));
    unread.map(|k| Shows { name: k.name, knob: true, shown: Shown::Unread, inputs: inputs.clone() }).collect()
}

/// What the scores `with` a feature and those `without` it show ([`Shows`]), or those with a knob
/// (`knob`) at its default and those at another value; none where a score was not made, or where
/// no two runs were fed alike.
fn shown(name: &'static str, knob: bool, with: &[&Score], without: &[&Score]) -> Option<Shows> {
    let mut shown = Shown::NotShown;
    let mut inputs: Vec<(&'static str, Vec<String>)> = vec![];
    let given = |s: &Score| s.outcome.as_ref().ok().map(|i| i.given.clone());
    let without: Vec<(Option<&str>, Vec<Given>)> = without.iter().map(|s| Some((s.made, given(s)?))).collect::<Option<_>>()?;
    for s in with {
        for g in given(s)? {
            let Some(h) = without.iter().filter(|(made, _)| *made == s.made).flat_map(|(_, all)| all).find(|h| h.fed_as(&g)) else { continue };
            let (ours, theirs) = g.differs(h);
            shown = shown.max(match (ours, theirs) {
                (true, _) => Shown::Misstated,
                (false, true) => Shown::Ignored,
                (false, false) => Shown::NotShown,
            });
            g.fed.iter().for_each(|f| read_from(&mut inputs, f.input, &f.giver));
        }
    }
    (!inputs.is_empty()).then_some(Shows { name, knob, shown, inputs })
}

impl Given {
    /// Whether the inputs it and `other` both have were fed alike.
    fn fed_as(&self, other: &Given) -> bool {
        self.fed.iter().all(|a| other.fed.iter().all(|b| a.input != b.input || a.made == b.made))
    }

    /// Whether the component gave something else than in `other`, and whether the reference did:
    /// an output only one of the two gave is something else.
    fn differs(&self, other: &Given) -> (bool, bool) {
        let mut found = (self.outputs.len() != other.outputs.len(), self.outputs.len() != other.outputs.len());
        for p in &self.outputs {
            let q = other.outputs.iter().find(|q| (&q.output, q.at) == (&p.output, p.at));
            found.0 |= q.is_none_or(|q| q.ours != p.ours);
            found.1 |= q.is_none_or(|q| q.theirs != p.theirs);
        }
        found
    }
}
