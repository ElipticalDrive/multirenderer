//! What the last measured frame of a pipeline cost, as rows: each function the frame ran with its
//! node's sum, each part of the frame outside the functions measured by the pipeline or by its
//! driver, and what is left of the frame's time, unaccounted. What the Cost pane shows. And, per
//! node, what the last frames ran of it and what they took: what stands beside its line.
use std::{collections::VecDeque, time::Duration};

use mr_core::{BuiltPipeline, InstanceTime, Status};

use crate::{
    doc::Item,
    editor::Open,
    report::{Cell, Column},
    session::Cost,
};

/// One row: a function (`instance.function`) or a part of the frame, and what it took.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub what: String,
    /// Its node, a function's.
    pub instance: Option<String>,
    /// Its wall time; none: run on a device, not measured.
    pub took: Option<Duration>,
    /// How many times the frame ran it, a function's.
    pub runs: Option<usize>,
}

/// The rows of `cost`, largest time first, the functions not measured last; `unaccounted`
/// (the frame's time less every row's) among them. The rows' times sum to `cost.whole`.
pub fn rows(cost: &Cost) -> Vec<Row> {
    let s = &cost.status;
    let mut out: Vec<Row> = s
        .times
        .iter()
        .map(|(f, took)| Row {
            what: f.clone(),
            instance: Some(f.rsplit_once('.').map_or(f.as_str(), |(n, _)| n).to_string()),
            took: *took,
            runs: Some(s.ran.iter().filter(|r| *r == f).count()),
        })
        .collect();
    let parts = s.parts.iter().map(|(n, t)| (n.clone(), *t));
    let parts = parts.chain(cost.parts.iter().map(|(n, t)| (n.to_string(), *t)));
    out.extend(parts.map(|(what, t)| Row { what, instance: None, took: Some(t), runs: None }));
    let sum: Duration = out.iter().filter_map(|r| r.took).sum();
    out.push(Row { what: UNACCOUNTED.into(), instance: None, took: Some(cost.whole.saturating_sub(sum)), runs: None });
    out.sort_by_key(|r| std::cmp::Reverse(r.took));
    out
}

/// The row of what no other row holds of the frame's time.
pub const UNACCOUNTED: &str = "unaccounted";

/// The share of `cost.whole` its rows other than `unaccounted` hold.
pub(crate) fn measured_share(cost: &Cost) -> f64 {
    let left = rows(cost).iter().find(|r| r.what == UNACCOUNTED).and_then(|r| r.took).unwrap_or_default();
    if cost.whole.is_zero() { 0.0 } else { 1.0 - left.as_secs_f64() / cost.whole.as_secs_f64() }
}

pub(crate) const COLUMNS: &[Column] = &[("what", false), ("ms", true), ("share", false), ("runs", true), ("node instance ms", true)];

/// How many characters a share of the whole is as a bar.
const BAR: usize = 20;

/// The rows as cells under [`COLUMNS`]: a function names its node where `graph` has it (a click
/// selects it), its share a bar.
pub fn cells(cost: &Cost, graph: &BuiltPipeline) -> Vec<Vec<Cell>> {
    let rows = rows(cost);
    let whole = cost.whole.as_secs_f64().max(f64::MIN_POSITIVE);
    let instance_sum = |instance: &str| -> Duration {
        rows.iter().filter(|r| r.instance.as_deref() == Some(instance)).filter_map(|r| r.took).sum()
    };
    rows.iter()
        .map(|r| {
            let what = match &r.instance {
                Some(n) => Cell { item: Some(Item::NodeInstance(n.clone())).filter(|i| i.is_in(graph)), ..Cell::new(&r.what) },
                None if r.what == UNACCOUNTED => Cell {
                    tip: "the frame's time no other row holds: scheduling, waits for devices, \
                          what is not measured"
                        .into(),
                    ..Cell::weak(UNACCOUNTED)
                },
                None => Cell::weak(&r.what),
            };
            let (ms, share) = match r.took {
                Some(t) => {
                    let share = t.as_secs_f64() / whole;
                    let bar = "█".repeat((share * BAR as f64).round() as usize);
                    (Cell::new(format!("{:.3}", 1e3 * t.as_secs_f64())), Cell::new(format!("{bar} {:.1} %", 100.0 * share)))
                }
                None => (
                    Cell { tip: "run on a device: its time is the device's, not measured here".into(), ..Cell::weak("not measured") },
                    Cell::weak(""),
                ),
            };
            let runs = r.runs.map_or(Cell::weak(""), |n| Cell::new(n.to_string()));
            let instance = r.instance.as_deref().map_or(Cell::weak(""), |n| Cell::new(format!("{:.3}", 1e3 * instance_sum(n).as_secs_f64())));
            vec![what, ms, share, runs, instance]
        })
        .collect()
}

/// Over how many frames that measured it a node's times are averaged: its time from one frame to
/// the next jitters by more than the eye can read.
pub const WINDOW: usize = 8;

