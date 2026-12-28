//! What a generator promises whoever reads it: each stored output runs natively and gives the same
//! three runs when made again (the same seed: its knobs at their defaults), and in every GPU API its
//! code offers what it gives natively. An output of open functions is skipped, saying so.
use mr_core::feed::Generated;
use mr_core::meta::meaning;
use mr_core::pipeline::InstanceSpec;
use mr_core::{BuiltPipeline, CompiledPipeline, FnDecl, Library, Meaning, Node, Port, Topology, UnitSpec, Write};
use mr_testing::{end, instance_of, link, unopened};

use crate::nodes::Tested;

pub fn test(of: &Tested, name: &str) {
    let (lib, c) = (&of.lib, of.node(name));
    if meaning(lib, &c) != Some(Meaning::Generator) {
        return;
    }
    let _keep = mr_core::Keep::new();
    for o in &c.outputs {
        if o.stored_form().is_none() {
            println!("{name}.{}: no stored values: skipped (read only through its readers' checks)", o.name);
            continue;
        }
        let all_runs = || stored_runs(lib, name, o.name, None).expect("natively");
        let (first, again) = (all_runs(), all_runs());
        let alike = first.iter().zip(&again).all(|((x, _), (y, _))| x == y);
        assert!(alike, "{name}.{}: made again with the same knobs, it gives otherwise", o.name);
        println!("{name}.{}: runs natively; three runs alike when made again", o.name);
    }
    let on_both: Vec<_> = stored_on_both(lib).into_iter().filter(|(g, ..)| *g == name).collect();
    if on_both.is_empty() {
        println!("{name}: no stored output with code natively and on the GPU: that comparison skipped");
    }
    for (_, port, apis) in &on_both {
        println!("{name}.{port}: compared natively and in {}", apis.join(", "));
    }
    let differing = stored_differing(lib, on_both);
    assert!(differing.is_empty(), "{differing:#?}");
}

/// One run of an output: its words and their stored form.
pub type Shown = (Vec<u32>, mr_core::Stored);

/// The generator of number `nth` of those the type of `input` lists, the last where there are
/// fewer: its name, its declaration and its output of the type.
pub fn listed_at(lib: &Library, input: &Port, nth: usize) -> Option<(&'static str, Node, &'static str)> {
    let gives = |g: &&'static str| {
        let c = lib.node(g)?;
        let port = c.outputs.iter().find(|o| o.typed() == input.typed())?.name;
        Some((*g, c, port))
    };
    input.generators.iter().filter_map(gives).take(nth + 1).last()
}

/// Feeds each input of node instance `into` of `g` (node `c`) but `but` from the generator of number
/// `nth` of those its type lists ([`listed_at`]), node instance `INTO_i{K}` for input K, and so on,
/// each input of a generator (a ray query reads a volume) fed alike.
pub fn fed(g: &mut Generated, lib: &Library, into: &str, c: &Node, but: Option<usize>, nth: usize) {
    for (i, input) in c.inputs.iter().enumerate().filter(|&(i, _)| Some(i) != but) {
        let (from, made, port) = listed_at(lib, input, nth).unwrap_or_else(|| panic!("no generator gives input `{}` of `{into}`", input.name));
        let id = format!("{into}_i{i}");
        g.instance(instance_of(&id, from), true);
        g.edge(lib, link(&format!("{id}.{port}"), &format!("{into}.{}", input.name)));
        fed(g, lib, &id, &made, None, nth);
    }
}

/// A pipeline of the one unit `k`, on the device `device`.
pub fn on_device(device: &str) -> Generated {
    Generated::new(BuiltPipeline { topology: Topology { units: vec![UnitSpec::on("k", &[device])], ..Topology::default() }, ..BuiltPipeline::default() })
}

/// The node instance `id` of `node`, in the unit `k`.
pub fn in_k(id: &str, node: &str) -> InstanceSpec {
    InstanceSpec { unit: Some("k".into()), ..instance_of(id, node) }
}

/// Three runs of the first output of `g`; `None` where the device does not open.
pub fn three_runs(lib: &Library, g: &Generated) -> Option<Vec<Shown>> {
    all_runs(lib, g, 3)
}

