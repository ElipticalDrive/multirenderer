//! A generator of world changes for the checks of nodes: a world held in part, its parts
//! arriving and leaving. The world is one for a `seed` and never changes: about half of its
//! cells are set, each to a material of its own (now and then the largest, 65535). Held of it is
//! a cube of `size` cells a side that moves on: the first run gives, around the origin, what
//! stands in the place of cells not there yet, every cell of the cube of one material; the
//! second replaces it, those still held given as the world has them, `step` cells further along each axis (either way, by the seed); the
//! third, `far` cells further still; the fourth, back where it was before; the fifth finds it
//! there, no cell changed, and the next three go on so from there. Each run gives the cells
//! arriving, and those leaving set to 0; a cell of both cubes is given again only where it
//! changes. So a storage forgetting to let a part go, or to replace a stand-in, shows it still
//! around the origin, where the probes ask.
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::edges::the_world::volume::{self, Change};
use crate::random::{hash, hash3};
use crate::setting;
use crate::nodes::changes_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, Knobs, OutputRole, Read, Write};

/// The material of every cell standing in for the first part: none the world's cells have.
const STAND_IN: u16 = 8;

/// The cells held, with their materials.
type Held = BTreeMap<[i32; 3], u16>;

struct NodeInstance {
    seed: u32,
    size: i32,
    step: i32,
    far: i32,
    run: i32,
    held: Held,
}

impl NodeInstance {
    /// The material of `cell` in the world (0: empty).
    fn material(&self, cell: [i32; 3]) -> u16 {
        let r = hash3(self.seed, cell[0], cell[1], cell[2]);
        match r & 1 {
            0 => 0,
            _ if (r >> 1).is_multiple_of(16) => u16::MAX,
            _ => 1 + (r >> 5) as u16 % 7,
        }
    }

    /// The cells held at `run`.
    fn at(&self, run: i32) -> Held {
        // Of each four runs: where the last one stood, a step on, far away, back.
        let steps = run / 4 + i32::from(run % 4 != 0);
        let along = steps * self.step + if run % 4 == 2 { self.far } else { 0 };
        let ways = hash(self.seed);
        let lo = [0, 1, 2].map(|a| -self.size / 2 + if ways >> a & 1 == 0 { along } else { -along });
        let s = self.size;
        let cells = (0..s * s * s).map(|k| [lo[0] + k % s, lo[1] + k / s % s, lo[2] + k / s / s]);
        let material = |c| if run == 0 { STAND_IN } else { self.material(c) };
        cells.map(|c| (c, material(c))).filter(|c| c.1 != 0).collect()
    }
}

/// What makes `from` into `to`: the cells leaving set to 0, then those arriving or replaced.
fn between(from: &Held, to: &Held) -> Vec<Change> {
    let gone = from.keys().filter(|c| !to.contains_key(*c)).map(|&cell| Change { cell, material: 0 });
    let come = to.iter().filter(|(c, m)| from.get(*c) != Some(m)).map(|(&cell, &material)| Change { cell, material });
    gone.chain(come).collect()
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let next = self.at(self.run);
        let changes = between(&self.held, &next);
        self.held = next;
        self.run += 1;
        io.write::<volume::Value>(Out::changes, Arc::new(changes));
    }
}

/// The knobs' defaults, at which the cells of a check's runs lie near the origin.
const NEAR: &[(&str, f64)] = &[("size", 8.0), ("step", 3.0), ("far", 100.0)];
/// The highest value of each stated: of `size` what a check can fill, its cells growing with the cube of it.
const UP_TO: [f64; 3] = [32.0, 1024.0, 1024.0];

pub fn node() -> Node {
    let docs = ["the cube held, cells a side", "cells it moves on along each axis", "cells it goes away along each axis"];
    let sizes = NEAR.iter().zip(UP_TO).zip(docs).map(|((&(name, default), high), doc)| setting::count(name, default, (0.0, high), doc));
    Node {
        outputs: vec![
            crate::edges::the_world::port(Out::changes).gives("volume")
                .within(volume::NEAR_2_20, NEAR)
                .within(volume::NEAR_2_29, NEAR),
        ],
        knobs: std::iter::once(setting::seed(1.0, "which world, and which way the cube moves")).chain(sizes).collect(),
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::changes.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("changes", Domain::Once)
        }],
        ..Node::new(mr_core::instance_maker(|k: &Knobs| {
            let whole = |name| k.get(name) as i32;
            let (size, step, far) = (whole("size").max(1), whole("step"), whole("far"));
            Box::new(NodeInstance { seed: k.get("seed") as u32, size, step, far, run: 0, held: Held::new() })
        }))
    }
}

#[cfg(test)]
#[path = "../tests/passing_cells.rs"]
mod tests;
