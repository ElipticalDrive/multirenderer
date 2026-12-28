//! Quadtree discovery over the screen: a tile no ray of which can meet the volume's bounds (as
//! the camera bounds them) is left empty; a single pixel asks the ray query along its ray; any
//! other tile is split into four, given back as children for the next round. Nothing hit:
//! `Hit::miss(gives)`. Work that creates work: its children reach its own tiles by an iterated edge.
//! What the camera sees of the volume's bounds is its state, made once a run (`sight`) and
//! read per tile.
mod known;

use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera},
    field,
    ray_query::{self, Finds, Held, Hit, Members, Reach, laid},
    tiles::{self, Tile},
    voxel_volume::{self, VoxelVolume},
};
use crate::edges::camera_data::{self, View};
use crate::nodes::tiled_hits::{In, Out};
use mr_core::{
    Access, Combine, Emitted, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, Read, Unique, Write,
};

pub struct NodeInstance {
    tmax: f32,
    /// The parts its hits hold.
    held: mr_core::PartBits,
    /// What the camera sees of the volume's bounds, `[x0, y0, x1, y1)` (`sight`).
    seen: [u32; 4],
    version: u64,
}

/// The box's eight corners.
fn corners((lo, hi): ([i32; 3], [i32; 3])) -> [[f32; 3]; 8] {
    std::array::from_fn(|k| [0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] } as f32))
}

/// The tile cut to `r` (`[x0, y0, x1, y1)`), if anything is left.
fn clip(t: &Tile, r: [u32; 4]) -> Option<Tile> {
    let c = Tile { x0: t.x0.max(r[0]), y0: t.y0.max(r[1]), x1: t.x1.min(r[2]), y1: t.y1.min(r[3]) };
    (c.x0 < c.x1 && c.y0 < c.y1).then_some(c)
}

/// The same in WGSL, `sight` once, `discover` one call per tile; children land in any order.
const WGSL: &str = concat!("
@group(0) @binding($bind.0) var<storage, read_write> $self.seen: array<u32, 4>;
fn $self.sight() {
    let view = $any.view(0u);
    let lo = $volume.bounds_min();
    let hi = $volume.bounds_max();
    var seen = vec4<u32>(0u);
    if (all(hi > lo)) { seen = $camera.bounds(vec3<f32>(lo), vec3<f32>(hi), vec2<u32>(view.w, view.h)); }
    $self.seen[0] = seen.x;
    $self.seen[1] = seen.y;
    $self.seen[2] = seen.z;
    $self.seen[3] = seen.w;
}
fn $self.quarter(q: Tile) {
    if (q.x0 < q.x1 && q.y0 < q.y1) { $emit.children(q); }
}
fn $self.discover(i: u32, count: u32, screen: vec2<u32>, t: Tile) {
    let seen = vec4<u32>($self.seen[0], $self.seen[1], $self.seen[2], $self.seen[3]);
    let c = Tile(max(t.x0, seen.x), max(t.y0, seen.y), min(t.x1, seen.z), min(t.y1, seen.w));
    if (c.x0 >= c.x1 || c.y0 >= c.y1) { return; }
    if (c.x1 - c.x0 == 1u && c.y1 - c.y0 == 1u) {
        let ray = $camera.ray(vec2<u32>(c.x0, c.y0), screen);
        let h = $query.cast(ray, 0.0, f32($knob.view_reach));
        var out = $as.hits.query(h);
", ray_query::placed_wgsl!(), "
        $scatter.hits(c.y0 * screen.x + c.x0, 0.0, out);
        return;
    }
    let m = vec2<u32>((c.x0 + c.x1 + 1u) / 2u, (c.y0 + c.y1 + 1u) / 2u);
    $self.quarter(Tile(c.x0, c.y0, m.x, m.y));
    $self.quarter(Tile(c.x0, m.y, m.x, c.y1));
    $self.quarter(Tile(m.x, c.y0, c.x1, m.y));
    $self.quarter(Tile(m.x, m.y, c.x1, c.y1));
}
");

/// What the camera sees of the volume's bounds on the output `view` gives the size of (nothing
/// for an empty volume), set as its state from those alone; for scalar code built together
/// (camera and volume compiled in where the build gives them as their providers' own values)
/// and its node's own `call` alike.
#[inline]
pub fn sight<C, V>(instance: &mut NodeInstance, cam: &C, volume: &V, view: &View)
where
    C: Camera + ?Sized,
    V: VoxelVolume + ?Sized,
{
    let (lo, hi) = volume.bounds();
    let screen = [view.w, view.h];
    let seen = if (0..3).any(|a| hi[a] <= lo[a]) { [0; 4] } else { cam.bounds(&corners((lo, hi)), screen) };
    if seen != instance.seen {
        instance.seen = seen;
        instance.version += 1;
    }
}

/// Tile `tile` clipped to what the camera sees of the volume's bounds (its state): a pixel cast
/// (its hit scattered there), a larger tile quartered into `children`; for scalar code built
/// together (camera and query compiled in where the build gives them as their providers' own
/// values) and its node's own `call` alike.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn discover<I, O, C, Q>(
    instance: &NodeInstance,
    _: u32,
    _: u32,
    screen: [u32; 2],
    cam: &C,
    query: &Q,
    tile: &Tile,
    children: &mut Vec<Tile>,
    hits: &mut Vec<(u32, f32, Hit<O>)>,
    sets: (I, O),
) where
    I: Members,
    O: Members,
    C: Camera + ?Sized,
    Q: Finds + ?Sized,
{
    let Some(t) = clip(tile, instance.seen) else { return };
    if t.size() == [1, 1] {
        let hit = ray_query::cast_placed(query, &cam.ray([t.x0, t.y0], screen), Reach::to(instance.tmax), sets);
        hits.push((t.y0 * screen[0] + t.x0, 0.0, hit));
    } else {
        children.extend(t.quarters());
    }
}
ray_query::holdings!(discover<C: Camera, Q: Finds>(instance: &NodeInstance, i: u32, count: u32,
    screen: [u32; 2], cam: &C, query: &Q, tile: &Tile, children: &mut Vec<Tile>,
    hits: &mut Vec<(u32, f32, Hit<O>)>); sets);

