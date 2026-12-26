//! What is read of each part of a structure, over all its parts: which devices are opened for it,
//! and what it makes.
//!
//! Read is what the caller's part takes, and what a part takes to make something that is. Its
//! devices are opened, and refused where they cannot be; what nobody reads opens none. What a part
//! gives that nobody reads it makes all the same where every device needed is open, so that it is
//! there once asked for ([`super::producer::mark_read`]: nothing is run for it until then); else it
//! is left out, and the part compiled anew once something reads it.
use std::{collections::HashSet, sync::Arc};

use crate::compile::{Demand, Laid};
use super::run::{Arrival, Given, Shared};

/// A part, as what it reads and gives is followed through it: what arrives there, its line (none:
/// it gives nothing) and what it gives; laid out.
pub(super) type Part<'a> = ((&'a [Arrival], Option<&'a Arc<Shared>>, &'a [Given]), &'a Laid<'a>);

/// What is asked of each of `parts`, the caller's last.
pub(super) fn demanded(parts: &[Part]) -> Vec<Demand> {
    // What part `p` hears at the arriving nodes `heard`: the parts making it, and which of what
    // each gives.
    let makers = |p: usize, heard: &HashSet<String>| -> Vec<(usize, usize)> {
        let arrivals = parts[p].0.0.iter().filter(|a| heard.contains(&a.node));
        let maker = |a: &Arrival| {
            let q = parts.iter().position(|((_, line, _), _)| line.is_some_and(|l| Arc::ptr_eq(l, &a.shared)))?;
            Some((q, parts[q].0.2.iter().position(|s| s.node == a.node)?))
        };
        arrivals.filter_map(maker).collect()
    };
    let mut demands: Vec<Demand> = parts.iter().map(|(p, _)| Demand { made: vec![false; p.2.len()], ..Demand::default() }).collect();
    let caller = parts.len() - 1;
    let mut read = HashSet::new();
    let mut todo = vec![(caller, None)];
    while let Some((p, gives)) = todo.pop() {
        let laid = parts[p].1;
        let needs = gives.map_or(&laid.own, |s: usize| &laid.gives[s]);
        for (&e, nodes) in &needs.engines {
            demands[p].open.entry(e).or_default().extend(nodes);
        }
        todo.extend(makers(p, &needs.heard).into_iter().filter(|m| read.insert(*m)).map(|(q, s)| (q, Some(s))));
    }
    let is_open = |p: usize, demand: &Demand, e: &usize| demand.open.contains_key(e) || parts[p].1.open.contains(e);
    for (p, demand) in demands.iter_mut().enumerate() {
        let laid = parts[p].1;
        let made = laid.gives.iter().map(|n| n.engines.keys().all(|e| is_open(p, demand, e))).collect();
        let runs = p == caller || read.iter().any(|r| r.0 == p) || laid.own.engines.keys().all(|e| is_open(p, demand, e));
        (demand.made, demand.idle) = (made, !runs);
    }
    // What is made of something not made is not made either.
    while let Some((p, s)) = (0..parts.len()).flat_map(|p| (0..demands[p].made.len()).map(move |s| (p, s))).find(|&(p, s)| {
        demands[p].made[s] && makers(p, &parts[p].1.gives[s].heard).iter().any(|&(q, t)| !demands[q].made[t])
    }) {
        demands[p].made[s] = false;
    }
    demands
}
