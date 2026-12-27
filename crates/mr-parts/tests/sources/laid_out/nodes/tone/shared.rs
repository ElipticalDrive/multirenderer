//! What the program's nodes of the type share.
use mr_core::{Component, DynNode, FnDecl, Io};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out},
};

struct Node(fn(f32) -> f32);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        field::map::run(self, io, (In::colour, Out::colour), |node, _, _, c: &Rgb| Rgb(c.map(node.0)));
    }
}

/// A node taking each channel through `f`, by the function `name`.
pub fn by_channel(name: &'static str, f: fn(f32) -> f32) -> Component {
    Component {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        functions: vec![FnDecl { apis: vec!["scalar"], ..field::map::function(name, In::colour, In::view, Out::colour, &camera_data::PIXELS) }],
        ..Component::new("", mr_core::node_maker(move |_| Box::new(Node(f))))
    }
}
