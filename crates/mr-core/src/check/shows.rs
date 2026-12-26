//! What a check's runs with a feature and without it show of the feature: whether the component
//! gives anything otherwise with it, and whether its reference does. The runs are those a check
//! makes anyway (its defaults, and each feature left out alone); each keeps a digest of what the
//! two gave ([`Given`]), and runs fed alike are held against each other. So a component declaring
//! a feature and ignoring it is told, as is one whose inputs cannot show the feature: a
//! measurement, never a failure.
use std::hash::{Hash, Hasher};

use super::{Score, WITHOUT};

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
pub(super) fn digest(words: &[u32], held: u32) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    (words, held).hash(&mut h);
    h.finish()
}

/// What a check shows of a feature its component declares, where the component gives the same
/// with it and without it on every input of the check ([`Score::feature`](field@Score::feature)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shows {
    /// The feature.
    pub feature: &'static str,
    /// What the check shows: that the component ignores the feature, its reference giving
    /// something else with it than without; or nothing of it, the reference giving the same too.
    pub ignored: bool,
    /// The component's inputs in the runs held against each other, by name, each with every
    /// component whose output it read there ([`FedBy::giver`]).
    pub inputs: Vec<(&'static str, Vec<String>)>,
}

impl Shows {
    /// What it says of component `component`, judged by `reference`, in words.
    pub fn said(&self, component: &str, reference: &str) -> String {
        let fed: Vec<String> = self.inputs.iter().map(|(i, by)| format!("{i} by {}", by.join(", "))).collect();
        let (f, fed) = (self.feature, fed.join("; "));
        match self.ignored {
            true => format!("`{component}` declares feature `{f}` and ignores it: it gives the same with it and without on every input of its check ({fed}), where `{reference}` does not"),
            false => format!("the inputs of `{component}`'s check do not show feature `{f}`: `{reference}` gives the same with it and without on every one, as it does ({fed})"),
        }
    }
}

/// Says on the scores of a check leaving out one feature more than others of it ([`super::mode_sets`])
/// what the two show of the feature, per placement and reference: on the first of them.
pub(super) fn tell(scores: &mut [Score]) {
    let mut told: Vec<(usize, Shows)> = vec![];
    for (i, s) in scores.iter().enumerate() {
        let of = |t: &&Score| t.placement == s.placement && t.reference == s.reference && t.cases == s.cases;
        let same = |t: &&Score| of(t) && t.modes == s.modes;
        if scores[..i].iter().any(|t| same(&t)) {
            continue;
        }
        for &(feature, _) in s.modes.iter().filter(|(_, m)| *m == WITHOUT.name) {
            let kept = |t: &&Score| of(t) && t.modes.iter().eq(s.modes.iter().filter(|(k, _)| *k != feature));
            let with: Vec<&Score> = scores.iter().filter(kept).collect();
            let without: Vec<&Score> = scores.iter().filter(same).collect();
            told.extend(shown(feature, &with, &without).map(|shows| (i, shows)));
        }
    }
    for (i, shows) in told {
        scores[i].feature = Some(shows);
    }
}

/// What the scores `with` a feature and those `without` it show ([`Shows`]); none where the
/// component gives something else with it, where a score was not made, or where no run with it was
/// fed as one without.
fn shown(feature: &'static str, with: &[&Score], without: &[&Score]) -> Option<Shows> {
    let mut ignored = false;
    let mut inputs: Vec<(&'static str, Vec<String>)> = vec![];
    let given = |s: &Score| s.outcome.as_ref().ok().map(|i| i.given.clone());
    let without: Vec<(Option<&str>, Vec<Given>)> = without.iter().map(|s| Some((s.made, given(s)?))).collect::<Option<_>>()?;
    for s in with {
        for g in given(s)? {
            let Some(h) = without.iter().filter(|(made, _)| *made == s.made).flat_map(|(_, all)| all).find(|h| h.fed_as(&g)) else { continue };
            let (ours, theirs) = g.differs(h);
            if ours {
                return None;
            }
            ignored |= theirs;
            for FedBy { input, giver, .. } in &g.fed {
                match inputs.iter_mut().find(|(i, _)| i == input) {
                    Some((_, all)) if !all.contains(giver) => all.push(giver.clone()),
                    Some(_) => {}
                    None => inputs.push((input, vec![giver.clone()])),
                }
            }
        }
    }
    (!inputs.is_empty()).then_some(Shows { feature, ignored, inputs })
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
