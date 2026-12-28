//! Input nodes never given a size, said once.
//!
//! An input node nobody gives a value holds its type's empty value, and goes on doing so: that is
//! no fault. But a grid may be stated from it, by a shape its type gives ([`crate::Shape`]), and
//! that shape of the empty value may hold nothing: then an output written over the grid is empty
//! for no reason its reader sees. So the first run giving such an output says it once, naming the
//! input node and the fields that set the size: those the shape follows. A size of nothing that was
//! given, in the pipeline or by the caller, is an answer, and so is any empty value that is no
//! grid: nothing is said of either.
use crate::{GridSize, Library, Port, Shape, pipeline::{BuiltPipeline, End, InputSpec}};
use super::{CompiledPipeline, Source};

impl CompiledPipeline {
    /// Per input node whose size was missed (module doc), its name and the warning said, in the order
    /// they were.
    pub fn sizeless(&self) -> &[(String, String)] {
        &self.caller.sizeless
    }

    /// Says of each output the run just gave over a grid of nothing which input nodes were never
    /// given its size, each once.
    pub(super) fn say_sizeless(&mut self) {
        let Source::BuiltPipeline(source) = &self.source else { return };
        let nothing = |slot: usize| self.slots[slot].extent.is_some_and(|e| e.contains(&0));
        let empty = self.outputs.iter().filter(|(name, slot)| self.wants(name) && self.computes(name) && nothing(*slot));
        let mut said = vec![];
        for (output, _) in empty {
            for (input, shape) in sized_by(source, &self.lib, output) {
                let known = self.caller.sizeless.iter().chain(&said).any(|s: &(String, String)| s.0 == input.name);
                if known {
                    continue;
                }
                let Some(fields) = unsized_empty(&self.lib, input, shape) else { continue };
                let of_size = |f: &(String, f64)| fields.contains(&f.0.as_str());
                let mut sets = self.caller.inputs.iter().filter(|s| s.name == input.name);
                if input.fields.iter().any(of_size) || sets.any(|s| s.words.is_some() || s.fields.iter().any(of_size)) {
                    continue;
                }
                let how = match &fields[..] {
                    [] => "its value".to_string(),
                    some => some.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(" and "),
                };
                let (name, ty) = (&input.name, &input.ty);
                let text = format!("output `{output}` is empty: input node `{name}` ({ty}) was never given a size; {how} of `{name}` sets it");
                said.push((name.clone(), text));
            }
        }
        said.iter().for_each(|s| eprintln!("warning: {}", s.1));
        self.caller.sizeless.extend(said);
    }
}

/// The input nodes of `pipeline` the grid output `output` is written over is stated from, each with
/// the shape: read by the node instance writing it, or handed there through node instances giving
/// the same type.
fn sized_by<'s>(pipeline: &'s BuiltPipeline, lib: &Library, output: &str) -> Vec<(&'s InputSpec, &'static Shape)> {
    let observed = pipeline.edges.iter().filter(|e| e.observe.as_deref() == Some(output)).map(|e| &e.from);
    let given = pipeline.outputs.iter().filter(|o| o.0 == output).map(|o| &o.1);
    let of = |instance: &str| pipeline.instances.iter().find(|n| n.id == instance).and_then(|n| lib.node(&n.node));
    let entering = |instance: &str, port: &str| -> Vec<&'s End> {
        pipeline.edges.iter().filter(|e| e.to.instance == instance && e.to.port == port).map(|e| &e.from).collect()
    };
    let mut found = vec![];
    for end in given.chain(observed) {
        let Some(writer) = of(&end.instance) else { continue };
        let Some(port) = writer.outputs.iter().position(|p| p.name == end.port) else { continue };
        for size in writer.functions.iter().filter_map(|f| f.grid_written(&writer.outputs, port)) {
            let GridSize::Extent { input, shape } = size else { continue };
            let ty = writer.inputs[input].ty;
            let (mut ends, mut at) = (entering(&end.instance, writer.inputs[input].name), 0);
            while let Some(&from) = ends.get(at) {
                at += 1;
                found.extend(pipeline.inputs.iter().filter(|i| i.name == from.instance).map(|i| (i, shape)));
                let Some(through) = of(&from.instance) else { continue };
                for p in through.inputs.iter().filter(|p| p.ty == ty) {
                    let more = entering(&from.instance, p.name).into_iter().filter(|e| !ends.contains(e)).collect::<Vec<_>>();
                    ends.extend(more);
                }
            }
        }
    }
    found
}

/// Where the empty value of input node `input`'s type has nothing in the grid `shape` states: the
/// fields of the value the shape follows; none where it has something.
fn unsized_empty(lib: &Library, input: &InputSpec, shape: &Shape) -> Option<Vec<&'static str>> {
    let port: Port = crate::input::stored_type(lib, &input.ty).ok()?;
    let words = crate::input::empty(&port);
    let size = shape.of(&words);
    let follows = |f: &&crate::Field| {
        let other = crate::input::with_fields(&port, Some(words.clone()), &[(f.name.into(), 1.0)]);
        other.is_ok_and(|w| w.is_some_and(|w| shape.of(&w) != size))
    };
    let fields = || port.stored.map_or(&[][..], |s| s.fields).iter().filter(follows).map(|f| f.name).collect();
    size.contains(&0).then(fields)
}
