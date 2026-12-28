//! The reference of joining ray queries: each asked, the hit with the smallest t kept; of equal t
//! as its knob covering [`query_pair::JOIN`] says; a miss leaves the others' answer.
mod known;

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach};
use crate::nodes::query_pair::{self, In, Out};
use mr_core::{Node, Ray};

/// The queries, and whether of equal t the last's hit is kept.
pub struct Nearest<Q>(Vec<Q>, bool);

impl<Q: Finds> Finds for Nearest<Q> {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let hits: Vec<Hit<O>> = self.0.iter().filter_map(|q| q.find(ray, reach, none)).collect();
        let least = hits.iter().map(|h| h.t).reduce(f32::min)?;
        let mut tied = hits.into_iter().filter(|h| h.t == least);
        if self.1 { tied.last() } else { tied.next() }
    }
}

/// Whether of equal t the last's hit is kept.
pub struct NodeInstance(bool);

#[mr_macros::functions]
impl NodeInstance {
    /// Its query.
    #[function(gives = Out::query)]
    #[inline]
    pub fn query<Q: Finds>(&self, query: impl IntoIterator<Item = Q>) -> Nearest<Q> {
        Nearest(query.into_iter().collect(), self.0)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![ray_query::port(In::query).list()],
        outputs: vec![ray_query::port(Out::query).carries(In::query)],
        knobs: vec![query_pair::JOIN.knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(query_pair::JOIN)], ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance(k.get("queries_at_one_distance") == 1.0))),
        )
    })
}
