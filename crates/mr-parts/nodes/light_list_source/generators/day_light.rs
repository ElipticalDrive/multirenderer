//! The sun of an hour of a day as the one light of a list, a direction light of the angular size
//! `sun_size` (radians, 0: hard shadows), the same each run: its direction by the plain
//! solar-position rule of [`crate::edges::the_world::lighting::lights::day`] (knobs `hour`,
//! `latitude`, `day`; +x east, +y up, +z south). With s the sine of its elevation, its strength is
//! smooth(0, 0.1, s) times the colour (1, 0.5, 0.2) turning white (1, 1, 1) by smooth(0, 0.5, s)
//! (smooth: the smooth step of `day::smooth`): 0 at and below the horizon, rising to full and white
//! by an elevation of 30 degrees, reddish while low.
//!
//! Below the horizon the direction handed over is the sun's mirrored in the horizon plane (its
//! up coordinate taken as |s|): a unit vector, never pointing down and never NaN (the sun at
//! the nadir hands over the zenith), the same as the sun's own on the horizon, so continuous
//! across it. The takers are safe with it: its strength is 0 there, so the direct term
//! (strength times n . toward times the share seen) is 0 whatever the direction, and a shadow
//! ray cast along it is an ordinary ray upwards.
use std::sync::Arc;

use crate::edges::the_world::lighting::lights::{self, day::{self, Day}};
use crate::nodes::light_list_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, OutputRole};

struct NodeInstance(Day, f32);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<lights::Value>(Out::lights, Arc::new(vec![day::sun_light(&self.0, self.1)]));
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![crate::edges::the_world::port(Out::lights).gives("lighting.lights")],
        knobs: day::knobs(Day { hour: 12.0, latitude: 45.0, day: 80.0 }).into_iter().chain([day::size_knob(0.0)]).collect(),
        functions: vec![FnDecl {
            writes: vec![Out::lights.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("lights", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance(Day::of(k), k.get("sun_size") as f32))),
        )
    }
}

#[cfg(test)]
#[path = "../tests/day_light.rs"]
mod tests;
