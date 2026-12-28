//! Case `ray_touches_cell` left free is free of each ray, with planted queries of cells.
use crate::edges::{
    ray_query::{
        self, Contact, Finds, Hit, Members, Reach, Rules,
        mixed_tests::{Resolve, free_of_each_ray, like, resolved},
    },
    voxel_volume,
};
use mr_core::{Node, DynInstance, Io, Knobs, Ray};

mr_core::roles! { in { volume } out { query } }

/// Cells met by one of two rules, touched or stepped through, per ray.
struct Contacts(Vec<ray_query::Cell>, Resolve);

impl Finds for Contacts {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let contact = [Contact::Touch, Contact::Step];
        resolved(self.1, ray, |mode| ray_query::nearest_cell_in(&self.0, ray, reach, Rules { contact: contact[mode], ..Rules::default() }, none))
    }
}

/// A node giving [`Contacts`]; how their contact is resolved.
struct NodeInstance(Resolve);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.read(In::volume);
        ray_query::put(io, Out::query, Contacts(super::filled(volume), self.0));
    }
}

fn mixed(_: &Knobs) -> Box<dyn DynInstance> {
    Box::new(NodeInstance(Resolve::Mixed))
}

fn off(_: &Knobs) -> Box<dyn DynInstance> {
    Box::new(NodeInstance(Resolve::Off))
}

fn planted(new: fn(&Knobs) -> Box<dyn DynInstance>, mode: &'static str) -> Node {
    like(super::node(), new, "ray_touches_cell", mode)
}

#[test]
fn a_free_contact_allows_each_ray_its_own_mode_and_no_answer_of_none() {
    free_of_each_ray::<crate::nodes::volume_query::VolumeQuery<'static>>(|| planted(mixed, "either_is_hit"), [|| planted(mixed, "touched_is_hit"), || planted(mixed, "entered_is_hit")], || planted(off, "either_is_hit"));
}
