//! A probe of world states for the checks of nodes: per pixel a random cell and what the
//! state says of it ([`Sample`]), so two states compare by what they say, however their boxes are
//! cut. Each fifth of the pixels asks twice as far around the origin as the one before, the nearest
//! up to `range` cells: a state may be about the few cells of a small world and about all that
//! is around it. `seed` chooses the cells.
use crate::edges::{
    camera_data,
    field,
    the_world::world_state::{self, Sample},
};
use crate::random::hash;
use crate::setting;
use crate::nodes::state_samples::{In, Out};
use mr_core::{Node, InputRole};

struct NodeInstance {
    seed: u32,
    range: u32,
}

impl NodeInstance {
    /// The cell asked at index `i`.
    fn cell(&self, i: u32) -> [i32; 3] {
        let (s, range) = (hash(self.seed), self.range << (i % 5));
        [0, 1, 2].map(|a| (hash(s ^ (3 * i + a)) % (2 * range)) as i32 - range as i32)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The samples, row by row.
    #[function(gives = Out::samples)]
    fn samples(&self, extent: [u32; 2], state: &world_state::Value) -> impl Fn([u32; 2]) -> Sample {
        let place = move |px: [u32; 2]| px[1] * extent[0] + px[0];
        let cells: Vec<_> = (0..extent[0] * extent[1]).map(|i| self.cell(i)).collect();
        let all = Sample::of(state.state().as_ref(), &cells);
        move |px| all[place(px) as usize]
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![world_state::port(In::state), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![
            setting::seed(1.0, "which cells"),
            setting::size("range", 12.0, (1.0, 65536.0), "the nearest cells sampled lie within this many of the origin"),
        ],
        probes: Some(0),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, range: k.get("range") as u32 })),
        )
    })
}
