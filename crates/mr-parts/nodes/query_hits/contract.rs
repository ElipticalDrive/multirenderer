//! A ray query seen through a camera: the hit of each sample of a view. A node whose rays are
//! not the camera's own through the pixels' centres gives the camera whose they are, `camera`:
//! the hit of a pixel lies at its `t` along that one's ray.
use crate::edges::{camera, camera_data, ray_query, view_reach};
use mr_core::MetaField;

mr_core::node_type! {
    QueryHits: "A ray query seen through a camera: the hit of each sample of a view.";
    takes { camera: camera::Value, query: ray_query::Value, view: camera_data::View, view_reach: view_reach::Value }
    gives { hits: ray_query::laid::Value }
    roles { camera: camera::Value }
    of { hits: [query] }
    cases { camera::EDGE }
    fields: &[MetaField::IS_COMPARED],
}