impl DynInstance for NodeInstance {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            let cam: camera::Value = io.read::<camera::Value>(In::camera).clone();
            let volume: voxel_volume::Value = io.read::<voxel_volume::Value>(In::volume).clone();
            let view = *io.read::<View>(In::view);
            sight(self, &*cam, &*volume, &view);
        } else {
            self.run(io)
        }
    }
    fn words_version(&self) -> u64 {
        self.version
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.seen.to_vec()]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let w = words.into_iter().next().unwrap_or_default();
        self.seen = std::array::from_fn(|k| w.get(k).copied().unwrap_or(0));
        self.version += 1;
    }
}

impl NodeInstance {
    fn run(&self, io: &mut Io) {
        let held = Held::new(self.held);
        let cam: &camera::Value = io.read(In::camera);
        let query = ray_query::input(io, In::query);
        let tiles: &tiles::Value = io.read(In::tiles);
        let screen = io.extent;
        let (mut children, mut hits) = (Emitted::default(), Unique::new(screen, Hit::miss(held)));
        let (mut given, mut landed) = (vec![], vec![]);
        let (count, tiles) = io.items(tiles.iter());
        for (i, t) in tiles {
            discover(self, i, count, screen, &**cam, &query, t, &mut given, &mut landed, (held, held));
            children.extend(given.drain(..));
            hits.extend(landed.drain(..).map(|(k, _, hit)| (k, hit)));
        }
        io.write::<tiles::Value>(Out::children, Arc::new(children.into_values()));
        io.write::<laid::Value>(Out::hits, Arc::new(laid::HitField::of(held.bits(), hits.values())));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![camera::port(In::camera), voxel_volume::port(In::volume), ray_query::port(In::query), tiles::port(In::tiles).starts_as(In::first), camera_data::port(In::view), tiles::port(In::first).optional()],
        outputs: vec![tiles::port(Out::children), ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query))],
        functions: vec![FnDecl {
            reads: vec![
                In::camera.read(Access::Calls),
                In::volume.read(Access::Calls),
                In::view.read(Access::AtAny),
            ],
            writes: vec![Write::State],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("sight", Domain::Once)
        }, FnDecl {
            reads: vec![
                Read::State,
                In::camera.read(Access::Calls),
                In::query.read(Access::Calls),
                In::tiles.read(Access::AtOwn),
            ],
            writes: vec![
                Out::children.write(mr_core::Out::Work),
                Out::hits.write(mr_core::Out::Scatter(Combine::Unique, In::view.extent(&camera_data::PIXELS))),
            ],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("discover", In::tiles.items())
        }],
        code: vec![
            ("wgsl", WGSL),
            ("scalar", ray_query::holdings_code!("discover", ["sight"], "hits", "query")),
        ],
        cases: mr_core::Cases { keeps: camera::AS_ROUNDED.to_vec(), ..Default::default() },
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            let held = ray_query::held_out(k, Out::hits);
            Box::new(NodeInstance { tmax: camera_data::far(k), held, seen: [0; 4], version: 0 })
        }))
    }
}
