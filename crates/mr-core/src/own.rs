//! What a node's functions read of the node itself ([`Port::reads_own`](fn@Port::reads_own)): the
//! edges the system makes for it, which no pipeline states ([`read`]).
//!
//! - Of an output of the node: an asynchronous edge from it.
//! - Of an input of the node: what the node's runs take at it, each value once the run taking it is
//!   made. A node of the system's own ([`taking`]) reads what the input reads, in one part with the
//!   node and so in its runs, and hands it on over such an edge. It stands on the host of the node's
//!   machine wherever the node's others run, so a node whose state is on a device is asked nothing.
//!   None is made for a node whose strategy picked is idle ([`crate::strategy`]): it says nothing.
use crate::pipeline::{BuiltPipeline, EdgeSpec, End, INPUT_PORT, InstanceSpec, Timing};
use crate::{Access, Node, Domain, DynInstance, FnDecl, Invalid, Io, Library, Out, Port, Read, Stored, Value, Why, Write};

/// What the id of a [`taking`] node begins with: no beginning of a name of a pipeline's, which is
/// one word.
const TAKEN: &str = "taken at ";

/// Whether node instance `instance` is the system's own, handing on what a node's runs take at an
/// input: placed by the code it has, on the unit of that node or else on its machine's host.
pub(crate) fn is_taking(instance: &str) -> bool {
    instance.starts_with(TAKEN)
}

/// What joins a pipeline for what its nodes read of themselves.
#[derive(Default)]
pub(crate) struct Own {
    pub(crate) edges: Vec<EdgeSpec>,
    pub(crate) instances: Vec<InstanceSpec>,
    /// The library with the nodes of those node instances; none where there are none.
    pub(crate) lib: Option<Library>,
    /// Each of those nodes and the one it is of, one part's.
    pub(crate) together: Vec<crate::asynchronous::Together>,
    /// The inputs given none, an edge of the pipeline entering them: refused.
    pub(crate) wired: Vec<End>,
    pub(crate) refused: Vec<Invalid>,
}

/// The edges by which the nodes of `pipeline` read what is their own: asynchronous ones, to each
/// input stating it that the node has as it is made. Such an input is bound by the system alone: one
/// an edge of the pipeline enters is given none, and is refused (the input, and why). Judged here,
/// of the pipeline as its compiled pipeline states it: the edge made is like any other from then
/// on, an ordinary one where its two parts run as one ([`crate::lockstep`]). Nothing enters one
/// reading an input nothing is bound to.
pub(crate) fn read(pipeline: &BuiltPipeline, lib: &Library) -> Own {
    let mut own = Own::default();
    for instance in &pipeline.instances {
        let Some(decl) = crate::parts::node(lib, pipeline, instance) else { continue };
        let (decl, ..) = crate::features::strip(decl, &pipeline.without(&instance.id));
        let end = |port: &str| End { instance: instance.id.clone(), port: port.into() };
        for (input, of) in decl.inputs.iter().filter_map(|i| Some((i, i.reads_own?))) {
            let to = end(input.name);
            let output = decl.outputs.iter().any(|p| p.name == of);
            let taken = decl.inputs.iter().find(|p| !output && p.name == of);
            if !output && taken.is_none() {
                continue;
            }
            if let Some(e) = pipeline.edges.iter().find(|e| e.to == to) {
                let why = format!("`{to}` reads `{}.{of}`, its own node instance's, by the system alone: leave it unconnected", instance.id);
                own.refused.push(Invalid::new(Why::Twice, pipeline.edge_said(e), why));
                own.wired.push(to);
                continue;
            }
            // One on a far machine is given it there, where its runs are: whichever strategy is
            // picked, both ends being wired alike.
            let there = crate::far::machine_of(pipeline, &instance.id).far().is_some();
            let says = pipeline.given.is_some() || crate::strategy::asks(instance, &decl);
            if taken.is_some() && (there || !says) {
                continue;
            }
            let mut from = end(of);
            if let Some(port) = taken {
                let (Some(e), Some(stored)) = (pipeline.edges.iter().find(|e| e.to == from), port.stored) else { continue };
                let id = format!("{TAKEN}{from}");
                if !own.instances.iter().any(|n| n.id == id) {
                    let node = crate::wire::kept(&format!("{} taken", port.category_name()));
                    let lib = own.lib.get_or_insert_with(|| lib.clone());
                    if lib.listed(node).is_none() {
                        let made = taking(port, stored, lib.native_apis());
                        lib.nodes_mut().push((node, crate::node_maker(move || made.clone())));
                    }
                    own.instances.push(InstanceSpec { node: node.into(), unit: instance.unit.clone(), ..InstanceSpec::system(id.clone(), instance.places.clone()) });
                    own.edges.push(EdgeSpec { to: End { instance: id.clone(), port: INPUT_PORT.into() }, observe: None, ..e.clone() });
                    own.together.push((None, vec![instance.id.clone(), id.clone()]));
                }
                from = End { instance: id, port: INPUT_PORT.into() };
            }
            own.edges.push(EdgeSpec { from, to, timing: Timing::asynchronous(), gates: vec![], observe: None, places: instance.places.clone() });
        }
    }
    own
}

/// Hands on what it reads.
struct Taking(Stored);

impl DynInstance for Taking {
    fn call(&mut self, _: usize, io: &mut Io) {
        let words = (self.0.upload)(io.value(0).expect("bound"));
        io.put_value(0, (self.0.download)(&words, None, self.0.held) as Value);
    }
}

/// The part handing on what a node's runs take at its input `port`, of the stored form `stored`.
fn taking(port: &Port, stored: Stored, apis: Vec<&'static str>) -> Node {
    let bare = Port { name: INPUT_PORT, hears: None, reads_own: None, need: crate::Need::Always, ..port.clone() };
    Node {
        inputs: vec![bare.clone()],
        outputs: vec![bare],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::AtAny }],
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis,
            ..FnDecl::new("take", Domain::Once)
        }],
        doc: "What a node instance's runs take at one of its inputs, handed on.",
        ..Node::new(crate::instance_maker(move |_| Box::new(Taking(stored))))
    }
}
