//! The reference of joining ray queries: each asked, the hit with the smallest t kept; of equal t
//! as its knob covering [`query_pair::JOIN`] says; a miss leaves the others' answer.
mod known;

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach, listed::Queries};
use crate::nodes::query_pair;
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, PortRole, Ray};

mr_core::roles! { in { query } out { query } }

/// The queries, and whether of equal t the last's hit is kept.
pub struct Nearest<L>(L, bool);

impl<L: Queries> Finds for Nearest<L> {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let mut hits: Vec<Hit<O>> = vec![];
        self.0.each(ray, reach, none, &mut |h| hits.push(h));
        let least = hits.iter().map(|h| h.t).reduce(f32::min)?;
        let mut tied = hits.into_iter().filter(|h| h.t == least);
        if self.1 { tied.last() } else { tied.next() }
    }
}

/// The queries it reads, and whether of equal t the last's hit is kept.
pub struct NodeInstance(Vec<PortRole>, bool);

/// Its query, for scalar code built together (each query compiled in where the build gives it
/// as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn query<L>(instance: &NodeInstance, queries: L) -> Nearest<L> {
    Nearest(queries, instance.1)
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let queries: Vec<_> = self.0.iter().map(|q| ray_query::input(io, *q)).collect();
        ray_query::put(io, Out::query, query(self, queries));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![ray_query::port(In::query).list()],
        outputs: vec![ray_query::port(Out::query).carries(In::query)],
        knobs: vec![query_pair::JOIN.knob(0.0)],
        functions: vec![FnDecl {
            reads: vec![In::query.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("query", Domain::Open)
        }],
        code: vec![("scalar", concat!(module_path!(), "::{query}"))],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(query_pair::JOIN)], ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance(k.members_read(In::query), k.get("queries_at_one_distance") == 1.0))),
        )
    }
}
