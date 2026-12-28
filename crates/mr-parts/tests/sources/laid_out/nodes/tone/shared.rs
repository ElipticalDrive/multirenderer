//! What the pipeline's nodes of the type share.
use mr_core::{InputRole, Node};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out},
};

struct NodeInstance(fn(f32) -> f32);

#[mr_parts::functions]
impl NodeInstance {
    /// Each pixel's colour, channel by channel.
    #[function(gives = Out::colour)]
    fn mapped(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        move |px| Rgb(colour(px).map(self.0))
    }
}

/// A node taking each channel through `f`.
pub fn by_channel(f: fn(f32) -> f32) -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        doc: "",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(NodeInstance(f))))
    })
}
