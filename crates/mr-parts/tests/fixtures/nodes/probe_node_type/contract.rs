//! A node type the binding tests add to a copy of the tree: nodes giving the probe value, with
//! metadata of its own (a field no other type has, its values its references').
use crate::edges::probe_edge::ProbeValue;
use mr_core::MetaField;

mr_core::node_type! {
    ProbeNodeType: "Gives the probe value.";
    takes {}
    gives { value: ProbeValue }
    fields: &[
        MetaField::IS_REFERENCE,
        MetaField {
            name: "made",
            doc: "How its value is made.",
            subtype: true,
            ..MetaField::NONE
        },
    ],
}
