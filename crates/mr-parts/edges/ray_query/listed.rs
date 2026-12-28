//! The queries of a list input as a node's code takes them, whatever their number.
use super::{Finds, Hit, Members, Reach};
use mr_core::Ray;

/// Queries in the order of their list: as built code is handed them (pairs, `()` after the last)
/// or as a node's own `call` reads them (a vector).
pub trait Queries {
    /// Asks each of them, in order, and hands `met` what it hit, where it hit something.
    fn each<S: Members>(&self, ray: &Ray, reach: Reach, none: S, met: &mut impl FnMut(Hit<S>));
}

impl Queries for () {
    #[inline]
    fn each<S: Members>(&self, _: &Ray, _: Reach, _: S, _: &mut impl FnMut(Hit<S>)) {}
}

impl<Q: Finds, R: Queries> Queries for (Q, R) {
    #[inline]
    fn each<S: Members>(&self, ray: &Ray, reach: Reach, none: S, met: &mut impl FnMut(Hit<S>)) {
        self.0.find(ray, reach, none).into_iter().for_each(&mut *met);
        self.1.each(ray, reach, none, met);
    }
}

impl<Q: Finds> Queries for Vec<Q> {
    #[inline]
    fn each<S: Members>(&self, ray: &Ray, reach: Reach, none: S, met: &mut impl FnMut(Hit<S>)) {
        self.iter().filter_map(|q| q.find(ray, reach, none)).for_each(met);
    }
}
