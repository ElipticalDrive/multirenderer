//! The trees a ray walks over a mesh's triangles ([`crate::tree_mesh`]), by family: the
//! triangles as the items a walk meets ([`Items`]), and per family of trees (one node instance
//! layout and walk) its walk in WGSL and its query for scalar code, as [`Family`] a node built by
//! the shared body is given.
use super::{Triangle, Value, meet::meet};
use crate::tree_mesh::{Corners, Items, Meets};
use crate::reach::Reach;
use mr_core::Element;

mr_core::roles! { in { triangles } }

/// A family's code: its walk in WGSL, and the path of its scalar query.
pub type Family = (&'static str, &'static str);

impl Meets for Value {
    fn meet(&self, i: u32, o: [f32; 3], d: [f32; 3], reach: Reach) -> Option<(f32, bool)> {
        meet(&self[i as usize], o, d, reach)
    }
    fn material(&self, i: u32) -> u16 {
        self[i as usize].material
    }
    fn orientation(&self, i: u32, facing: bool) -> [f32; 3] {
        self[i as usize].orientation(facing)
    }
    fn weights(&self, i: u32, o: [f32; 3], d: [f32; 3]) -> ([f32; 2], u32) {
        (super::weights(self[i as usize].corners, o, d), i + 1)
    }
}

impl Items for Value {
    const LOSS: mr_core::Loss = super::LOSS;
    fn corners(&self) -> Vec<Corners> {
        self.iter().map(|t| t.corners).collect()
    }
    fn input(io: &mr_core::Io) -> Self {
        super::input(io, In::triangles)
    }
    /// At once where they are one list.
    fn same(&self, other: &Self) -> bool {
        let bits = |t: &Triangle| (t.corners.map(|c| c.map(f32::to_bits)), t.material);
        self.shares(other) || self.len() == other.len() && self.iter().zip(other.iter()).all(|(a, b)| bits(a) == bits(b))
    }
    fn words(&self) -> Vec<u32> {
        let mut words = vec![];
        for t in self.iter() {
            Triangle::write(t, &mut words);
        }
        words
    }
    fn read(words: &[u32]) -> Self {
        let tris = words.as_chunks::<{ <Triangle>::WORDS }>().0.iter().map(|w| <Triangle>::read(w));
        tris.collect::<Vec<_>>().into()
    }
    /// Up to 60 triangles on a coarse grid (shared edges, corners in planes), some listed twice.
    #[cfg(test)]
    fn random(r: &mut dyn FnMut(u32) -> u32) -> Self {
        let point = |r: &mut dyn FnMut(u32) -> u32| [0, 1, 2].map(|_| r(17) as f32 * 0.5 - 4.0);
        let mut tris: Vec<Triangle> = (0..r(60) + 1)
            .map(|_| {
                let corners = [point(r), point(r), point(r)];
                Triangle { corners, material: 1 + r(5) as u16, parts: crate::edges::the_world::meshes::triangles::none() }
            })
            .collect();
        for _ in 0..r(4) {
            let k = r(tris.len() as u32) as usize;
            tris.push(Triangle { material: 9, ..tris[k] });
        }
        tris.into()
    }
}
