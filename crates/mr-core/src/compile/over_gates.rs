//! The node instances made again past the gates that open functions cross.

use std::collections::{HashMap, HashSet};

use crate::{asynchronous::stored_beside, backend::Plan, gate, model::{Access, Read}};
use super::{
    Call,
    arrived::{Again, empties_again, remake},
    bind::output_of,
    failure::{Invalid, Why},
    late::{LATE, Late, called_inputs},
    node_instances::{Given, Making, SystemInstance, open_functions},
};

/// Open functions carried across a gate, as the pipeline holds them.
#[derive(Clone)]
pub(super) struct OverGate {
    /// The gate's node instance.
    pub(super) gate: usize,
    /// The slot it is bound to: the open functions on the near side.
    source: usize,
    /// The node instances they are made over on the near side, in the order their words cross.
    pub(super) closure: Vec<usize>,
    /// The node instances made again on the far side, in the same order.
    pub(super) shadows: Vec<usize>,
    /// The stored values their open functions read, each once: (node instance, input) on the near
    /// side, their words crossing after the node instances'.
    pub(super) values: Vec<(usize, usize)>,
    /// The node instances giving each of them on the far side (`Carried`), in the same order.
    pub(super) carried: Vec<usize>,
    /// The slots of the node instances they are made over that may hold their type's empty value
    /// (open functions called through a late or asynchronous edge): (near side, far side), whether
    /// each does crossing after the values.
    pub(super) empties: Vec<(usize, usize)>,
}

/// The open functions carried across gates, and what was made for them.
#[derive(Default)]
pub(super) struct OverGates {
    pub(super) all: Vec<OverGate>,
    /// The functions of the node instances made again with their index among their node's own.
    pub(super) own: HashMap<Call, usize>,
    /// Per gate, the node instance and output its readers call now.
    pub(super) root: HashMap<usize, (usize, usize)>,
    /// The node instances calling what did not cross, the gate refused or bound to what is: unbound
    /// from it.
    pub(super) lost: Vec<usize>,
}

/// What open functions carried across a gate are made over.
struct GateClosure {
    /// Their node instance, then every node instance they call, at any depth.
    instances: Vec<usize>,
    /// Each as it is made again past the gate.
    again: Vec<Again>,
    /// The stored values those read, each once (per value, the place of the node instance reading
    /// it first, and its input).
    values: Vec<(usize, usize)>,
    /// The outputs among them that may hold their type's empty value (place, output).
    empties: Vec<(usize, usize)>,
}

/// How far the walk over the node instances open functions carried across a gate are made over
/// came.
enum Walk {
    Ready(GateClosure),
    /// They call open functions carried across a gate not crossed yet.
    Wait,
    /// They call the open functions of the late edge of this index ([`Late::open`]), not made
    /// yet.
    Late(usize),
}

/// Per gate carrying open functions ([`gate::Gate::open`]): the node instances those functions are
/// made over (their node instance, then every node instance they call, at any depth: through a late
/// edge the node instances made as its source ended the run before ([`Late::make_one`], made here
/// when a gate needs them), through an asynchronous one those made as they arrived
/// (`arrived_shadows`)), made again past the gate ([`gate::across`]: the same node and knobs, open
/// functions only, each calling the next as there), their state given whenever the gate has carried
/// their words (`CompiledPipeline::cross_closure`); a stored value they read crosses beside those
/// words, each once, and is given on the far side by a node instance of its own (`Carried`); an
/// output that may hold its type's empty value is made so past the gate where it held it
/// ([`OverGate::empties`]); every input bound to the gate, in this run or late, bound to the first
/// one's output instead.
/// `arrived_own`: the functions of the node instances made for what arrived with their index among
/// their node's own. With them, what is refused.
pub(super) fn crossed_shadows(
    m: &mut Making,
    given: Given,
    late: &mut Late,
    arrived_own: &HashMap<Call, usize>,
) -> (OverGates, Vec<Invalid>) {
    let is = |id: &str| matches!(SystemInstance::of(given, id), Some(SystemInstance::Gate(g)) if given.gates[g].open());
    let pending = (0..m.instances.len()).filter(|&n| is(&m.instances[n].id)).collect();
    let mut walker = Walker { m, late, arrived_own, pending, done: OverGates::default() };
    let mut errors = vec![];
    // A gate whose open functions call ones carried across another gate waits for that one.
    while !walker.pending.is_empty() {
        let before = walker.pending.len();
        let mut k = 0;
        while k < walker.pending.len() {
            let g = walker.pending[k];
            let Some(source) = walker.m.instances[g].bound[0].filter(|&s| s != LATE) else {
                walker.lose(k);
                continue;
            };
            match walker.walk(source) {
                Ok(Walk::Ready(closure)) => {
                    walker.pending.remove(k);
                    walker.cross(g, source, closure);
                }
                Ok(Walk::Wait) => k += 1,
                // Refused already as it was made.
                Ok(Walk::Late(l)) if walker.late.done[l] => walker.lose(k),
                Ok(Walk::Late(l)) => {
                    if let Err(e) = walker.late.make(walker.m, &[l]) {
                        errors.extend(e);
                        walker.lose(k);
                    }
                }
                Err(reason) => {
                    errors.push(Invalid::new(Why::TypeMismatch, &walker.m.instances[g].id, reason));
                    walker.lose(k);
                }
            }
        }
        if walker.pending.len() == before {
            while let Some(&g) = walker.pending.first() {
                errors.push(Invalid::new(Why::Cycle, &walker.m.instances[g].id, "its open functions call themselves across gates"));
                walker.lose(0);
            }
        }
    }
    (walker.done, errors)
}

