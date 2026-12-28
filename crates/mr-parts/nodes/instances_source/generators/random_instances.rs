//! A generator of instances for the checks of nodes: each run `count` of them, each
//! turned at random, scaled by a factor in [1/4, 4] along each axis before turning and shifted
//! within `range` cells each side of the origin, one in eight of them with a column zero (a copy
//! of no extent along an axis). With `whole` 1 each places cells on cells instead
//! ([`instances::WHOLE`]). `seed` chooses all of it; each run's list is new.

use std::sync::Arc;

use crate::edges::the_world::meshes::instances::{self, Instance};
use crate::random::{self, hash};
use crate::setting;
use crate::nodes::instances_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, Knobs, OutputRole, Write};

struct NodeInstance {
    seed: u32,
    count: u32,
    range: u32,
    whole: bool,
    run: u32,
}

impl NodeInstance {
    /// The `i`-th random number of this run.
    fn random(&self, i: u32) -> u32 {
        hash(random::of_run(self.seed, self.run) ^ i)
    }

    fn instance(&self, k: u32) -> Instance {
        let r = |j: u32| self.random(16 * k + j);
        let range = self.range as f32;
        let cells = |j: u32| (r(j) % (2 * self.range + 1)) as f32 - range;
        if self.whole {
            // One of the six orders of the axes, each turned round or not.
            let (pick, turned) = (r(3) as usize, r(4));
            let first = pick % 3;
            let second = (first + 1 + pick / 3 % 2) % 3;
            let to = [first, second, 3 - first - second];
            let sign = |a: usize| if turned >> a & 1 == 1 { -1.0 } else { 1.0 };
            Instance { m: std::array::from_fn(|a| std::array::from_fn(|c| if c == 3 { cells(a as u32) } else if c == to[a] { sign(a) } else { 0.0 })) }
        } else {
            // The rotation of a quaternion drawn in a box, normalised.
            let q: [f32; 4] = std::array::from_fn(|j| random::uniform(r(j as u32), -1.0, 1.0));
            let n = q.iter().map(|v| v * v).sum::<f32>();
            let [w, x, y, z] = if n > 0.0 { q.map(|v| v / n.sqrt()) } else { [1.0, 0.0, 0.0, 0.0] };
            let turn = [
                [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
                [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
                [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
            ];
            let mut scale: [f32; 3] = std::array::from_fn(|a| random::uniform(r(4 + a as u32), -2.0, 2.0).exp2());
            if r(7).is_multiple_of(8) {
                scale[(r(8) % 3) as usize] = 0.0;
            }
            Instance {
                m: std::array::from_fn(|a| {
                    std::array::from_fn(|c| if c < 3 { turn[a][c] * scale[c] } else { random::uniform(r(9 + a as u32), -range, range) })
                }),
            }
        }
    }
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let list: Vec<Instance> = (0..self.count).map(|k| self.instance(k)).collect();
        io.write::<instances::Value>(Out::instances, Arc::new(list));
        self.run += 1;
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![instances::port(Out::instances).within(instances::WHOLE, &[("whole", 1.0)])],
        knobs: vec![
            setting::seed(1.0, "which sample"),
            setting::count("count", 4.0, (0.0, 1024.0), "instances a run"),
            setting::size("range", 8.0, (1.0, 65536.0), "the box of shifts, cells each side of the origin"),
            setting::count("whole", 0.0, (0.0, 1.0), "1: each places cells on cells, the axes in any order and turned round or not"),
        ],
        functions: vec![FnDecl {
            writes: vec![Write::State, Out::instances.write(mr_core::Out::Emit)],
            reads: vec![mr_core::Read::State],
            apis: vec!["scalar"],
            ..FnDecl::new("instances", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k: &Knobs| Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, range: k.get("range") as u32, whole: k.get("whole") == 1.0, run: 0 })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whole ones lie in their region, turned ones among them; the others do not.
    #[test]
    fn whole_ones_place_cells_on_cells() {
        let made = |whole| (0..8).map(|run| (0..6).map(|k| NodeInstance { seed: 1, count: 6, range: 8, whole, run }.instance(k)).collect()).map(|l| Arc::new(l) as instances::Value).collect::<Vec<_>>();
        let inside = |l: &instances::Value| instances::WHOLE.contains(&(Box::new(l.clone()) as mr_core::Value));
        assert!(made(true).iter().all(inside) && !made(false).iter().any(inside));
        assert!(made(true).iter().flat_map(|l| l.iter()).filter(|i| i.m[0][0] == 0.0).count() > 10);
    }
}
