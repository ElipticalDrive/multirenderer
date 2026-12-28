//! What the tests of the world's parts plant: a node giving lights alone, and a world of a mesh
//! alone.
use std::sync::Arc;

use mr_core::pipeline::Part as _;
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, Library, OutputRole};
use mr_parts::World;
use mr_parts::edges::the_world::{self, lighting::{lights::{self, Light}, sky::{Lighting, Lights}}, materials::Coloured};

mr_core::roles! { in { lights, query } out { more } }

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

/// Worlds of a mesh in many places, going on value by value: [`Copies`] of a small one, some moving, and
/// [`Ground`], one large mesh standing once, some of its triangles rising. Both on a square of
/// [`PLACES`] places a side, [`APART`] apart about the origin.
struct Copies;
struct Ground;

const PLACES: i32 = 30;
const APART: i32 = 7;

/// The places, by number, each its corner of least x and z.
fn places() -> impl Iterator<Item = (i32, f32, f32)> {
    let at = |v: i32| ((v - PLACES / 2) * APART) as f32;
    (0..PLACES * PLACES).map(move |k| (k, at(k % PLACES), at(k / PLACES)))
}

/// Where the copies stand as of value `value`, in the order of their numbers.
pub fn placed(value: u32) -> Vec<[f32; 3]> {
    places().map(|(k, x, z)| [x, 0.0, z + if k % 5 == 0 { 0.5 * (value % 9) as f32 } else { 0.0 }]).collect()
}

/// The mesh of the copies: within a cube of 3 cells, its two triangles of materials 1 and 2.
fn small() -> Vec<u32> {
    let corners = [[0.25f32, 0.25, 0.25, 2.75, 0.5, 0.5, 1.5, 2.75, 1.5], [0.25, 0.25, 2.75, 2.75, 0.25, 2.5, 1.5, 2.75, 1.5]];
    corners.iter().zip(1u32..).flat_map(|(c, m)| c.map(f32::to_bits).into_iter().chain([m])).collect()
}

/// The ground's triangles as of value `value`, each its corners.
pub fn ground(value: u32) -> Vec<[f32; 9]> {
    let high = |k: i32| if k % 4 == 0 { 0.5 + 0.25 * (value % 9) as f32 } else { 0.5 };
    places().map(|(k, x, z)| [x + 0.25, 0.25, z + 0.25, x + 9.75, high(k), z + 0.5, x + 0.5, 0.75, z + 6.75]).collect()
}

macro_rules! planted_meshes {
    ($($world:ident $mesh:expr, $instances:expr;)*) => {$(
        impl Coloured for $world {
            const COLOURS: &'static [[f32; 3]] = &[[0.75, 0.25, 0.5], [0.25, 0.75, 0.375]];
        }
        impl Lighting for $world {
            const LIGHTS: Lights = Lights { sky: [0.0, 0.0, 1.0], sides: [0.5, 0.625, 0.75, 0.25, 0.875, 0.375] };
            const AMBIENT: Light = Light::ambient([1.0; 3], 0.5);
        }
        impl the_world::Own for $world {
            const SUN_SIZE: f64 = 0.0;
            const TRIANGLES: Option<mr_parts::NewFeed> = Some($mesh);
            const INSTANCES: mr_parts::NewFeed = $instances;
        }
    )*};
}

planted_meshes! {
    Copies |_| Box::new(small), |_| {
        let mut value = 0;
        Box::new(move || {
            value += 1;
            placed(value).iter().flat_map(|[x, y, z]| [1.0, 0.0, 0.0, *x, 0.0, 1.0, 0.0, *y, 0.0, 0.0, 1.0, *z]).map(f32::to_bits).collect()
        })
    };
    Ground |_| {
        let mut value = 0;
        Box::new(move || {
            value += 1;
            ground(value).iter().zip(0u32..).flat_map(|(c, k)| c.map(f32::to_bits).into_iter().chain([1 + k % 2])).collect()
        })
    }, the_world::meshes::in_place;
}

/// The world [`Copies`] states, and the one [`Ground`] does.
pub fn copies_and_ground() -> [World; 2] {
    [the_world::world::<Copies>("Copies of a mesh.", &[]), the_world::world::<Ground>("A large mesh.", &[])]
}

/// What a heuristic says, its value of number `serial`: the box from `lo` to `hi` matters, and nothing
/// else is needed.
pub fn matters(serial: u32, lo: [i32; 3], hi: [i32; 3]) -> Vec<u32> {
    use the_world::world_state::{Entry, Mark, State};
    let entry = |lo, hi, mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 };
    let entries = vec![entry(lo, hi, Mark::Wanted), entry([i32::MIN; 3], [i32::MAX; 3], Mark::LetGo)];
    State { serial, entries, ..State::default() }.words()
}

/// What a side wants, its value of number `serial`: the box from `lo` to `hi`.
pub fn wants(serial: u32, lo: [i32; 3], hi: [i32; 3]) -> Vec<u32> {
    use the_world::world_state::{Entry, Mark, State};
    let entries = vec![Entry { lo, hi, info: 0, priority: 0.0, mark: Mark::Wanted, as_of: 0 }];
    State { serial, entries, ..State::default() }.words()
}
