//! A pipeline making its picture for a second view of its own, of another size than the one it is
//! handed: what the step closing a chain of post effects brings back to the view's size.
use mr_core::pipeline::{EdgeSpec, End};
use mr_core::{BuiltPipeline, Node, Domain, DynInstance, FnDecl, Io, KnobDecl, InputRole, Library, OutputRole, Port};

mr_core::roles! { in { view } out { view } }

/// The planted node, and the id of its node instance in [`scaled`].
pub const SCALED: &str = "scaled_view";

/// How many times as large along each side its output is.
struct NodeInstance(f64, Port, [usize; 2]);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = self.1.stored.expect("stored");
        let value = io.read_value(In::view).expect("its view");
        let mut words = (stored.upload)(value);
        self.2.iter().for_each(|&k| words[k] = (f64::from(words[k]) * self.0) as u32);
        io.write_value(Out::view, (stored.download)(&words, None, stored.held));
    }
}

/// `pipeline`, its one view of a size read by a planted node ([`SCALED`]) alone, which gives all
/// that read it one `by` times as large, else the same; and the library holding that node.
pub fn scaled(pipeline: &BuiltPipeline, by: f64) -> (Library, BuiltPipeline) {
    let mut lib = mr_parts::library();
    let sizes = mr_parts::dimensions();
    let view = pipeline.inputs.iter().find_map(|i| {
        let port = mr_core::input::stored_type(&lib, &i.ty).ok()?;
        let fields = sizes.iter().find(|d| d.ty == port.ty)?.fields;
        Some((i.name.clone(), port, fields))
    });
    let (view, port, fields) = view.expect("a view of a size");
    let port = Port { name: "view", ..port };
    let words = fields.map(|f| port.stored.expect("stored").fields.iter().find(|x| x.name == f).expect("a field").word);
    let instance = move || {
        let made = port.clone();
        Node {
            inputs: vec![port.clone()],
            outputs: vec![port.clone().carries(In::view)],
            knobs: vec![KnobDecl { name: "by", default: Some(1.0), doc: "planted", ..KnobDecl::NONE }],
            functions: vec![FnDecl {
                reads: vec![In::view.read(mr_core::Access::AtAny)],
                writes: vec![Out::view.write(mr_core::Out::One)],
                apis: vec!["scalar"],
                ..FnDecl::new("scaled", Domain::Once)
            }],
            doc: "Planted: the view it reads, its size multiplied.",
            ..Node::new(mr_core::instance_maker(move |k| Box::new(NodeInstance(k.get("by"), made.clone(), words))))
        }
    };
    lib.nodes_mut().push((SCALED, mr_core::node_maker(instance)));
    let mut g = pipeline.clone();
    g.edges.iter_mut().filter(|e| e.from.instance == view).for_each(|e| e.from = End { instance: SCALED.into(), port: "view".into() });
    let mut instance = crate::instance_of(SCALED, SCALED);
    instance.knobs.push(("by".into(), by));
    g.instances.push(instance);
    g.edges.push(EdgeSpec { from: End { instance: view, port: mr_core::pipeline::INPUT_PORT.into() }, ..crate::link("a.a", &format!("{SCALED}.view")) });
    (lib, g)
}
