//! What of a world is seen, as a state a strategy may read: a heuristic of what matters, and no
//! wish. The aligned cubes of `side` cells a side holding a cell that is seen, each once, marked
//! [`Mark::Seen`], nearest first, its priority 1 / (1 + the distance at which it is first come into).
//!
//! A cell is seen where the ray of a sample of the view runs through it (through more than a
//! point) before it leaves the first cell that hides, or goes farther than the view's `view_reach`. A cell hides
//! where it is not empty and, where the source tells what it gave (`told`), lies in a box given: what stands in
//! the place of a part not there yet hides nothing, and neither does a place nothing stands in. Where
//! nothing is told the volume alone says it.
//!
//! What a node reads more to say what is seen (lights, what mirrors) is another optional input
//! of the type. Its nodes share how they are declared and run ([`node`]), what hides
//! ([`Scene`]) and how what is seen is said ([`Seen`]).
pub(super) use std::collections::HashMap;

pub(super) use crate::edges::{
    camera::{self, Camera},
    camera_data::{self, View},
    the_world::world_state::{self, Entry, Mark, State},
    voxel_volume::{self, VoxelVolume},
};
pub(super) use mr_core::{
    Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, KnobDecl, Knobs, MetaField,
    OutputRole, Read, Spacing, Write,
};

mr_core::node_type! {
    WorldSight: "What of a world is seen from a view: the boxes its rays run through up to what hides the rest, the nearest first.";
    takes { camera: camera::Value, view: View, volume: voxel_volume::Value }
    roles { told: world_state::Value }
    gives { seen: world_state::Value }
    of { seen: [volume] }
    fields: &[MetaField::IS_COMPARED],
}

/// What a node looks at in one run.
pub struct Scene<'a, C: ?Sized, V: ?Sized> {
    pub camera: &'a C,
    /// The view's width and height.
    pub screen: [u32; 2],
    pub volume: &'a V,
    /// How far along a ray things are seen.
    pub reach: f32,
    given: Option<Given<'a>>,
}

impl<C: ?Sized, V: VoxelVolume + ?Sized> Scene<'_, C, V> {
    /// Whether `cell` hides what is behind it.
    pub fn hides(&mut self, cell: [i32; 3]) -> bool {
        self.volume.material(cell) != 0 && self.given.as_mut().is_none_or(|g| g.holds(cell))
    }
}

/// The boxes a source gave, found by cell: those meeting an aligned cube are sought once, when a cell of it
/// is first asked.
struct Given<'a> {
    boxes: Vec<&'a Entry>,
    near: HashMap<[i32; 3], Vec<&'a Entry>>,
}

/// The side of those cubes as a shift.
const NEAR: u32 = 5;

impl<'a> Given<'a> {
    fn of(told: &'a State) -> Given<'a> {
        Given { boxes: told.entries.iter().filter(|e| e.mark == Mark::Given).collect(), near: HashMap::new() }
    }

    fn holds(&mut self, cell: [i32; 3]) -> bool {
        let cube = cell.map(|c| c >> NEAR);
        let meets = |e: &&Entry| (0..3).all(|a| e.lo[a] >> NEAR <= cube[a] && cube[a] <= (e.hi[a] - 1) >> NEAR);
        let near = self.near.entry(cube).or_insert_with(|| self.boxes.iter().copied().filter(meets).collect());
        near.iter().any(|e| e.holds(cell))
    }
}

/// The cubes seen so far, each with the least distance at which a ray comes into it.
pub struct Seen {
    /// The side of a cube, in cells.
    pub side: i32,
    cubes: HashMap<[i32; 3], f32>,
}

impl Seen {
    /// The cube holding `cell`, by its coordinates in cubes.
    pub fn cube_of(&self, cell: [i32; 3]) -> [i32; 3] {
        cell.map(|c| c.div_euclid(self.side))
    }

    /// A ray comes into `cube` at the distance `t`.
    pub fn comes_into(&mut self, cube: [i32; 3], t: f32) {
        let least = self.cubes.entry(cube).or_insert(t);
        *least = least.min(t);
    }

