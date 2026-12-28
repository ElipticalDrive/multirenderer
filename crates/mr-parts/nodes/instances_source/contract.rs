//! Makes instances.
use crate::edges::the_world::meshes::instances;
use mr_core::MetaField;

mr_core::node_type! {
    InstancesSource: "Makes instances.";
    takes {}
    gives { instances: instances::Value }
    fields: &[MetaField::IS_SOURCE],
}
