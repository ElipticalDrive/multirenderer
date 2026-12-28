//! What every list of picked cases keeps ([`holds`]), for the tests of each.
use mr_core::scoring::{Sampling, own_cases::misfit};

use super::{Cases, which};

/// What every list of picked cases keeps: each says why it is there, no two the same, and they
/// are no more than a check meets ([`misfit`]); and two inputs of one type, fed by
/// seeds the check sets apart, start at different cases, but in a list no longer than a run
/// (the few of a region): every run gives all of it, from the first.
pub(crate) fn holds<V>(cases: &Cases<V>) {
    assert_eq!(misfit(cases.iter().map(|(why, _)| *why)), None);
    let (n, s) = (cases.len(), Sampling::default());
    for &seed in s.seeds.iter().filter(|_| n > s.runs) {
        assert_ne!(which(seed, 0, n), which(seed.wrapping_add(0x1_0001), 0, n), "{n} cases: two inputs of seed {seed} start alike");
    }
}
