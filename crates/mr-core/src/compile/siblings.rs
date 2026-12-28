//! Which sibling a node instance of a stem runs ([`Library::siblings`]): the one whose API a device
//! of its place reaches, chosen as the API of any node instance is ([`choose`]), before all else the
//! compiler does. What follows sees a node of the library, as if the pipeline had named it.

use crate::{Invalid, Library, Node, Why, model::is_at, pipeline::{BuiltPipeline, End, InstanceSpec}};
use super::{engines::{Devices, choose}, node_instances::units};

/// `pipeline` with each node instance of a stem one of the sibling that runs it, none where it has no
/// such; and what is refused of them. One split over devices of several APIs stays of its stem, each
/// share run by the sibling there; so does one on a far machine, whose own compiler chooses. One that
/// can run nowhere is of the first sibling, refused as that one is where something reads it.
pub(super) fn chosen(pipeline: &BuiltPipeline, lib: &Library) -> (Option<BuiltPipeline>, Vec<Invalid>) {
    let of_stem = |n: &InstanceSpec| lib.listed(&n.node).is_none().then(|| lib.siblings(&n.node)).filter(|all| !all.is_empty());
    let stems: Vec<(usize, Vec<Node>)> = pipeline.instances.iter().enumerate().filter_map(|(k, n)| Some((k, of_stem(n)?))).collect();
    if stems.is_empty() {
        return (None, vec![]);
    }
    let devices = Devices::of(lib);
    let (units, _) = units(pipeline, &devices);
    let (mut out, mut refused) = (pipeline.clone(), vec![]);
    for (k, all) in stems {
        let spec = &pipeline.instances[k];
        if pipeline.topology.machine_of(spec).far().is_some() {
            continue;
        }
        let stem = lib.stem(&spec.node).expect("it has siblings");
        let mut unfit = vec![];
        let members = units.by_name.get(&spec.unit.as_deref()).map_or(&[][..], Vec::as_slice);
        let on: Result<Vec<_>, Invalid> = members.iter().map(|member| choose(lib, &devices, member, spec, &stem, &mut unfit)).collect();
        let on = on.unwrap_or_default().concat();
        let runs: Vec<&Node> = all.iter().filter(|c| on.iter().any(|&(_, a)| c.api == Some(lib.apis()[a].0))).collect();
        let name = |c: &Node| c.listed.expect("a sibling is listed");
        out.instances[k].node = name(runs.first().copied().unwrap_or(&all[0])).into();
        if !unfit.is_empty() || runs.is_empty() {
            continue;
        }
        let wrong = lacking(pipeline, spec, &all, &runs);
        if !wrong.is_empty() {
            for (end, why) in wrong {
                refused.push(Invalid::new(Why::Unfit, &end, why));
                out.refused.push(end);
            }
        } else if runs.len() > 1 {
            match lib.apart(&runs) {
                None => out.instances[k].node = spec.node.clone(),
                Some(why) => {
                    let why = format!("is split over devices of several APIs, and its siblings cannot share it: {why}");
                    refused.push(Invalid::new(Why::Unfit, &spec.id, why));
                }
            }
        }
    }
    (Some(out), refused)
}

/// The ports of node instance `spec` that `pipeline` wires and one of its siblings `all` has, which one of
/// `runs`, those that run it, lacks; each with why it is refused.
fn lacking(pipeline: &BuiltPipeline, spec: &InstanceSpec, all: &[Node], runs: &[&Node]) -> Vec<(End, String)> {
    let grouped = pipeline.groups.iter().flat_map(|g| g.members.iter().map(|(_, end)| end));
    let read = pipeline.edges.iter().map(|e| &e.from).chain(pipeline.outputs.iter().map(|o| &o.1)).chain(grouped);
    let wired = pipeline.edges.iter().map(|e| (true, &e.to)).chain(read.map(|end| (false, end)));
    let mut out: Vec<(End, String)> = vec![];
    for (input, end) in wired.filter(|(_, end)| end.instance == spec.id) {
        let has = |c: &Node| if input { &c.inputs } else { &c.outputs }.iter().any(|p| is_at(p.name, &end.port));
        let name = |c: &Node| c.listed.unwrap_or_default();
        let (Some(with), Some(without)) = (all.iter().find(|c| has(c)), runs.iter().find(|c| !has(c))) else { continue };
        if out.iter().any(|(of, _)| of == end) {
            continue;
        }
        let side = if input { "input" } else { "output" };
        let (stem, port, with, without) = (&spec.node, &end.port, name(with), name(without));
        out.push((end.clone(), format!("`{stem}` is run here by its sibling `{without}`, which has no {side} `{port}`, as `{with}` has")));
    }
    out
}
