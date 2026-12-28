//! The lists of picked cases of the library's nodes ([`mr_core::picked`]), and the cases of one inside
//! a region.
pub(crate) use mr_core::picked::{Cases, PLACES, RUNS, node, give, seed, which};
use mr_core::Region;
#[cfg(test)]
pub(crate) use tests::holds;

#[cfg(test)]
#[path = "picked_tests.rs"]
mod tests;

/// The cases of `all` whose values lie in `region` (its number given): a case added is in every
/// region it lies in.
pub(crate) fn inside<V: Clone + Send + Sync + 'static>(mut all: Cases<V>, region: &Region) -> Cases<V> {
    all.retain(|(_, v)| region.contains(&(Box::new(v.clone()) as mr_core::Value)));
    all
}
