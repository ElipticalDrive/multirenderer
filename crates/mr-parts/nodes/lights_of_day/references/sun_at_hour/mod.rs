//! The reference of lights at a day: the first light of the list is the sun, where it is a direction
//! light, and stands where the solar-position rule has it
//! ([`crate::edges::the_world::lighting::lights::day`]), its angular size its own; every other light,
//! the world's own of any kind, is left as it is. Made of the knobs alone, so made twice it is the
//! same.
use std::sync::Arc;

use crate::edges::the_world::{self, lighting::lights::{self, LightKind, day::{self, Day}}};
use crate::nodes::lights_of_day::{In, Out};
use mr_core::Node;

struct NodeInstance(Day);

#[mr_macros::functions]
impl NodeInstance {
    /// The lights at the day.
    #[function(gives = Out::lights)]
    fn lights(&self, lights: &lights::Value) -> lights::Value {
        match lights.first().filter(|l| l.kind == LightKind::Direction) {
            None => lights.clone(),
            Some(sun) => Arc::new([day::sun_light(&self.0, sun.size)].into_iter().chain(lights[1..].iter().copied()).collect()),
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![the_world::port(In::lights).reads("lighting.lights")],
        outputs: vec![the_world::port(Out::lights).gives("lighting.lights")],
        knobs: day::knobs(day::SHOWN).to_vec(),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(Day::of(k)))))
    })
}
