//! Worlds of a mesh in many places that go on value by value, and the pipeline whose view goes through
//! one, its storage of the meshes holding all of it or what lies about the view: what the tests of
//! the world's parts and of far machines share.
use mr_core::BuiltPipeline;
use mr_parts::boxes::Cuboid;
use mr_parts::edges::the_world::{self, lighting::{lights::Light, sky::{Lighting, Lights}}, materials::Coloured};
use mr_parts::{Fed, World};
use mr_testing::{built, set_field};

mr_core::roles! { in { query } }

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

/// The voxels of the world and its mesh joined, each storage wired from the one world input; with
/// `mesh` alone the mesh's query, with `cells` alone the cells'.
pub fn both_shown(mesh: bool, cells: bool) -> BuiltPipeline {
    use mr_parts::parts::{
        ChangesMeshes, ChangesVolume, FaintestLights, QueryHits, QueryPair, Shading, TrianglesQuery,
        ViewCamera, ViewReaches, VolumeQuery,
    };
    built(|s| {
        let view = s.input("camera data").named("view").field("w", 64).field("h", 40);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        prim.camera(cam.camera);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        let of_cells = cells.then(|| {
            let (store, walk) = (s.add(ChangesVolume::DenseGrid).named("store"), s.add(VolumeQuery::Dda).named("walk"));
            store.changes(world);
            walk.volume(store.volume);
            walk.query
        });
        let of_mesh = mesh.then(|| {
            let (meshes, tris) = (s.add(ChangesMeshes::MeshLists).named("meshes"), s.add(TrianglesQuery::TriangleBvh).named("tris"));
            meshes.changes(world);
            tris.triangles(meshes.triangles);
            tris.instances(meshes.instances);
            tris.query
        });
        match (of_cells, of_mesh) {
            (Some(a), Some(b)) => {
                let join = s.add(QueryPair::QueryJoin).named("join");
                join.instance().read_each(In::query, [a, b]);
                prim.query(join.query);
            }
            (a, b) => _ = prim.query(a.or(b).expect("one of them")),
        }
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    })
}

/// How far the view of [`walked`] reaches, and the pixels it has.
const REACH: i32 = 14;
pub const PIXELS: [u32; 2] = [48, 30];

/// The world's mesh seen from near, its storage the node `storage`; where `parts` it wants what the
/// input node `matters` names. What the storage holds is given too.
pub fn walked(storage: &str, parts: bool, gpu: bool) -> BuiltPipeline {
    let mut g = both_shown(true, false);
    set_field(&mut g, "view", "fov", Some(70.0));
    mr_testing::instance_mut(&mut g, "view_reach").knobs.push(("distance".into(), f64::from(REACH)));
    let meshes = mr_testing::instance_mut(&mut g, "meshes");
    *meshes = mr_testing::instance_of("meshes", storage);
    if parts {
        meshes.knobs.push(("strategy".into(), 1.0));
        g.inputs.push(mr_testing::input_instance("matters", "world state", &[]));
        g.edges.push(mr_testing::link("matters", "meshes.heuristic"));
    }
    mr_testing::show(&mut g, "triangles", "meshes.triangles");
    mr_testing::show(&mut g, "instances", "meshes.instances");
    if gpu {
        // The query is asked in the code of the hits.
        mr_testing::on_gpu(&mut g, |n| ["cam", "prim", "shade"].contains(&n.id.as_str()));
    }
    g
}

/// Where the view of [`walked`] stands at step `step`, and the box it reaches.
fn stands(step: u32) -> ([i32; 3], Cuboid) {
    let eye = [9 * step as i32 - 30, 4, 5 * step as i32 - 20];
    (eye, (eye.map(|c| c - REACH - 1), eye.map(|c| c + REACH + 1)))
}

/// Sets the view of `p`, a pipeline of [`walked`], where it stands at step `step`; and where it wants
/// what is named, that the box it gives matters: what the view reaches.
pub fn goes_to(p: &mut Fed, step: u32) -> Cuboid {
    let (eye, at) = stands(step);
    if let Ok(element) = p.input_element("matters").cloned() {
        p.set_input("matters", &element, matters(step + 1, at.0, at.1)).unwrap();
    }
    let to = [eye[0] + 6, eye[1] - 3, eye[2] + 5];
    for (field, v) in ["x", "y", "z", "tx", "ty", "tz"].into_iter().zip(eye.into_iter().chain(to)) {
        p.set_input_field("view", field, f64::from(v)).unwrap();
    }
    at
}
