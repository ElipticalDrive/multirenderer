//! What is read of each section of a pipeline, over all its sections: which devices are opened for
//! it, and what it makes.
//!
//! Read is what the caller's section takes, and what a section takes to make something that is: per
//! output given, followed back as within a section ([`Needs`]). Its devices are opened, and refused
//! where they cannot be; what nobody reads opens none. A section something is read of makes that
//! alone; it is compiled anew once more is read, or less. State made for the rest is not kept up
//! meanwhile: read again, it starts over, as state nothing reads does within a section.
//!
//! A section nothing is read of runs nothing ([`super::producer::mark_read`]) and costs nothing as
//! it stands: it stays made for all it gives, to go on where it stopped, but for what needs a
//! device not open and what is made of something not made, which would be made of a part of the
//! values.
use std::{collections::HashSet, sync::Arc};

use crate::compile::{Demand, Laid, Needs};
use super::{queue::Reads, run::{Arrival, Given, Shared}};

/// A section, as what it reads and gives is followed through it: what arrives there, its line
/// (none: it gives nothing), what it gives and whether it is made only of input nodes; laid out.
pub(super) type Section<'a> = ((&'a [Arrival], Option<&'a Arc<Shared>>, &'a [Given], bool), &'a Laid<'a>);

/// What is asked of each of `parts`, the caller's last.
pub(super) fn demanded(parts: &[Section]) -> Vec<Demand> {
    // Of what arriving node instance `a` stands for: the section making it, and which of what that
    // gives it is (over all its sources, one after the other).
    let given = |a: &Arrival| -> Option<(usize, std::ops::Range<usize>)> {
        let q = parts.iter().position(|((_, line, ..), _)| line.is_some_and(|l| Arc::ptr_eq(l, &a.shared)))?;
        let sources = parts[q].0.2;
        let at = sources.iter().position(|s| s.instance == a.instance)?;
        let first = sources[..at].iter().map(|s| s.gifts.len()).sum();
        Some((q, first..first + sources[at].gifts.len()))
    };
    // What section `p` hears where it needs `needs`: the sections making it, which of what each
    // gives, and whether it makes them run.
    let makers = |p: usize, needs: &Needs| -> Vec<(usize, usize, bool)> {
        let heard = |a: &Arrival| {
            let (q, all) = given(a)?;
            Some(all.enumerate().filter(|(port, _)| needs.heard.contains(&(a.instance.clone(), *port))).map(|(_, s)| (q, s, a.reads == Reads::Values)).collect::<Vec<_>>())
        };
        parts[p].0.0.iter().filter_map(heard).flatten().collect()
    };
    let mut demands: Vec<Demand> =
        parts.iter().map(|(_, laid)| Demand { made: vec![false; laid.gives.len()], ..Demand::default() }).collect();
    let caller = parts.len() - 1;
    let mut read = HashSet::new();
    let mut todo = vec![(caller, None)];
    // What is asked of a section makes nobody run, nor what its own node instance made, took or is
    // told: read of a section read for something else, or saying what a node instance of such a
    // section wants.
    let mut asking: Vec<(usize, usize)> = vec![];
    // The producers whose own needs are followed too: what such a section says back over its edges
    // ([`crate::asking`]) it says whenever it runs.
    let mut says: HashSet<usize> = HashSet::new();
    while let Some((p, gives)) = todo.pop() {
        let laid = parts[p].1;
        let needs = gives.map_or(&laid.own, |s: usize| &laid.gives[s]);
        for (&e, instances) in &needs.engines {
            demands[p].open.entry(e).or_default().extend(instances);
        }
        let (wants, asks): (Vec<_>, Vec<_>) = makers(p, needs).into_iter().partition(|m| m.2);
        asking.extend(asks.into_iter().map(|(q, s, _)| (q, s)));
        let is_read = |read: &HashSet<(usize, usize)>, q| q == caller || read.iter().any(|r| r.0 == q);
        let owns = |q: usize| parts[q].0.0.iter().filter(|a| a.reads == Reads::Own).filter_map(given);
        let runs = |read: &HashSet<(usize, usize)>, q| is_read(read, q) || owns(q).any(|(of, _)| is_read(read, of));
        let wants: Vec<(usize, usize)> = wants.into_iter().map(|(q, s, _)| (q, s)).filter(|m| read.insert(*m)).collect();
        let (heard, others) = asking.into_iter().partition(|a| runs(&read, a.0));
        asking = others;
        let heard: Vec<(usize, usize)> = heard;
        todo.extend(wants.into_iter().chain(heard.into_iter().filter(|m| read.insert(*m)).collect::<Vec<_>>()).map(|(q, s)| (q, Some(s))));
        let saying: Vec<usize> = (0..caller).filter(|q| !says.contains(q) && runs(&read, *q)).collect();
        says.extend(&saying);
        todo.extend(saying.into_iter().map(|q| (q, None)));
    }
    let is_open = |p: usize, demand: &Demand, e: &usize| demand.open.contains_key(e) || parts[p].1.open.contains(e);
    for (p, demand) in demands.iter_mut().enumerate() {
        let laid = parts[p].1;
        // The values of a section made only of input nodes are the caller's: nothing runs for them.
        let of_inputs = parts[p].0.3;
        demand.made = match !of_inputs && (p == caller || read.iter().any(|r| r.0 == p)) {
            true => (0..laid.gives.len()).map(|s| read.contains(&(p, s))).collect(),
            false => laid.gives.iter().map(|n| n.engines.keys().all(|e| is_open(p, demand, e))).collect(),
        };
    }
    // What nobody reads is not made of a value something of which is not made, which does not wait
    // for it ([`Given::join`]).
    let whole = |demands: &[Demand], p: usize, needs: &Needs| {
        let heard = parts[p].0.0.iter().filter(|a| needs.heard.iter().any(|h| h.0 == a.instance));
        heard.filter_map(given).all(|(q, all)| demands[q].made[all].iter().all(|&made| made))
    };
    while let Some((p, s)) = (0..parts.len()).flat_map(|p| (0..demands[p].made.len()).map(move |s| (p, s))).find(|&(p, s)| {
        demands[p].made[s] && !read.contains(&(p, s)) && !whole(&demands, p, &parts[p].1.gives[s])
    }) {
        demands[p].made[s] = false;
    }
    for (p, demand) in demands.iter_mut().enumerate() {
        demand.idle = p != caller && !demand.made.contains(&true) && !says.contains(&p);
    }
    demands
}
