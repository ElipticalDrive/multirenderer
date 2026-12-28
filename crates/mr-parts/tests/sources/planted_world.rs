//! What the tests of the world's parts plant: a node giving lights alone, and a world of a mesh
//! alone.
use std::sync::Arc;

use mr_core::pipeline::Part as _;
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, Library, OutputRole};
use mr_parts::World;
use mr_parts::edges::the_world::{self, lighting::{lights::{self, Light}, sky::{Lighting, Lights}}, materials::Coloured};

mr_core::roles! { in { lights } out { more } }

mr_core::parts! { pub Planted { Lamp = "lamp" } }

/// The lights it reads and a point light the world never had, above the ball in the middle of the
/// tests' world.
struct Lamp;

impl DynInstance for Lamp {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut all = io.read::<lights::Value>(In::lights).to_vec();
        all.push(Light::point([16.0, 22.0, 16.0], [1.0, 0.5, 0.25], 200.0));
        io.write::<lights::Value>(Out::more, Arc::new(all));
    }
}

/// The library with the node instance `lamp`: it reads the lights of a world and gives lights, a
/// value of the lights' own edge type.
pub fn with_lamp() -> Library {
    let mut lib = mr_parts::library();
    let lamp = Node {
        inputs: vec![the_world::port(In::lights).reads("lighting.lights")],
        outputs: vec![lights::port(Out::more)],
        functions: vec![FnDecl {
            reads: vec![In::lights.read(Access::AtAny)],
            writes: vec![Out::more.write(mr_core::Out::One)],
            apis: lib.native_apis(),
            ..FnDecl::new("f", Domain::Once)
        }],
        doc: "The lights of a world and one more.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Lamp)))
    };
    lib.nodes_mut().push((Planted::Lamp.name(), mr_core::node_maker(move || lamp.clone())));
    lib
}

/// A world of a mesh alone: one triangle, no volume stated.
struct MeshAlone;

impl Coloured for MeshAlone {
    /// Of no channel at 0 or 1, so that the texture made of it is not flat.
    const COLOURS: &'static [[f32; 3]] = &[[0.75, 0.25, 0.5]];
}

impl Lighting for MeshAlone {
    const LIGHTS: Lights = Lights { sky: [0.0, 0.0, 1.0], sides: [0.5; 6] };
    const AMBIENT: Light = Light::ambient([1.0; 3], 0.5);
}

impl the_world::Own for MeshAlone {
    const SUN_SIZE: f64 = 0.0;
    const TRIANGLES: Option<mr_parts::NewFeed> = Some(|_| {
        let corners = [6.0f32, 1.0, 6.0, 14.0, 9.0, 4.0, 4.0, 7.0, 14.0];
        let words: Vec<u32> = corners.iter().map(|c| c.to_bits()).chain([1]).collect();
        Box::new(move || words.clone())
    });
}

/// The world [`MeshAlone`] states.
pub fn mesh_alone() -> World {
    the_world::world::<MeshAlone>("A triangle.", &[])
}

/// What a side wants, its value of number `serial`: the box from `lo` to `hi`.
pub fn wants(serial: u32, lo: [i32; 3], hi: [i32; 3]) -> Vec<u32> {
    use the_world::world_state::{Entry, Mark, State};
    let entries = vec![Entry { lo, hi, info: 0, priority: 0.0, mark: Mark::Wanted, as_of: 0 }];
    State { serial, entries, ..State::default() }.words()
}
