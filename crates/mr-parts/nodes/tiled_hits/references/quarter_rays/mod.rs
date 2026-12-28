//! The reference of tile discovery (camera + volume + query + tiles -> children + hits): no
//! culling. Each tile is cut to the image; a single pixel asks the query along its camera ray,
//! up to `view_reach` along it (a miss where nothing is met); any larger tile is quartered (halved
//! where one pixel wide or high) and its quarters given back as children. Run round by round
//! until no child is left, every pixel of the tiles first given has been cast once. The volume
//! is not read: without culling nothing needs its bounds. A ray meeting an edge of cells exactly (the
//! corner case [`EDGE`]) falls on the side it is cast, or is answered on any.
mod known;

use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera, EDGE},
    camera_data,
    field,
    ray_query::{self, Finds, Held, Hit, Members, Reach, beside, laid},
    tiles::{self, Tile},
    voxel_volume,
};
use crate::nodes::tiled_hits::{In, Out};
use mr_core::{Access, Combine, Emitted, Node, DynInstance, FnDecl, InputRole, Io, OutputRole, Unique};

pub struct NodeInstance {
    tmax: f32,
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

/// Tile `tile` cut to the `screen`: a pixel cast (its hit scattered there), a larger tile
/// quartered into `children`; for scalar code built together (camera and query compiled in
/// where the build gives them as their providers' own values) and its node's own `call` alike.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn quarter<I: Members, O: Members, C: Camera + ?Sized, Q: Finds + ?Sized>(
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
) {
    let t = Tile { x0: tile.x0, y0: tile.y0, x1: tile.x1.min(screen[0]), y1: tile.y1.min(screen[1]) };
    if t.x0 >= t.x1 || t.y0 >= t.y1 {
        return;
    }
    if t.size() == [1, 1] {
        let ray = cam.ray([t.x0, t.y0], screen);
        let free = if instance.any_side { cam.exact([t.x0, t.y0], screen) } else { None };
        let hit = beside::on_each_side(query, instance.tmax, free, instance.rank, |q| ray_query::cast_placed(q, &ray, Reach::to(instance.tmax), sets));
        hits.push((t.y0 * screen[0] + t.x0, 0.0, hit));
    } else {
        children.extend(t.quarters());
    }
}
ray_query::holdings!(quarter<C: Camera, Q: Finds>(instance: &NodeInstance, i: u32, count: u32,
    screen: [u32; 2], cam: &C, query: &Q, tile: &Tile, children: &mut Vec<Tile>,
    hits: &mut Vec<(u32, f32, Hit<O>)>); sets);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        run(self, io)
    }
}

fn run(instance: &NodeInstance, io: &mut Io) {
    let held = Held::new(instance.held);
    let cam: &camera::Value = io.read(In::camera);
    let query = ray_query::input(io, In::query);
    let tiles: &tiles::Value = io.read(In::tiles);
    let screen = io.extent;
    let (mut children, mut hits) = (Emitted::default(), Unique::new(screen, Hit::miss(held)));
    let (mut given, mut landed) = (vec![], vec![]);
    let (count, tiles) = io.items(tiles.iter());
    for (i, t) in tiles {
        quarter(instance, i, count, screen, &**cam, &query, t, &mut given, &mut landed, (held, held));
        children.extend(given.drain(..));
        hits.extend(landed.drain(..).map(|(k, _, hit)| (k, hit)));
    }
    io.write::<tiles::Value>(Out::children, Arc::new(children.into_values()));
    io.write::<laid::Value>(Out::hits, Arc::new(laid::HitField::of(held.bits(), hits.values())));
}

pub fn node() -> Node {
    Node {
        inputs: vec![camera::port(In::camera), voxel_volume::port(In::volume), ray_query::port(In::query), tiles::port(In::tiles).starts_as(In::first), camera_data::port(In::view), tiles::port(In::first).optional()],
        outputs: vec![tiles::port(Out::children), ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query))],
        knobs: vec![EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        functions: vec![FnDecl {
            reads: vec![
                In::camera.read(Access::Calls),
                In::query.read(Access::Calls),
                In::tiles.read(Access::AtOwn),
            ],
            writes: vec![
                Out::children.write(mr_core::Out::Work),
                Out::hits.write(mr_core::Out::Scatter(Combine::Unique, In::view.extent(&camera_data::PIXELS))),
            ],
            apis: vec!["scalar"],
            ..FnDecl::new("quarter", In::tiles.items())
        }],
        code: vec![("scalar", ray_query::holdings_code!("quarter", "hits", "query"))],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { tmax: camera_data::far(k), any_side: k.get("ray_through_cell_edge") > 0.0, rank: k.get("rank") as usize, held: ray_query::held_out(k, Out::hits) })),
        )
    }
}
