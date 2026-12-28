//! What a pipeline's views ask for where they say nothing: what the worlds made in it use.
use std::collections::BTreeSet;

use mr_core::{BuiltPipeline, Library};

/// `pipeline`, of `lib`, its views asking for what the worlds made in it use at their knobs: for each
/// input whose type states features ([`mr_core::Parts::stated`](field@mr_core::Parts::stated)), each
/// it says nothing of is asked for where a world uses it, whether the pipeline supports it or not
/// (one that does not is then refused, naming it), else not. The one place that default is made:
/// whoever runs a pipeline compiles what this gives.
pub fn asked(pipeline: &BuiltPipeline, lib: &Library) -> Asked {
    Asked::of(pipeline, lib, vec![])
}

/// A pipeline whose views ask for what the worlds made in it use ([`asked`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// The pipeline, each feature a view says nothing of asked for (1) where a world uses it,
    /// else not (0); what a view says stays.
    pub pipeline: BuiltPipeline,
    /// Each world fed or made inside, by name, with the features it uses at its settings.
    pub uses: Vec<(&'static str, BTreeSet<&'static str>)>,
    /// What is asked for that no view said: input node, feature.
    pub requested: Vec<(String, &'static str)>,
    /// What a world uses and a view says it does without: input node, feature.
    pub left_out: Vec<(String, &'static str)>,
}

impl Asked {
    /// [`asked`], of a pipeline given beside the worlds inside others that use `outside`, by name.
    pub(crate) fn of(pipeline: &BuiltPipeline, lib: &Library, outside: Vec<(&'static str, BTreeSet<&'static str>)>) -> Asked {
        let uses = outside.into_iter().chain(mr_core::features::used_inside(pipeline, lib)).collect();
        let mut asked = Asked { uses, ..Asked::bare(pipeline) };
        let mut inputs = std::mem::take(&mut asked.pipeline.inputs);
        for i in &mut inputs {
            let parts = mr_core::input::stored_type(lib, &i.ty).ok().and_then(|p| p.parts);
            for &f in parts.map_or(&[][..], |p| p.stated) {
                let used = asked.used(f);
                match i.fields.iter().rev().find(|g| g.0 == f).map(|g| g.1) {
                    None => {
                        i.fields.push((f.into(), f64::from(u8::from(used))));
                        asked.requested.extend(used.then(|| (i.name.clone(), f)));
                    }
                    Some(said) => asked.left_out.extend((used && said == 0.0).then(|| (i.name.clone(), f))),
                }
            }
        }
        asked.pipeline.inputs = inputs;
        asked
    }

    /// `pipeline` as it stands.
    pub fn bare(pipeline: &BuiltPipeline) -> Asked {
        Asked { pipeline: pipeline.clone(), ..Asked::default() }
    }

    /// Whether one of the worlds uses `feature`.
    pub fn used(&self, feature: &str) -> bool {
        self.uses.iter().any(|u| u.1.contains(feature))
    }

    /// The worlds using `feature`, by name.
    pub fn using(&self, feature: &str) -> String {
        self.uses.iter().filter(|u| u.1.contains(feature)).map(|u| u.0).collect::<Vec<_>>().join(", ")
    }

    /// What each world uses and what of it is left out, a line each.
    pub fn said(&self) -> Vec<String> {
        let list = |all: &BTreeSet<&str>| if all.is_empty() { "no feature".into() } else { all.iter().copied().collect::<Vec<_>>().join(", ") };
        let uses = self.uses.iter().map(|(world, all)| format!("world `{world}` uses {}", list(all)));
        let without = self.left_out.iter().map(|(view, f)| format!("left out: {f}, which `{view}` says it does without"));
        uses.chain(without).collect()
    }

    /// Of the refusals `reasons`, how to go without what no view said and they name; `None`: they
    /// name none.
    pub fn without(&self, reasons: &[mr_core::Invalid]) -> Option<String> {
        let named = |f: &str| reasons.iter().any(|r| r.reason.contains(&format!("`{f}`")));
        let off: Vec<String> = self.requested.iter().filter(|r| named(r.1)).map(|(view, f)| format!("{view}.{f}=0")).collect();
        (!off.is_empty()).then(|| format!("asked for as the world uses it; to go without: {}", off.join(" ")))
    }
}
