//! What a node keeps on disk and is given back ([`Port::kept_as`](fn@Port::kept_as)): the system
//! reads it before the node's run and writes it after, the node opening no file.
//!
//! A node of the system's own stands at each such input, giving the value read for this run, else
//! the empty one. Whether to look is told by the labels ([`crate::label`]), known before the run:
//! a node folding changes into its state looks once, in the first run anything of them is in it; any
//! other each time its data is another. What is found is held in that very run, so the part waits
//! for the disk, and nothing the node was to take in is lost or taken in twice.
//!
//! A file is named by three digests: of the data the value was made of (its output's name and
//! type, and the labels of the inputs its maker read), of its maker's code, and its label. A node looks
//! for its own, which is the very value it would make; else for one another component of the
//! library left of the same data, its code as it is now. Its own at other settings it leaves alone:
//! a knob set would change nothing. What it makes from another's file is labelled so.
//!
//! What a run made anew is given to be written once the run is over ([`on_disk::write_later`]).
//! Its first value since its state began stays, being what the next process begins from; each of
//! a later state of its data takes the place of the one before.
use crate::{
    Component, DynNode, FnDecl, Io, Knobs, Library, Need, Port, Read,
    label::{Digest, Label, Labelled},
    model::{Domain, Out, Write},
    on_disk::{self, Data, Later},
    structure::BuiltStructure,
};
use super::{
    Failure, Program, another,
    failure::{Invalid, invalid},
    labels::Kept,
    nodes::{Making, Object},
    system::{native_apis, system_component},
};

/// A node keeping an output on disk: the node, the output, and the system's node giving it back.
#[derive(Clone, Copy)]
pub(super) struct Keeping {
    pub(super) node: usize,
    pub(super) output: usize,
    giver: usize,
}

/// What was kept, as words, and its extent, of a grid.
type Words = (Vec<u32>, Option<[u32; 2]>);

/// Gives back what was kept: what was read for this run, of its extent; no words: the empty value.
struct GivesBack {
    port: Port,
    words: Vec<u32>,
    extent: Option<[u32; 2]>,
}

impl DynNode for GivesBack {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = self.port.stored.expect("checked: stored");
        io.outputs[0] = Some((stored.download)(&self.words, None, stored.held));
    }
    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        vec![self.extent]
    }
}

/// Why an input of `c` cannot be given back what the output it names was kept as, if so.
pub(super) fn misfit(c: &Component) -> Option<String> {
    c.inputs.iter().find_map(|p| {
        let output = p.kept_as?;
        let said = |why: String| Some(format!("its input `{}` is given back what `{output}` was kept as on disk, {why}", p.name));
        let Some(o) = c.outputs.iter().find(|o| o.name == output) else {
            return said("which is no output of it: name the output to keep".into());
        };
        if o.typed() != p.typed() {
            let (ours, theirs) = (p.category_name(), o.category_name());
            return said(format!("and is of another type, {ours} for {theirs}: declare it of the output's"));
        }
        if o.stored_form().is_none() || p.stored_form().is_none() {
            return said(format!("and {} has no stored form to be kept in: keep an output of a stored type, or state one of this ([`Port::stored`])", p.category_name()));
        }
        if p.need != Need::Optional {
            return said("and is empty where nothing was: declare it optional".into());
        }
        None
    })
}

/// The nodes of `callers`, the caller's part of `structure`, that keep what they make on disk, each
/// refused; none in a far machine's part of a program, or a check's, which keep nothing there.
pub(super) fn in_the_callers(callers: &BuiltStructure, lib: &Library, structure: &BuiltStructure) -> Vec<Invalid> {
    if structure.given.is_some() || structure.checked {
        return vec![];
    }
    let keeps = |n: &crate::structure::NodeSpec| crate::parts::component(lib, structure, n)?.inputs.iter().find_map(|i| i.kept_as);
    let refused = |n: &crate::structure::NodeSpec| {
        let output = keeps(n)?;
        Some(invalid(&n.id, format!(
            "it keeps `{output}` on disk and waits for the disk to be given it back, and the part of the structure its caller asks for waits for nothing: read what `{}` makes over an asynchronous edge",
            n.id
        )))
    };
    callers.nodes.iter().filter_map(refused).collect()
}

