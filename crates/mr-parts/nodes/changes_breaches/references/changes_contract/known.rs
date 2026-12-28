//! Known answers, derived by hand: each item holds 0, or 1 when its cell appeared earlier in
//! the same run's set.
use std::sync::Arc;

use mr_core::scoring::Breach;
use crate::edges::{
    contract,
    the_world::volume::{self, Change},
};
use mr_core::known::{Expect, KnownRun, Known, given};

fn run(changes: Vec<([i32; 3], u16)>, codes: Vec<u32>) -> KnownRun {
    let changes: volume::Value = Arc::new(changes.into_iter().map(|(cell, material)| Change { cell, material }).collect());
    let want: contract::Value = Arc::new(codes.into_iter().map(Breach).collect());
    KnownRun { inputs: vec![given(changes)], expect: vec![Some(Expect::stored(want))] }
}

pub fn answers() -> Vec<Known> {
    vec![
        // Three distinct cells (one cleared): all kept. Next run the same cell again, once:
        // a run's set is judged alone, so kept.
        Known { name: "distinct cells", at: vec![], runs: vec![run(vec![([0, 0, 0], 1), ([1, 0, 0], 0), ([0, 1, 0], 7)], vec![0, 0, 0]), run(vec![([0, 0, 0], 2)], vec![0])] },
        // The first cell set twice (third item) and the second cleared twice (fourth): the
        // later item of each pair breaches, its first appearance does not.
        Known { name: "repeated cells", at: vec![], runs: vec![run(vec![([0, 0, 0], 1), ([5, -2, 3], 0), ([0, 0, 0], 2), ([5, -2, 3], 0)], vec![0, 0, 1, 1])] },
    ]
}
