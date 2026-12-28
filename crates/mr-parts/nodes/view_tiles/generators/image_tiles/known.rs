//! Known answers, at the default tile edge, 64 pixels.
use std::sync::Arc;

use crate::edges::{
    camera_data::View,
    tiles::{self, Tile},
};
use mr_core::known::{Expect, Known, KnownRun, given};

pub fn answers() -> Vec<Known> {
    let tile = |x0, y0, x1, y1| Tile { x0, y0, x1, y1 };
    let case = |name, w, h, tiles: Vec<Tile>| Known {
        name,
        at: vec![],
        runs: vec![KnownRun { inputs: vec![given(View { w, h, ..View::EMPTY })], expect: vec![Some(Expect::stored(Arc::new(tiles) as tiles::Value))] }],
    };
    vec![
        case("an image smaller than a tile: one tile, cut short", 5, 3, vec![tile(0, 0, 5, 3)]),
        case("a row of tiles, the last cut short", 130, 64, vec![tile(0, 0, 64, 64), tile(64, 0, 128, 64), tile(128, 0, 130, 64)]),
        case("rows top to bottom, the last cut short", 64, 65, vec![tile(0, 0, 64, 64), tile(0, 64, 64, 65)]),
        case("no pixels: no tiles", 0, 0, vec![]),
    ]
}