/// What a node cost of the frames, averaged ([`Heat::costs`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InstanceCost {
    /// Its measured functions' wall time, averaged over the frames kept of it.
    pub took: Duration,
    /// That time's share of all the nodes' measured time, from 0 to 1.
    pub share: f32,
    /// How many of its functions ran where they are not measured (on a device) in the last frame
    /// that ran it: then what it cost is not known, and it is not shown as cheap.
    pub unmeasured: usize,
}

impl InstanceCost {
    /// What several cost together; `None`: none of them.
    pub fn sum(all: impl Iterator<Item = InstanceCost>) -> Option<InstanceCost> {
        all.reduce(|a, b| InstanceCost { took: a.took + b.took, share: a.share + b.share, unmeasured: a.unmeasured + b.unmeasured })
    }

    /// What is said of it beside its line: its milliseconds and share, or that it is not measured.
    pub fn said(&self) -> String {
        let ms = format!("{:.2} ms", self.took.as_secs_f64() * 1e3);
        match self.unmeasured {
            0 => format!("{ms} · {:.0} %", self.share * 100.0),
            k if self.took.is_zero() => format!("not measured ({k} on a device)"),
            k => format!("{ms} + {k} not measured (on a device)"),
        }
    }
}

/// Per node its time in the last [`WINDOW`] frames that measured it, fed each status its pipeline
/// tells: a frame that ran other nodes takes nothing of it away.
#[derive(Clone, Debug, Default)]
pub struct Heat {
    /// The times last fed: a status seen again is not another frame.
    last: Vec<(String, Option<Duration>)>,
    /// Per node its times kept ([`Status::instance_times`]), oldest first: those of the newest
    /// frame in its order, then the others.
    instances: Vec<(String, VecDeque<InstanceTime>)>,
}

impl Heat {
    /// Keeps the frame `status` says of, if it measured one not kept yet: one that ran nothing
    /// measured nothing, and those kept stay. A node the pipeline holds no more goes.
    pub fn feed(&mut self, status: &Status) {
        if status.times.is_empty() || status.times == self.last {
            return;
        }
        self.last.clone_from(&status.times);
        let mut before = std::mem::take(&mut self.instances);
        for (id, time) in status.instance_times() {
            let kept = before.iter().position(|n| n.0 == id).map(|at| before.remove(at).1);
            let mut kept = kept.unwrap_or_default();
            kept.push_back(time);
            if kept.len() > WINDOW {
                kept.pop_front();
            }
            self.instances.push((id, kept));
        }
        before.retain(|n| status.placement.iter().any(|p| p.0 == n.0));
        self.instances.append(&mut before);
    }

    /// Per node with a time kept (an input or output too: its functions run as well), what it
    /// cost, in the order of the newest frame.
    pub fn costs(&self) -> Vec<(String, InstanceCost)> {
        let cost = |of: &VecDeque<InstanceTime>| InstanceCost {
            took: of.iter().map(|t| t.took).sum::<Duration>() / of.len().max(1) as u32,
            share: 0.0,
            unmeasured: of.back().map_or(0, |t| t.unmeasured),
        };
        let mut costs: Vec<(String, InstanceCost)> = self.instances.iter().map(|(id, of)| (id.clone(), cost(of))).collect();
        let all: Duration = costs.iter().map(|c| c.1.took).sum();
        for c in &mut costs {
            c.1.share = if all.is_zero() { 0.0 } else { c.1.took.as_secs_f32() / all.as_secs_f32() };
        }
        costs
    }
}

/// Per node, what the last frame ran of it and what it cost.
pub type Ran = (Vec<(String, usize)>, Vec<(String, InstanceCost)>);

/// What the last frame ran of each node of `open` and, where its functions are timed, what each
/// cost ([`ran`], [`Heat::costs`]).
pub(crate) fn run(open: &Open) -> Ran {
    // Of a pipeline that does not compile nothing ran: what runs is another.
    let status = open.session.status().filter(|_| open.session.reasons().is_empty());
    let ran = status.map_or(vec![], |s| ran(open.doc.graph(), s));
    let timed = status.is_some() && open.doc.around().options.time_functions;
    (ran, open.session.heat().filter(|_| timed).map_or(vec![], Heat::costs))
}

/// Per node of `graph` the pipeline places, what the last frame ran of it: the most times one
/// of its functions ran. 0: none ran, what they read being as before; more than 1: in rounds.
pub fn ran(graph: &BuiltPipeline, status: &Status) -> Vec<(String, usize)> {
    let placed = graph.instances.iter().filter(|n| status.placement.iter().any(|p| p.0 == n.id));
    let most = |id: &str| {
        let mut runs: Vec<(&str, usize)> = vec![];
        for f in status.ran.iter().filter_map(|r| r.rsplit_once('.').filter(|(n, _)| *n == id).map(|(_, f)| f)) {
            match runs.iter_mut().find(|r| r.0 == f) {
                Some(r) => r.1 += 1,
                None => runs.push((f, 1)),
            }
        }
        runs.iter().map(|r| r.1).max().unwrap_or(0)
    };
    placed.map(|n| (n.id.clone(), most(&n.id))).collect()
}
