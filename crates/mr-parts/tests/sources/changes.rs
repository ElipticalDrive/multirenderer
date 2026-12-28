//! The changes of a world's edge made of cells, whatever type of changes an input takes: so what
//! is claimed of every storage is held over one world, going on in one way.
use std::collections::BTreeMap;

use mr_core::{Port, PortRole, Set};
use mr_parts::edges::the_world::{
    meshes::{self, Change, instances::Instance, triangles::{Full, Triangle}},
    volume,
};

/// A world as cells and their materials (no entry: empty); as changes, 0 a cell that is gone.
pub type World = BTreeMap<[i32; 3], u32>;

/// How cells are said as changes of a type, in its stored form.
pub type Says = fn(&World) -> Vec<u32>;

/// How cells are said as the changes `port` carries; `None` where it carries none of a world.
pub fn said_as(port: &Port) -> Option<Says> {
    let all: [(Port, Says); 2] = [(volume::port(PortRole::UNNAMED), cells), (meshes::port(PortRole::UNNAMED), pieces)];
    all.into_iter().find(|(of, _)| of.ty == port.ty).map(|(_, says)| says)
}

/// The input type of a world's cells.
pub fn cells_type() -> String {
    volume::port(PortRole::UNNAMED).category_name()
}

fn cells(world: &World) -> Vec<u32> {
    world.iter().flat_map(|(c, &m)| [c[0] as u32, c[1] as u32, c[2] as u32, m]).collect()
}

/// Each cell as two pieces of its number, a triangle of its material in it and a copy moved to it,
/// further up by its material: there, changed and gone as the cell is. The number is the cell's
/// place within 1024 cells a side; two cells of one number in one value are refused as it enters.
fn pieces(world: &World) -> Vec<u32> {
    let of = |(c, &m): (&[i32; 3], &u32)| {
        let number = c.iter().rev().fold(0, |n, &v| n << 10 | v as u32 & 1023);
        let at = c.map(|v| v as f32);
        let corner = |a: usize| [0, 1, 2].map(|k| at[k] + if k == a { 0.75 } else { 0.25 });
        let triangle = Triangle { corners: [0, 1, 2].map(corner), material: m as u16, parts: Full::NONE };
        let mut copy = Instance::IDENTITY;
        (0..3).for_each(|a| copy.m[a][3] = at[a]);
        copy.m[1][3] += m as f32 / 8.0;
        [Change::Triangle(number, (m != 0).then_some(triangle)), Change::Copy(number, (m != 0).then_some(copy))]
    };
    let changes = meshes::Value::of(world.iter().flat_map(of).collect(), 0);
    let stored = meshes::port(PortRole::UNNAMED).stored.expect("mesh changes are stored");
    (stored.upload)(&(Box::new(changes) as mr_core::Value))
}
