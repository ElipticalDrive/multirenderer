//! Taking ports from a planted node and leaving it sound: a function's fact naming a port
//! that does not exist refuses the part where it is listed.
use mr_core::{Node, Domain, GridSize, Out, Port, Read, Write};

/// Where each of `ports` that `keep` holds to stands once the others are gone.
fn left(ports: &[Port], keep: &dyn Fn(&Port) -> bool) -> impl Fn(usize) -> Option<usize> + use<> {
    let kept: Vec<usize> = (0..ports.len()).filter(|&i| keep(&ports[i])).collect();
    move |i| kept.iter().position(|&k| k == i)
}

/// Has `moved` say anew where every input of `c` stands that something names by its index: a read, a
/// domain, a grid's size, the input probed.
fn each_input(c: &mut Node, moved: &dyn Fn(&mut usize)) {
    let sized = |e: &mut GridSize| {
        if let GridSize::Extent { input, .. } = e {
            moved(input)
        }
    };
    c.probes.iter_mut().for_each(moved);
    c.outputs.iter_mut().filter_map(|o| o.extent.as_mut()).for_each(sized);
    for f in &mut c.functions {
        for r in &mut f.reads {
            if let Read::Input { input, .. } = r {
                moved(input)
            }
        }
        match &mut f.domain {
            Domain::Items { input } => moved(input),
            Domain::Grid(e) => sized(e),
            Domain::Once | Domain::Open => {}
        }
        for w in &mut f.writes {
            if let Write::Output { how: Out::Whole(e), .. } = w {
                sized(e)
            }
        }
    }
}

/// Takes from `c` the inputs `keep` refuses: its functions' reads of them go, and whatever
/// names an input left by its index names it where it now stands.
pub fn retain_inputs(c: &mut Node, keep: impl Fn(&Port) -> bool) {
    let now = left(&c.inputs, &keep);
    for f in &mut c.functions {
        f.reads.retain(|r| match r {
            Read::Input { input, .. } => now(*input).is_some(),
            Read::State => true,
        });
    }
    c.inputs.retain(|p| keep(p));
    each_input(c, &|i| *i = now(*i).expect("an input a domain, size or probe names stays"));
}

/// Lists the inputs of `c`, made for a library, in reverse: whatever its declaration names by index
/// names the same input as before, its nodes' own code whatever it finds by itself.
pub fn reverse_inputs(c: &mut Node) {
    let last = c.inputs.len().saturating_sub(1);
    c.inputs.reverse();
    each_input(c, &|i| *i = last - *i);
}

/// Takes from `c` the outputs `keep` refuses: its functions' writes of them go, and a write of
/// an output left names it where it now stands.
pub fn retain_outputs(c: &mut Node, keep: impl Fn(&Port) -> bool) {
    let now = left(&c.outputs, &keep);
    c.outputs.retain(|p| keep(p));
    for f in &mut c.functions {
        f.writes.retain_mut(|w| match w {
            Write::Output { port, .. } | Write::Unread { port, .. } => now(*port).map(|i| *port = i).is_some(),
            Write::State => true,
        });
    }
}