/// The first `n` runs of the first output of `g`, each taken settled
/// ([`CompiledPipeline::settled_stored`]), so that run K shows the value K of what feeds
/// it; `None` where the device does not open.
pub fn all_runs(lib: &Library, g: &Generated, n: usize) -> Option<Vec<Shown>> {
    let mut p = match CompiledPipeline::compile_fed(g, lib, Default::default()) {
        Ok(p) => p,
        Err(e) if unopened(&e) => return None,
        Err(e) => panic!("{}{e:?}", g.joined()),
    };
    let mut one_run = || {
        p.settled_stored().unwrap_or_else(|f| panic!("{}{f}", g.joined())).remove(0)
    };
    Some((0..n).map(|_| one_run()).map(|(_, words, stored)| (words.to_vec(), stored)).collect())
}

/// Every generator's stored output written by a function with code on a native API and on
/// others: the generator, the port and those other APIs.
pub fn stored_on_both(lib: &Library) -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
    let native = |a: &str| lib.apis().iter().any(|(n, d)| *n == a && d.facts.native);
    let mut out = vec![];
    for p in lib.made().parts.iter().filter(|p| p.meaning == Some(Meaning::Generator)) {
        for (at, port) in p.node.outputs.iter().enumerate().filter(|(_, o)| o.stored_form().is_some()) {
            let writes = |f: &&FnDecl| f.writes.iter().any(|w| matches!(w, Write::Output { port, .. } if *port == at));
            for f in p.node.functions.iter().filter(writes) {
                let others: Vec<&'static str> = f.apis.iter().copied().filter(|a| !native(a)).collect();
                if f.apis.iter().any(|a| native(a)) && !others.is_empty() {
                    out.push((p.name, port.name, others));
                }
            }
        }
    }
    out
}

/// Three runs of `generator`'s stored output `port` as [`stored_made`] states them; `None` where
/// the device does not open.
pub fn stored_runs(lib: &Library, generator: &str, port: &str, api: Option<&str>) -> Option<Vec<Shown>> {
    three_runs(lib, &stored_made(lib, generator, port, api))
}

/// The pipeline showing `generator`'s stored output `port`, natively or, where one is given, in the
/// GPU API `api`, what it reads made by the generators listed first.
pub fn stored_made(lib: &Library, generator: &str, port: &str, api: Option<&str>) -> Generated {
    let (mut g, instance) = match api {
        None => (Generated::new(BuiltPipeline::default()), instance_of("g", generator)),
        Some(api) => (on_device("gpu"), InstanceSpec { api: Some(api.into()), ..in_k("g", generator) }),
    };
    g.instance(instance, true);
    let c = lib.node(generator).expect("a node");
    fed(&mut g, lib, "g", &c, None, 0);
    g.output(lib, "out".into(), end(&format!("g.{port}")));
    g
}

/// Where each of `on_both` (as [`stored_on_both`] gives them) differs on a GPU API from
/// natively, run by run, in its type's measure (skipped, saying so, where the GPU cannot
/// be opened); worked through in [`mr_core::scoring::in_spans`].
pub fn stored_differing(lib: &Library, on_both: Vec<(&'static str, &'static str, Vec<&'static str>)>) -> Vec<String> {
    mr_core::scoring::in_spans(&on_both, |some| some.iter().flat_map(|(generator, port, apis)| differing_on(lib, generator, port, apis)).collect())
}

/// Where `generator`'s stored output `port` differs in each of `apis` from natively, for
/// [`stored_differing`].
pub fn differing_on(lib: &Library, generator: &str, port: &str, apis: &[&str]) -> Vec<String> {
    let mut out = vec![];
    let native = stored_runs(lib, generator, port, None).expect("natively");
    for api in apis {
        let Some(gpu) = stored_runs(lib, generator, port, Some(api)) else {
            eprintln!("SKIPPED: {generator} on the GPU");
            continue;
        };
        for (f, ((x, stored), (y, _))) in native.iter().zip(&gpu).enumerate() {
            let mut compared = mr_core::scoring::Compared::new(port, stored);
            compared.add(x, y);
            let differing: usize = compared.kinds.iter().map(|k| k.count).sum();
            if x.len() != y.len() || differing > 0 {
                out.push(format!("{generator}.{port} in {api}, run {f}: {differing} elements differ from natively ({} against {} words)", y.len(), x.len()));
            }
        }
    }
    out
}