/// The nodes keeping what they make on disk, each with the system's node giving it back made and
/// bound to its input.
pub(super) fn bind(m: &mut Making, errors: &mut Vec<Invalid>) -> Vec<Keeping> {
    let mut all = vec![];
    for node in 0..m.nodes.len() {
        let n = &m.nodes[node];
        let kept: Vec<(usize, usize)> = n.decl.inputs.iter().enumerate().filter_map(|(i, p)| {
            Some((i, n.decl.outputs.iter().position(|o| Some(o.name) == p.kept_as)?))
        }).collect();
        for (input, output) in kept {
            let host = match m.host() {
                Ok(host) => host,
                Err(e) => {
                    errors.push(e);
                    return all;
                }
            };
            let n = &m.nodes[node];
            let (id, port) = (format!("kept {}.{}", n.id, n.decl.outputs[output].name), n.decl.inputs[input].clone());
            if port.held != n.decl.outputs[output].held {
                errors.push(invalid(&n.id, format!("its input `{}` holds other parts than `{}`, which it is given back: read the same parts of both", port.name, n.decl.outputs[output].name)));
                continue;
            }
            let give = FnDecl {
                // What was read for it is its state.
                reads: vec![Read::State],
                writes: vec![Write::Output { port: 0, how: Out::One }],
                apis: native_apis(m.lib),
                ..FnDecl::new("give", Domain::Once)
            };
            let decl = system_component("Gives back what a node kept on disk.", port.clone().handed_on(), give, vec![]);
            let object = Object::Made(Box::new(GivesBack { port, words: vec![], extent: None }));
            let giver = m.add((id, ""), decl, Knobs::default(), object, host);
            m.nodes[node].bound[input] = Some(m.nodes[giver].slots[0]);
            all.push(Keeping { node, output, giver });
        }
    }
    all
}

/// The digests of what a node makes in this run.
struct Digests {
    /// Of the data it is made of; of its maker's code; its label.
    data: Label,
    code: Label,
    label: Label,
    /// It is state folded from changes.
    folds: bool,
}

impl Digests {
    /// The name of its file.
    fn file(&self) -> String {
        format!("{}{}{}", self.data, self.code, self.label)
    }
}

/// The digest of the maker's code in the name of a file.
fn code_in(file: &str) -> Option<&str> {
    file.get(32..64)
}

impl Program {
    /// The digests of what node `k` keeps of this run; none where it has no label, or nothing is
    /// in it yet.
    fn digests(&mut self, k: Keeping) -> Option<Digests> {
        let Labelled::As(made) = self.label_at(k.node, k.output) else { return None };
        if !made.any {
            return None;
        }
        let mut of = self.making(k.node, k.output).ok()?;
        let port = &self.plan.nodes[k.node].decl.outputs[k.output];
        of.reads.sort_by_key(|r| r.0);
        let mut data = Digest::of("data").text(port.name).text(&port.category_name()).words(&[port.held]);
        for (name, label) in &of.reads {
            data = data.text(name).label(label.said().ok()?);
        }
        Some(Digests { data: data.end(), code: of.code, label: made.label, folds: of.folds })
    }

