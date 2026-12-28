//! The reference of tile discovery (camera + volume + query + tiles -> children + hits): no
//! culling. Each tile is cut to the image; a single pixel asks the query along its camera ray,
//! up to the reach asked (`edges::view_reach`) along it (a miss where nothing is met); any larger
//! tile is quartered (halved where one pixel wide or high) and its quarters given back as children.
//! Run round by round until no child is left, every pixel of the tiles first given has been cast
//! once. The volume is not read: without culling nothing needs its bounds. A ray meeting an edge of
//! cells exactly (the corner case [`EDGE`]) falls on the side it is cast, or is answered on any.
mod known;

use crate::edges::{
    camera::{self, Camera, EDGE},
    camera_data,
    field,
    ray_query::{self, Finds, Hit, Members, Reach, beside},
    tiles::{self, Tile},
    view_reach::{self, ViewReach},
    voxel_volume,
};
use crate::formed::Items;
use crate::nodes::tiled_hits::{In, Out};
use mr_core::{Emitted, HoldsParts, InputRole, Node, Unique};

pub struct NodeInstance {
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

impl HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each tile cut to the image: a pixel cast (its hit scattered there), a larger tile quartered
    /// into `children`.
    #[inline]
    #[function(gives = (Out::children, Out::hits))]
    pub fn quarter<O: Members>(
        &self,
        held: O,
        extent: [u32; 2],
        camera: impl Camera,
        query: impl Finds,
        tiles: impl Items<Tile>,
        view_reach: impl ViewReach,
    ) -> impl Fn(usize, &mut Emitted<Tile>, &mut Unique<Hit<O>>) {
        let (tile, far) = (tiles.own(), view_reach.far());
        move |i, children, hits| {
            let t = tile(i);
            let t = Tile { x1: t.x1.min(extent[0]), y1: t.y1.min(extent[1]), ..t };
            if t.x0 >= t.x1 || t.y0 >= t.y1 {
                return;
            }
            if t.size() == [1, 1] {
                let px = [t.x0, t.y0];
                let ray = camera.ray(px, extent);
                let free = if self.any_side { camera.exact(px, extent) } else { None };
                hits.put(px, beside::on_each_side(&query, far, free, self.rank, |q| ray_query::cast_placed(q, &ray, Reach::to(far), held)));
            } else {
                children.extend(t.quarters());
            }
        }
    }
}

pub fn node() -> Node {
    let hits = ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query));
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), voxel_volume::port(In::volume), ray_query::port(In::query), tiles::port(In::tiles).starts_as(In::first), camera_data::port(In::view), tiles::port(In::first).optional(), view_reach::port(In::view_reach)],
        outputs: vec![tiles::port(Out::children).work(), hits.sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { any_side: k.get("ray_through_cell_edge") > 0.0, rank: k.get("rank") as usize, held: ray_query::held_out(k, Out::hits) })),
        )
    })
}
