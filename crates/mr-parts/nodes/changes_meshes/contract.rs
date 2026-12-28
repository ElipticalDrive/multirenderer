//! The meshes of a world kept up to date by their changes, given as whole lists.
use crate::edges::the_world::{
    meshes::{self, instances, triangles},
    strategy, world_state,
};
use mr_core::{Access, Domain, FnDecl, InputRole, MetaField, Node, OutputRole, Port, Read, Write};

mr_core::node_type! {
    ChangesMeshes: "The meshes of a world kept up to date by their changes: of the pieces held, `triangles` is the mesh and `instances` the placements of its copies, each a whole list in the order of the pieces' numbers; `heuristic` says which boxes matter, for a strategy that goes by it.";
    takes { changes: meshes::Value }
    roles { heuristic: world_state::Value }
    gives { triangles: triangles::Value, instances: instances::Value }
    of { triangles: [changes], instances: [changes] }
    fields: &[MetaField::IS_COMPARED],
}

/// The input of the changes: one wish goes back over it for the triangles and the copies alike.
fn changes() -> Port {
    meshes::port(In::changes).strategies(strategy::stated()).goes_on(meshes::CORNERED, "its material's plain colour")
}

/// What every storage of this type is, but for its node instance: function 0 takes the changes in,
/// 1 gives the mesh and 2 its placements.
pub(super) fn storage(node: Node) -> Node {
    let gives = |name, port: Out| FnDecl { reads: vec![Read::State], writes: vec![port.write(mr_core::Out::Emit)], apis: vec!["scalar"], ..FnDecl::new(name, Domain::Once) };
    Node {
        inputs: vec![changes()],
        outputs: vec![triangles::port(Out::triangles).carries(In::changes), instances::port(Out::instances)],
        functions: vec![
            FnDecl { reads: vec![In::changes.read(Access::AtAny), Read::State], writes: vec![Write::State], apis: vec!["scalar"], ..FnDecl::new("update", Domain::Once) },
            gives("triangles", Out::triangles),
            gives("instances", Out::instances),
        ],
        asks: changes().asked_by.map(|by| by().runs),
        ..node
    }
}
