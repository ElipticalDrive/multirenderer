//! A node type laid out with its nodes in its directory, which the tests of the build read and
//! `added_parts` adds to a copy of the tree: nodes giving the probe value.
use crate::edges::probe_edge::ProbeValue;
use mr_core::MetaField;

mr_core::node_type! {
    ProbeLaid: "Gives the probe value, its node instances lying in its directory.";
    takes {}
    gives { value: ProbeValue }
    fields: &[
        MetaField::IS_COMPARED,
        MetaField { name: "made", doc: "How its value is made.", subtype: true, ..MetaField::NONE },
    ],
}
