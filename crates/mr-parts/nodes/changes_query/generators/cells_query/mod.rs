//! The reference query over changes: the non-empty cells kept in (z, y, x) order, each ray
//! through the edge type's shared reference walk (the nearest box along the ray).
mod known;

use std::collections::BTreeMap;

use crate::edges::{
    ray_query::{self, Allowed, Finds, Hit, Members, Reach, Rules},
    the_world::volume,
};
use crate::nodes::changes_query::{In, Out};
use mr_core::{Node, Ray};

/// The cells, and how a ray meets them where it touches faces, edges or corners.
pub struct Cells(ray_query::Binned, Allowed);

impl Finds for Cells {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        ray_query::nearest_cell_by(&self.0, ray, reach, &self.1, none)
    }
}

/// The cells, keyed (z, y, x); how corner cases are decided.
pub struct NodeInstance(BTreeMap<[i32; 3], u16>, Allowed);

#[mr_macros::functions]
impl NodeInstance {
    /// The changes taken in.
    #[function]
    fn update(&mut self, changes: &volume::Value) {
        for c in changes.iter() {
            let key = [c.cell[2], c.cell[1], c.cell[0]];
            if c.material == 0 {
                self.0.remove(&key);
            } else {
                self.0.insert(key, c.material);
            }
        }
    }
    /// Its query: the cells, in order.
    #[function(gives = Out::query)]
    #[inline]
    pub fn query(&self) -> Cells {
        Cells(self.0.iter().map(|(k, m)| ([k[2], k[1], k[0]], *m)).collect::<Vec<_>>().into(), self.1.clone())
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.0.iter().flat_map(|(k, m)| [k[0] as u32, k[1] as u32, k[2] as u32, *m as u32]).collect()]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let cells = words[0].as_chunks::<4>().0;
        self.0 = cells.iter().map(|w| ([w[0] as i32, w[1] as i32, w[2] as i32], w[3] as u16)).collect();
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![crate::edges::the_world::port(In::changes).reads("volume").passive()],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION)],
        knobs: vec![ray_query::CONTACT.knob(0.0), ray_query::CROSSING.knob(0.0), ray_query::TIE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: Rules::cases(),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(BTreeMap::new(), Allowed::of(k)))))
    })
}

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