    /// Before a run: gives each node keeping what it makes what was kept of this run's data, where
    /// it has not taken that in yet. A file that is damaged fails the program, naming it.
    pub(super) fn read_kept(&mut self) {
        for k in self.keeping.clone() {
            if self.failed.is_some() {
                return;
            }
            let id = self.plan.nodes[k.node].id.clone();
            let found = self.digests(k);
            let looked = self.labels.kept.get(&id).and_then(|s| s.looked);
            let stands = found.as_ref().is_some_and(|d| !d.folds && looked == Some(d.label));
            if stands {
                continue;
            }
            let goes_on = found.as_ref().is_some_and(|d| d.folds && looked.is_some());
            let mut given = (vec![], None);
            if found.is_some() && !goes_on {
                // What it began from before is nothing to what it makes of this data.
                self.labels.begins_from(&id, None);
                match self.look(k, &id) {
                    Ok(value) => given = value.unwrap_or_default(),
                    Err(why) => self.failed = Some(Failure::new(&id, why)),
                }
            }
            self.give_back(k, given);
        }
    }

    /// What was kept of this run's data for node `k`, `id`: its words and extent.
    fn look(&mut self, k: Keeping, id: &str) -> Result<Option<Words>, String> {
        let (Some(own), Ok(data)) = (self.digests(k), Data::of_user()) else { return Ok(None) };
        let component = self.plan.nodes[k.node].component.clone();
        let read = |file: &str| crate::scheduler::waiting(|| data.read(file));
        let mut found = read(&own.file())?.map(|v| (own.file(), v));
        if found.is_none() {
            let of_others = crate::scheduler::waiting(|| data.under(&own.data.to_string()));
            for (file, maker) in of_others {
                let as_now = maker != component && self.code_of(&maker).is_ok_and(|c| code_in(&file) == Some(&c.to_string()));
                // Gone meanwhile, the next.
                if as_now && let Some(v) = read(&file)? {
                    self.labels.begins_from(id, Some(Digest::of("file").text(&file).end()));
                    found = Some((file, v));
                    break;
                }
            }
        }
        let Some((file, value)) = found else { return Ok(None) };
        let label = self.digests(k).map(|d| d.label);
        let kept = self.labels.kept.entry(id.into()).or_default();
        kept.at = label;
        let port = &self.plan.nodes[k.node].decl.outputs[k.output];
        let element = port.stored_form().expect("checked: stored").words * 4;
        let extent = match value.extent[..] {
            [] => None,
            [w, h] => Some([w, h]),
            _ => return Err(format!("the data kept as {file} by `{}` is of {} sides, not of a grid", value.maker, value.extent.len())),
        };
        if !value.bytes.len().is_multiple_of(element) {
            return Err(format!("the data kept as {file} by `{}` is no whole elements of `{}`", value.maker, port.category_name()));
        }
        let words = value.bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        Ok(Some((words, extent)))
    }

    /// The system's node of `k` gives `words` from now on.
    fn give_back(&mut self, k: Keeping, (words, extent): Words) {
        let object = self.dynamic[k.giver].as_any_mut().downcast_mut::<GivesBack>().expect("made by the system");
        let changed = object.words != words;
        (object.words, object.extent) = (words, extent);
        let id = self.plan.nodes[k.giver].id.clone();
        self.input_changed(&id, changed);
    }

    /// After a run: what each node keeping what it makes made anew in it is given to be written.
    pub(super) fn keep(&mut self) {
        for k in self.keeping.clone() {
            let Some(d) = self.digests(k) else { continue };
            let node = &self.plan.nodes[k.node];
            let (id, maker, slot) = (node.id.clone(), node.component.clone(), node.slots[k.output]);
            let kept = self.labels.kept.entry(id.clone()).or_default();
            kept.looked = Some(d.label);
            if kept.at == Some(d.label) {
                continue;
            }
            let words = self.output_words(slot);
            if words.is_empty() {
                continue;
            }
            let extent = self.slots[slot].extent.map_or(vec![], |e| e.to_vec());
            let file = d.file();
            let writer = *self.labels.writer.get_or_insert_with(another);
            let kept: &mut Kept = self.labels.kept.get_mut(&id).expect("entered above");
            let begun = kept.at.replace(d.label).is_some();
            let instead = kept.later.take();
            kept.later = begun.then(|| file.clone());
            on_disk::write_later((writer, id), Later { file, maker, extent, words, instead: instead.into_iter().collect() });
        }
    }
}
