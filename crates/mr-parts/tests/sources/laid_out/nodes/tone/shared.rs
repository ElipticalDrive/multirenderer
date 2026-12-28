//! What the pipeline's nodes of the type share.
use mr_core::{Node, DynInstance, FnDecl, Io};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out},
};

struct NodeInstance(fn(f32) -> f32);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        field::map::run(self, io, (In::colour, Out::colour), |instance, _, _, c: &Rgb| Rgb(c.map(instance.0)));
    }
}

/// A node taking each channel through `f`, by the function `name`.
pub fn by_channel(name: &'static str, f: fn(f32) -> f32) -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        functions: vec![FnDecl { apis: vec!["scalar"], ..field::map::function(name, In::colour, In::view, Out::colour, &camera_data::PIXELS) }],
        doc: "",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(NodeInstance(f))))
    }
}