/// [`crossed_shadows`] under way.
struct Walker<'a, 'l> {
    m: &'a mut Making<'l>,
    late: &'a mut Late,
    arrived_own: &'a HashMap<Call, usize>,
    /// The gates not crossed yet.
    pending: Vec<usize>,
    done: OverGates,
}

impl Walker<'_, '_> {
    /// The open functions of pending gate `k` do not cross: what calls them is bound to nothing.
    fn lose(&mut self, k: usize) {
        let g = self.pending.remove(k);
        let lost = self.m.rebind(self.m.instances[g].slots[0], None);
        self.done.lost.extend(lost);
        for (l, &((n, i), source)) in self.late.open.iter().enumerate() {
            if source == (g, 0) && !self.late.done[l] {
                self.late.done[l] = true;
                self.m.instances[n].bound[i] = None;
                self.done.lost.push(n);
            }
        }
    }

    /// Whether the open functions of node instance `o` call, at any depth, ones not crossed yet.
    fn calls_pending(&self, o: usize) -> bool {
        let (mut seen, mut todo) = (HashSet::from([o]), vec![o]);
        while let Some(n) = todo.pop() {
            if self.pending.contains(&n) {
                return true;
            }
            for input in called_inputs(self.m, n) {
                let Some(slot) = self.m.instances[n].bound[input].filter(|&s| s != LATE) else { continue };
                let p = output_of(&self.m.instances, slot).expect("an output's slot").0;
                if seen.insert(p) {
                    todo.push(p);
                }
            }
        }
        false
    }

    /// What the open functions in slot `source` are made over, or why they cannot cross.
    fn walk(&self, source: usize) -> Result<Walk, String> {
        let (instances, empty) = (&self.m.instances, &self.m.empty);
        let (first, port) = output_of(instances, source).expect("an output's slot");
        let mut c = GateClosure { instances: vec![], again: vec![], values: vec![], empties: vec![] };
        self.take(&mut c, first);
        if empty.contains_key(&source) {
            c.empties.push((0, port));
        }
        let mut i = 0;
        while i < c.instances.len() {
            let n = c.instances[i];
            let decl = &instances[n].decl;
            for r in open_functions(decl).into_iter().flat_map(|f| &decl.functions[f].reads) {
                let Read::Input { input, how } = *r else { continue };
                let Some(slot) = instances[n].bound[input] else { continue };
                if how != Access::Calls {
                    stored_beside(&decl.inputs[input], &instances[n].id, ("carried across a gate", "cross"))?;
                    if !c.again[i].reads.iter().any(|r| r.0 == input) {
                        // Once however many inputs read its slot.
                        let same = |&(k, b): &(usize, usize)| slot != LATE && instances[c.instances[k]].bound[b] == Some(slot);
                        let v = c.values.iter().position(same).unwrap_or_else(|| {
                            c.values.push((i, input));
                            c.values.len() - 1
                        });
                        c.again[i].reads.push((input, v));
                    }
                    continue;
                }
                if slot == LATE {
                    // Through a late edge: the node instances made as its source ended the run
                    // before, once what they call has crossed.
                    let l = self.late.open.iter().position(|l| l.0 == (n, input)).expect("a late input of open functions");
                    return Ok(if self.calls_pending(self.late.open[l].1.0) { Walk::Wait } else { Walk::Late(l) });
                }
                let (p, port) = output_of(instances, slot).expect("an output's slot");
                if self.pending.contains(&p) {
                    return Ok(Walk::Wait);
                }
                let k = c.instances.iter().position(|&x| x == p).unwrap_or_else(|| self.take(&mut c, p));
                if empty.contains_key(&slot) && !c.empties.contains(&(k, port)) {
                    c.empties.push((k, port));
                }
                c.again[i].calls.push((input, k, port));
            }
            i += 1;
        }
        Ok(Walk::Ready(c))
    }

