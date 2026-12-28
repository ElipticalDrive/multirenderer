//! The query of a walk through a voxel volume's cells, the one body of every node that
//! steps a ray through a volume's bounds: its hits, its node instance, its scalar code and the
//! node. A walk states only how it steps ([`Stepping`]): which optional functions of its volume its
//! code chooses by, and how it finds the first non-empty cell; it is handed the volume, the
//! volume's bounds and its own fields (made from its knobs) as [`Walk`].
use crate::edges::{
    ray_query::{self, Finds, Hit, Members, Reach, Rules},
    voxel_volume::{self, VoxelVolume, stepping},
};
use super::{In, Out};
use mr_core::{
    Access, AtRun, Choices, Node, Cursor, Domain, DynInstance, FnDecl, InputRole, Io, Knobs,
    OutputRole, Ray, named,
};

/// How a walk steps: its fields what its knobs say.
pub trait Stepping: Copy + Send + Sync + 'static {
    /// The optional functions of its volume its code chooses by, in the order of its choices:
    /// `empty` (skipping what is empty), `cursor` (kept from one lookup to the
    /// next by [`Walk::empty`] and [`Walk::material`]).
    const CHOOSES: &'static [&'static str];
    /// The first non-empty cell `ray` steps to within `reach` ([`Finds::find`]).
    fn find<V: VoxelVolume, C: Choices, O: Members>(
        walk: &Walk<V, Self, C>,
        ray: &Ray,
        reach: Reach,
        none: O,
    ) -> Option<Hit<O>>;
}

/// The walk stepping as `S` over volume `V`, its code chosen by `choices`, with
/// the volume's bounds asked once when it is made (once a run), not per ray.
pub struct Walk<V, S, C> {
    pub volume: V,
    pub bounds: ([i32; 3], [i32; 3]),
    pub steps: S,
    choices: C,
}

/// The choice by the volume's `function` among those of a walk stepping as `S`; none where it
/// does not choose by it.
const fn choice<S: Stepping>(function: &str) -> Option<u32> {
    let mut i = 0;
    while i < S::CHOOSES.len() {
        if named(S::CHOOSES[i], function) {
            return Some(i as u32);
        }
        i += 1;
    }
    None
}

impl<V: VoxelVolume, S: Stepping, C: Choices> Walk<V, S, C> {
    #[inline]
    pub fn over(volume: V, steps: S, choices: C) -> Walk<V, S, C> {
        Walk { bounds: volume.bounds(), volume, steps, choices }
    }
    /// Whether it keeps a cursor.
    #[inline]
    fn keeps(&self) -> bool {
        const { choice::<S>("cursor") }.is_some_and(|i| self.choices.on(i))
    }
    /// Whether the box `lo..hi` is empty, asked with the cursor where the walk keeps one.
    #[inline]
    pub fn empty(&self, lo: [i32; 3], hi: [i32; 3], at: &mut Cursor) -> bool {
        if self.keeps() { self.volume.empty_at(lo, hi, at) } else { self.volume.empty(lo, hi) }
    }
    /// The material of `cell`, asked with the cursor where the walk keeps one.
    #[inline]
    pub fn material(&self, cell: [i32; 3], at: &mut Cursor) -> u16 {
        if self.keeps() { self.volume.material_at(cell, at) } else { self.volume.material(cell) }
    }
}

impl<V: VoxelVolume, S: Stepping, C: Choices> Finds for Walk<V, S, C> {
    #[inline]
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        S::find(self, ray, reach, none)
    }
}

/// The node of a walk stepping as `S`, with the choices its volume's offers make.
pub struct NodeInstance<S>(S, AtRun);

impl<S: Stepping> NodeInstance<S> {
    /// Its query, for scalar code built together (the volume compiled in where the build gives
    /// it as its provider's own value, the choices its volume's offers make given first) and its
    /// node's own `call` alike: the walk over the volume.
    #[inline]
    pub fn cast<V: VoxelVolume, C: Choices>(choices: C, instance: &Self, volume: V) -> Walk<V, S, C> {
        Walk::over(volume, instance.0, choices)
    }
}

impl<S: Stepping> DynInstance for NodeInstance<S> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.read(In::volume);
        ray_query::put(io, Out::query, NodeInstance::cast(self.1, self, volume.clone()));
    }
}

/// The node `doc` of a walk: its code per API it runs in (the scalar its node instance's
/// [`NodeInstance::cast`]) and how it steps, made from its knobs (which it states itself).
pub fn node<S: Stepping>(
    code: Vec<(&'static str, &'static str)>,
    steps: fn(&Knobs) -> S,
) -> Node {
    let make = move |k: &Knobs| -> Box<dyn DynInstance> {
        Box::new(NodeInstance(steps(k), S::CHOOSES.iter().map(|c| k.offers(In::volume, c)).collect()))
    };
    // In one order whatever the code's.
    let mut apis: Vec<&'static str> = code.iter().map(|(api, _)| *api).collect();
    apis.sort_unstable();
    Node {
        inputs: vec![S::CHOOSES.iter().fold(stepping::port(In::volume), |p, c| p.chooses(c))],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION)],
        functions: vec![FnDecl {
            reads: vec![In::volume.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis,
            ..FnDecl::new("cast", Domain::Open)
        }],
        code,
        // It visits exactly the cells of a walk stepping face by face, from outside the bounds
        // too; on a GPU, of faces met at once, the one the device's division rounds nearer.
        cases: Rules::stepping(),
        loss: ray_query::DIVIDED,
        ..Node::new(mr_core::instance_maker(make))
    }
}

#[cfg(test)]
#[path = "tests/walks.rs"]
mod tests;
