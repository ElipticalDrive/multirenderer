//! One ray query of a list of them.
use crate::edges::{ray_query, the_world::meshes::triangles};
use mr_core::{Case, MetaField, Mode};

/// Which of the queries' hits at equal t is kept: the earlier query's wins, or the later's.
pub const JOIN: Case = Case {
    name: "queries_at_one_distance",
    doc: "of the queries' hits at equal t: 0 the first's of the list, 1 the last's",
    answers: &[Mode { value: 0.0, name: "hit_of_first" }, Mode { value: 1.0, name: "hit_of_last" }],
    any: None,
    made: &[triangles::CROWDED],
};

mr_core::node_type! {
    QueryPair: "One ray query of a list of them: the nearest hit.";
    takes { query: ray_query::Value }
    gives { query: ray_query::Value }
    of { query: [query] }
    cases { JOIN }
    fields: &[MetaField::IS_COMPARED],
}
