//! Node instances the system makes: the empty value of a type, a stored value that crossed or
//! arrived.

use crate::{Node, DynInstance, FnDecl, Io, Knobs, Library, Port, model::{Domain, Need, Out, Write}};
use super::node_instances::{Making, Object};

/// A node instance made only by the system and never called natively: what native code needs of it,
/// the system gives without it. Or one standing for a node instance's object in a part that calls
/// none ([`stands_uncalled`]).
struct NotCalled;

impl DynInstance for NotCalled {
    fn call(&mut self, _: usize, _: &mut Io) {
        unreachable!("the system gives this node instance's value itself")
    }

    fn begin_anew(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Their [`crate::Node::new`]: the system makes its node instances' objects itself.
fn made_by_the_system(_: &Knobs) -> Box<dyn DynInstance> {
    Box::new(NotCalled)
}

/// From now on `decl`, of a node instance whose object another part has, makes none of its node: its
/// functions here run apart from the others ([`crate::Node::apart`]), so have no state of it, and
/// none is called on it. A part that comes to call one is compiled anew, with an object of its own
/// ([`is_uncalled`]).
pub(super) fn stands_uncalled(decl: &mut Node) {
    decl.new = crate::instance_maker(made_by_the_system);
}

/// Whether `object` only stands for a node instance's, never called.
pub(super) fn is_uncalled(object: &dyn DynInstance) -> bool {
    object.as_any().is::<NotCalled>()
}

/// A stored value open functions read, given where they are made again over words that
/// crossed or arrived: the words given last, in its type's stored form (whole elements of it;
/// none: the value of no words).
struct Carried {
    port: crate::Port,
    words: Vec<u32>,
}

impl DynInstance for Carried {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = self.port.stored.expect("a carried value is stored");
        let whole = self.words.len() - self.words.len() % stored.words.max(1);
        io.outputs[0] = Some((stored.download)(&self.words[..whole], None, stored.held));
    }

    fn takes_words(&self) -> bool {
        true
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.words.clone()]
    }

    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.words = words.into_iter().next().unwrap_or_default();
    }

    fn begin_anew(&mut self) -> Result<(), String> {
        self.words.clear();
        Ok(())
    }
}

/// The system's node instance with one output `out` and one function writing it, `function`.
pub(super) fn system_node(doc: &'static str, out: Port, function: FnDecl, code: Vec<(&'static str, &'static str)>) -> Node {
    Node {
        outputs: vec![Port { need: Need::Always, within: vec![], ..out }],
        functions: vec![function],
        code,
        doc,
        ..Node::new(crate::instance_maker(made_by_the_system))
    }
}

/// Makes the node instance giving a stored value that crossed or arrived ([`Carried`]) as node
/// instance `id`, of the type of `port`, run where node instance `beside` runs (the gate or
/// arriving node instance, any native API); returns it. Its one function, once a run, writes the
/// value whole.
pub(super) fn carried_instance(m: &mut Making, id: String, port: Port, beside: usize) -> usize {
    let give = FnDecl {
        writes: vec![Write::Output { port: 0, how: Out::One }],
        apis: m.lib.native_apis(),
        pure: false,
        ..FnDecl::new("give", Domain::Once)
    };
    let decl = system_node("Gives a stored value open functions read, as it crossed or arrived.", port.clone().handed_on(), give, vec![]);
    m.add((id, ""), decl, Knobs::default(), Object::Made(Box::new(Carried { port, words: vec![] })), m.exec[beside].clone())
}

/// Makes the node instance of the empty value of the type of `port` (which states one) for `slot`,
/// run where node instance `beside` runs, and records it ([`Making::empty`]); once per slot.
pub(super) fn empty_for(m: &mut Making, slot: usize, port: &Port, beside: usize) {
    let Some(value) = port.empty else { return };
    if m.empty.contains_key(&slot) {
        return;
    }
    let decl = empty_instance(port, value, m.lib);
    let z = m.add((format!("the empty {}", port.category_name()), ""), decl, Knobs::default(), Object::Made(Box::new(NotCalled)), m.exec[beside].clone());
    m.empty.insert(slot, z);
}

/// The system's node instance of the empty value of the type of `port` (stated as `empty`): one
/// open function writing an output named `value`, its code the type's, for every native API and
/// every API the type states code for.
fn empty_instance(port: &Port, empty: crate::Empty, lib: &Library) -> Node {
    let mut apis = lib.native_apis();
    for &(a, _) in empty.code {
        if !apis.contains(&a) {
            apis.push(a);
        }
    }
    let function = FnDecl {
        writes: vec![Write::Output { port: 0, how: Out::Callable }],
        apis,
        ..FnDecl::new("empty", Domain::Open)
    };
    let out = Port { name: "value", offers: empty.offers.to_vec(), ..port.clone() };
    system_node("The empty value of a type of open functions.", out, function, empty.code.to_vec())
}
