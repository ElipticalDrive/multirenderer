//! The reference of joining two ray queries: both asked, the hit with the smaller t kept; of
//! equal t as its knob covering [`query_pair::JOIN`] says; a miss of one gives the other's answer.
mod known;

use crate::edges::ray_query::{self, Finds, Hit, Members, Reach};
use crate::nodes::query_pair;
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole, Ray};

mr_core::roles! { in { first, second } out { query } }

/// The two queries, and whether of equal t the second's hit is kept.
pub struct Both<A, B>(A, B, bool);

impl<A: Finds, B: Finds> Finds for Both<A, B> {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        let hits = [self.0.find(ray, reach, none), self.1.find(ray, reach, none)];
        let mut best: Option<Hit<O>> = None;
        for h in hits.into_iter().flatten() {
            if best.is_none_or(|b| h.t < b.t || (h.t == b.t && self.2)) {
                best = Some(h);
            }
        }
        best
    }
}

/// Whether of equal t the second's hit is kept.
pub struct Node(bool);

/// Its query, for scalar code built together (each query compiled in where the build gives it
/// as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn query<A, B>(node: &Node, first: A, second: B) -> Both<A, B> {
    Both(first, second, node.0)
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (a, b) = (ray_query::input(io, In::first), ray_query::input(io, In::second));
        ray_query::put(io, Out::query, query(self, a, b));
    }
}

pub type Is<'s> = query_pair::QueryPair<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![ray_query::port(In::first), ray_query::port(In::second)],
        outputs: vec![ray_query::port(Out::query).carries(In::first).carries(In::second)],
        knobs: vec![query_pair::JOIN.knob(0.0)],
        functions: vec![FnDecl {
            reads: vec![In::first.read(Access::Calls), In::second.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("query", Domain::Open)
        }],
        code: vec![("scalar", concat!(module_path!(), "::{query}"))],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(query_pair::JOIN)], ..Default::default() },
        ..Component::new(
            "Reference: of two ray queries' hits the nearer, the first's of equal ones.",
            mr_core::node_maker(|k| Box::new(Node(k.get("join") == 1.0))),
        )
    }
}
