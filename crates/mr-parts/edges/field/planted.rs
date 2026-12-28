//! A node over the items of a list, planted (compiled only with the feature `planted`, which the
//! crate's own tests turn on): written from its signature with a sink of each kind and a value
//! returned, asking a table ([`once`]). In no list of the library; `linked.rs` adds it.
use crate::planted::{Count, once::{self, Pick}};
use crate::{formed::Items, list};
use mr_core::{Combined, Emitted, KnobShape, Nearest, Node, Port, Role, Unique};

use super as field;

mr_core::roles! { in { set, table } out { left, near, once, sum, odd } }

impl mr_core::TakesEdge<{ In::set as usize }> for In {
    type Edge = list::Value<Count>;
}
impl mr_core::TakesEdge<{ In::table as usize }> for In {
    type Edge = once::Value;
}
impl mr_core::GivesEdge<{ Out::left as usize }> for Out {
    type Edge = list::Value<Count>;
}
impl mr_core::GivesEdge<{ Out::near as usize }> for Out {
    type Edge = field::Value<Count>;
}
impl mr_core::GivesEdge<{ Out::once as usize }> for Out {
    type Edge = field::Value<Count>;
}
impl mr_core::GivesEdge<{ Out::sum as usize }> for Out {
    type Edge = field::Value<Count>;
}
impl mr_core::GivesEdge<{ Out::odd as usize }> for Out {
    type Edge = list::Value<Count>;
}

/// The extents of the grids `near`, `once` and `sum`.
pub const NEAR: KnobShape = KnobShape::new("near", |_| [4, 2]);
pub const ONCE: KnobShape = KnobShape::new("once", |_| [9, 1]);
pub const SUM: KnobShape = KnobShape::new("sum", |_| [3, 1]);

pub struct Sorted;

#[mr_macros::functions]
impl Sorted {
    /// Of item `i`, worth v, of n: n - i returned; i + 1 into `near` at the cell of v modulo the
    /// grid, its distance v / 8, so that equally near ones meet; what the table gives of v into
    /// `once` at i; v into `sum` at v % 3; an odd v and its i into `odd`.
    #[inline]
    #[function(gives = (Out::left, Out::near, Out::once, Out::sum, Out::odd))]
    pub fn sorted(
        &self,
        extent: [u32; 2],
        table: impl Pick,
        set: impl Items<Count>,
    ) -> impl Fn(usize, &mut Nearest<Count>, &mut Unique<Count>, &mut Combined<Count>, &mut Emitted<Count>) -> Count {
        let n = set.count() as u32;
        let item = set.own();
        move |i, near, once, sum, odd| {
            let (Count(v), i) = (item(i), i as u32);
            near.put([v % extent[0], v / extent[0] % extent[1]], (v / 8) as f32, Count(i + 1));
            once.put(i, Count(table.pick(v)));
            sum.put(v % 3, Count(v));
            if v % 2 == 1 {
                odd.extend([Count(v), Count(i)]);
            }
            Count(n - i)
        }
    }
}

/// A list of counts at the role `role`.
pub fn list(role: impl Role) -> Port {
    list::port::<Count>(role).code("scalar", list::CODE)
}

pub fn node() -> Node {
    Sorted::node("scalar", Node {
        inputs: vec![list(In::set), once::port(In::table, "scalar")],
        outputs: vec![
            list(Out::left),
            field::port::<Count>(Out::near).sized(mr_core::GridSize::Knobs(&NEAR)),
            field::port::<Count>(Out::once).sized(mr_core::GridSize::Knobs(&ONCE)),
            field::port::<Count>(Out::sum).sized(mr_core::GridSize::Knobs(&SUM)),
            list(Out::odd),
        ],
        doc: "Planted: items sorted into every kind of sink.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Sorted)))
    })
}
