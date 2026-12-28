//! A probe of face sets for the checks of nodes, judging them by what they show: one ray
//! per pixel from outside the box of every face's cell (where all is empty), at a random point
//! inside it; the nearest face turned towards the ray, and how many times the set holds it.
//! Order does not show, nor do faces hidden behind others (the edge allows them), but a
//! missing, misplaced or repeated visible face does. Faces only visible from inside closed
//! cavities are not reached. `seed` chooses the rays.
use crate::edges::{
    camera_data,
    faces::{self, Sample},
    field,
};
use crate::nodes::faces_samples::{In, Out};
use crate::{probe, setting};
use mr_core::{InputRole, Node};

pub struct NodeInstance {
    seed: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// What each pixel's ray meets.
    #[function(gives = Out::samples)]
    fn samples(&self, extent: [u32; 2], faces: &faces::Value) -> impl Fn([u32; 2]) -> Sample {
        let probed = probe::Probed::of(probe::seen(faces.iter().map(|f| (f.cell, f.normal, f.material))), self.seed);
        move |px| {
            let probe::Met { t, seen } = probed.sample(px[1] * extent[0] + px[0]);
            Sample { t, cell: seen.cell, normal: seen.normal, material: seen.material.into(), copies: seen.copies }
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![faces::port(In::faces), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![setting::seed(1.0, "which rays")],
        probes: Some(0),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32 })))
    })
}