    /// Adds node instance `n` to closure `c` as it is made again; returns its place there.
    fn take(&self, c: &mut GateClosure, n: usize) -> usize {
        let instance = &self.m.instances[n];
        let own = open_functions(&instance.decl).into_iter().map(|f| self.own_index(n, f)).collect();
        let (id, node, decl, knobs) = (instance.id.clone(), instance.node.clone(), instance.decl.clone(), instance.knobs.clone());
        c.again.push(Again { id, node, decl, knobs, own, calls: vec![], reads: vec![] });
        c.instances.push(n);
        c.instances.len() - 1
    }

    /// The index among its node's own of function `f` of node instance `c` (a node instance made
    /// again as another ended the run before: that one's).
    fn own_index(&self, mut c: usize, mut f: usize) -> usize {
        loop {
            if let Some(&t) = self.done.own.get(&(c, f)).or(self.arrived_own.get(&(c, f))) {
                return t;
            }
            let Some((&o, _)) = self.late.of.iter().find(|&(_, &s)| s == c) else {
                // Made without a feature, its functions are not all its node's.
                return self.m.feature_own.iter().find(|(call, _)| *call == (c, f)).map_or(f, |&(_, t)| t);
            };
            f = open_functions(&self.m.instances[o].decl)[f];
            c = o;
        }
    }

    /// Makes what the open functions gate `g` carries (in slot `source`) are made over again
    /// past it.
    fn cross(&mut self, g: usize, source: usize, closure: GateClosure) {
        let GateClosure { instances: list, again, values, empties } = closure;
        let gate = self.m.instances[g].id.clone();
        let (first, own, carried) = remake(self.m, again, &values, g, &|id| gate::across(id, &gate));
        self.done.own.extend(own);
        let port = self.m.instances[list[0]].slots.iter().position(|&x| x == source).expect("its output");
        let root = self.m.instances[first].slots[port];
        self.m.rebind(self.m.instances[g].slots[0], Some(root));
        for l in self.late.open.iter_mut().filter(|l| l.1 == (g, 0)) {
            l.1 = (first, port);
        }
        self.done.root.insert(g, (first, port));
        // Each output that may hold its type's empty value holds it past the gate where it
        // held it on the near side.
        let slots = empties_again(self.m, empties.iter().map(|&(k, o)| (first + k, o)).collect(), g);
        let near = empties.iter().map(|&(k, o)| self.m.instances[list[k]].slots[o]);
        let empties = near.zip(slots).collect();
        let values = values.into_iter().map(|(k, i)| (list[k], i)).collect();
        let shadows = (first..first + list.len()).collect();
        self.done.all.push(OverGate { gate: g, source, closure: list, shadows, values, carried, empties });
    }
}

/// What must run before what for the gates open functions cross: a gate after the node instances
/// they are made over are written, and before the node instances made again past it are called.
/// Each pair: the later call, the earlier.
pub(super) fn given_after(plan: &Plan, over_gates: &[OverGate]) -> Vec<(Call, Call)> {
    let mut given_after: Vec<(Call, Call)> = vec![];
    for c in over_gates {
        given_after.push(((c.gate, 0), plan.writer[&c.source]));
        for &s in c.shadows.iter().chain(&c.carried) {
            given_after.extend((0..plan.instances[s].decl.functions.len()).map(|f| ((s, f), (c.gate, 0))));
        }
        // The stored values read cross as they are this run (a late one: as it was).
        for &(m, i) in &c.values {
            if let Some(slot) = plan.instances[m].bound[i].filter(|s| !plan.late.contains_key(s))
                && let Some(&w) = plan.writer.get(&slot)
            {
                given_after.push(((c.gate, 0), w));
            }
        }
    }
    given_after
}