    /// The state of number `serial` saying it, made of what the source told by its value `as_of`.
    fn state(self, serial: u32, as_of: u32) -> State {
        let mut cubes: Vec<_> = self.cubes.into_iter().collect();
        cubes.sort_by(|(a, s), (b, t)| s.total_cmp(t).then_with(|| [a[2], a[1], a[0]].cmp(&[b[2], b[1], b[0]])));
        let entry = |(cube, t): ([i32; 3], f32)| {
            // A cube at the end of the numbers a cell has ends there.
            let lo = cube.map(|c| c.saturating_mul(self.side));
            Entry { lo, hi: cube.map(|c| c.saturating_add(1).saturating_mul(self.side)), info: 0, priority: 1.0 / (1.0 + t), mark: Mark::Seen, as_of }
        };
        State { serial, as_of, entries: cubes.into_iter().map(entry).collect(), ..State::default() }
    }
}

/// How a node looks: the cubes its rays come into, told to `seen`.
pub trait Looks: Send + Sync + 'static {
    fn look<C: Camera + ?Sized, V: VoxelVolume + ?Sized>(&self, scene: &mut Scene<C, V>, seen: &mut Seen);
}

/// The node instance of a node looking as `L`.
pub struct NodeInstance<L> {
    looks: L,
    side: i32,
    reach: f32,
    /// The states said so far.
    said: u32,
}

impl<L: Looks> NodeInstance<L> {
    /// Its state's words, for scalar code built together (camera and volume compiled in where the
    /// build gives them as their providers' own values) and its node's own `call` alike.
    #[inline]
    pub fn look<C: Camera + ?Sized, V: VoxelVolume + ?Sized>(
        instance: &mut Self, camera: &C, view: &View, volume: &V, told: Option<&world_state::Value>, words: &mut Vec<u32>,
    ) {
        let told = told.and_then(world_state::Value::state);
        let mut scene = Scene { camera, screen: [view.w, view.h], volume, reach: instance.reach, given: told.as_ref().map(Given::of) };
        let mut seen = Seen { side: instance.side, cubes: HashMap::new() };
        instance.looks.look(&mut scene, &mut seen);
        instance.said = instance.said.wrapping_add(1);
        words.extend(seen.state(instance.said, told.map_or(0, |t| t.serial)).words());
    }
}

impl<L: Looks> DynInstance for NodeInstance<L> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (camera, volume) = (camera::open(io.read(In::camera)), voxel_volume::open(io.read(In::volume)));
        let mut words = vec![];
        NodeInstance::look(self, camera, io.read(In::view), volume, io.read_if(In::told), &mut words);
        io.write(Out::seen, world_state::collect(words));
    }
}

/// The side of the boxes said: the finer, the less is said to be seen that is not, and the more
/// boxes there are.
const SIDE: KnobDecl = KnobDecl {
    name: "side",
    default: Some(32.0),
    doc: "The side in cells of the boxes said to be seen: smaller says it more exactly, by more boxes.",
    range: Some((1.0, 1024.0)),
    step: 1.0,
    spacing: Spacing::Logarithmic,
    ..KnobDecl::NONE
};

/// A node of the type stating itself as `doc`, its code per API it runs in (the scalar its
/// node instance's [`NodeInstance::look`]), looking as `looks` makes of its knobs, which are
/// `knobs` and the type's own.
pub fn node<L: Looks>(
    code: Vec<(&'static str, &'static str)>,
    knobs: Vec<KnobDecl>,
    looks: fn(&Knobs) -> L,
) -> Node {
    let reads = vec![
        In::camera.read(Access::Calls),
        In::view.read(Access::AtAny),
        In::volume.read(Access::Calls),
        In::told.read(Access::AtAny),
        Read::State,
    ];
    Node {
        inputs: vec![camera::port(In::camera), camera_data::port(In::view), voxel_volume::port(In::volume), world_state::port(In::told).optional()],
        outputs: vec![world_state::port(Out::seen)],
        knobs: std::iter::once(SIDE).chain(knobs).collect(),
        functions: vec![FnDecl {
            reads,
            writes: vec![Write::State, Out::seen.write(mr_core::Out::Emit)],
            apis: code.iter().map(|(api, _)| *api).collect(),
            ..FnDecl::new("look", Domain::Once)
        }],
        code,
        ..Node::new(
            mr_core::instance_maker(move |k| Box::new(NodeInstance { looks: looks(k), side: k.get("side") as i32, reach: camera_data::far(k), said: 0 })),
        )
    }
}
