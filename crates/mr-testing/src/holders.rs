//! A node in the place of another of its node type: the shipped pipelines holding a type, the
//! smallest first, and such a pipeline with any node of the type at that node instance, anywhere
//! its code runs. What is asked of every node once goes through here, so that a node adds
//! its own pipeline and a pipeline none.
use mr_core::scoring::Place;
use mr_core::meta::{Made, MadeNode};
use mr_core::{Node, BuiltPipeline, Meaning, UnitSpec};

/// `g` with node `name` (`c`) at node instance `at` instead of what stands there, of the node
/// instance's knobs those it declares. Its ports have the names of its type's, so every edge stays
/// as it is; one into an optional input it lacks the compiler leaves out.
pub fn swapped(g: &BuiltPipeline, at: usize, (name, c): (&str, &Node)) -> BuiltPipeline {
    let mut g = g.clone();
    let instance = &mut g.instances[at];
    instance.node = name.to_string();
    instance.knobs.retain(|(k, _)| c.knobs.iter().any(|d| d.name == k));
    g
}

/// `g` with node instance `at` placed at `place`: in a unit of `g` on its device (one added where
/// `g` has none), in the default unit where it is the host's.
pub fn placed(g: &BuiltPipeline, at: usize, place: &Place) -> BuiltPipeline {
    let mut g = g.clone();
    let unit = place.unit.as_ref().map(|(name, device)| match g.topology.units.iter().find(|u| u.devices == std::slice::from_ref(device)) {
        Some(u) => u.name.clone(),
        None => {
            g.topology.units.push(UnitSpec::on(name, &[device]));
            name.clone()
        }
    });
    let instance = &mut g.instances[at];
    (instance.unit, instance.api, instance.on) = (unit, Some(place.api.to_string()), vec![]);
    g
}

/// A pipeline (by name) and the node instance of it where nodes are swapped in.
pub type Holder<'a> = (&'a str, &'a BuiltPipeline, usize);

/// Per node type `pipelines` hold, in the order met, its first node in each pipeline holding it,
/// the pipeline of the fewest nodes first (of equal ones the first in `pipelines`' order): that
/// one is the type's context.
pub fn holders<'a>(made: &Made, pipelines: &'a [(String, BuiltPipeline)]) -> Vec<(&'static str, Vec<Holder<'a>>)> {
    let mut of: Vec<(&'static str, Vec<Holder<'a>>)> = vec![];
    for (file, g) in pipelines {
        for at in 0..g.instances.len() {
            let Some(ty) = made.part(&g.instances[at].node).and_then(|p| made.type_name(p)) else { continue };
            match of.iter_mut().find(|(t, _)| *t == ty) {
                Some((_, held)) if held.last().is_some_and(|h| h.0 == file) => {}
                Some((_, held)) => held.push((file, g, at)),
                None => of.push((ty, vec![(file, g, at)])),
            }
        }
    }
    for (_, held) in &mut of {
        held.sort_by_key(|h| h.1.instances.len());
    }
    of
}

/// The nodes of node type `ty` that stand in pipelines: a generator sharing a technique's
/// declaration has its type, but stands outside them.
pub fn standing<'a>(made: &'a Made, ty: &'a str) -> impl Iterator<Item = &'a MadeNode> {
    made.of_type(ty).filter(|q| q.meaning != Some(Meaning::Generator))
}
