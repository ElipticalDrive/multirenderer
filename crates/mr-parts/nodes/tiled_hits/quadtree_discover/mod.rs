//! Quadtree discovery over the screen: a tile no ray of which can meet the volume's bounds (as
//! the camera bounds them) is left empty; a single pixel asks the ray query along its ray; any
//! other tile is split into four, given back as children for the next round. Nothing hit:
//! `Hit::miss(gives)`. Work that creates work: its children reach its own tiles by an iterated edge.
//! What the camera sees of the volume's bounds is its state, made once a run (`sight`) and
//! read per tile.
mod known;

use crate::edges::{
    camera::{self, Camera},
    field,
    ray_query::{self, Finds, Hit, Members, Reach},
    tiles::{self, Tile},
    view_reach::{self, ViewReach},
    voxel_volume::{self, VoxelVolume},
};
use crate::edges::camera_data::{self, View};
use crate::formed::Items;
use crate::nodes::tiled_hits::{In, Out};
use mr_core::{Emitted, HoldsParts, InputRole, Node, Unique};

pub struct NodeInstance {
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
fn $self.discover(tiles: Tile) {
    let screen = $call.extent;
    let seen = vec4<u32>($self.seen[0], $self.seen[1], $self.seen[2], $self.seen[3]);
    let c = Tile(max(tiles.x0, seen.x), max(tiles.y0, seen.y), min(tiles.x1, seen.z), min(tiles.y1, seen.w));
    if (c.x0 >= c.x1 || c.y0 >= c.y1) { return; }
    if (c.x1 - c.x0 == 1u && c.y1 - c.y0 == 1u) {
        let ray = $camera.ray(vec2<u32>(c.x0, c.y0), screen);
        let h = $query.cast(ray, 0.0, $view_reach.far());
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

impl HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// What the camera sees of the volume's bounds on the output `view` gives the size of (nothing
    /// for an empty volume), set as its state from those alone.
    #[inline]
    #[function(afresh)]
    pub fn sight(&mut self, camera: impl Camera, volume: impl VoxelVolume, view: &View) {
        let (lo, hi) = volume.bounds();
        let seen = if (0..3).any(|a| hi[a] <= lo[a]) { [0; 4] } else { camera.bounds(&corners((lo, hi)), [view.w, view.h]) };
        if seen != self.seen {
            self.seen = seen;
            self.version += 1;
        }
    }

    /// Each tile clipped to what the camera sees of the volume's bounds (its state): a pixel cast
    /// (its hit scattered there), a larger tile quartered into `children`.
    #[inline]
    #[function(gives = (Out::children, Out::hits))]
    pub fn discover<O: Members>(
        &self,
        held: O,
        extent: [u32; 2],
        camera: impl Camera,
        query: impl Finds,
        tiles: impl Items<Tile>,
        view_reach: impl ViewReach,
    ) -> impl Fn(usize, &mut Emitted<Tile>, &mut Unique<Hit<O>>) {
        let (tile, reach) = (tiles.own(), Reach::to(view_reach.far()));
        move |i, children, hits| {
            let Some(t) = clip(&tile(i), self.seen) else { return };
            if t.size() == [1, 1] {
                let ray = camera.ray([t.x0, t.y0], extent);
                hits.put([t.x0, t.y0], ray_query::cast_placed(&query, &ray, reach, held));
            } else {
                children.extend(t.quarters());
            }
        }
    }

    #[state]
    fn words_version(&self) -> u64 {
        self.version
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.seen.to_vec()]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let w = words.into_iter().next().unwrap_or_default();
        self.seen = std::array::from_fn(|k| w.get(k).copied().unwrap_or(0));
        self.version += 1;
    }
}

pub fn node() -> Node {
    let hits = ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query));
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), voxel_volume::port(In::volume), ray_query::port(In::query), tiles::port(In::tiles).starts_as(In::first), camera_data::port(In::view), tiles::port(In::first).optional(), view_reach::port(In::view_reach)],
        outputs: vec![tiles::port(Out::children).work(), hits.sized(In::view.extent(&camera_data::PIXELS))],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: camera::AS_ROUNDED.to_vec(), ..Default::default() },
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            let held = ray_query::held_out(k, Out::hits);
            Box::new(NodeInstance { held, seen: [0; 4], version: 0 })
        }))
    })
}
