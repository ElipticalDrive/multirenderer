//! The code the native API writes around a node's functions, from their declarations alone, calls
//! them as their authors wrote them: quickly, over pipelines drawn, so that a change of how a call
//! is written, or of how a function is declared, is seen before the whole library is run. Of every
//! node that is no generator, pipelines are grown from it ([`sample_from`]) and compiled on the
//! host twice: apart, for the source of each function as built with nothing computed in it, and
//! fused, for the sources the compiler asks of the API, which are noted and not built. All of them
//! are type checked by rustc as one crate (`Backend::type_checked`, nothing made or run).
//!
//! `scalar_calls` holds the same of the pipelines of the checks, the generators among their node
//! instances, and takes minutes.
use mr_core::scoring::Bench;
use mr_core::sample::sample_from;
use mr_core::{ApiDecl, Backend, Bind, Built, BuiltPipeline, CompiledPipeline, Invalid, Options, Plan, Why};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// How many pipelines are compiled per node, and among how many seeds they are sought.
const PIPELINES: usize = 3;
const SEEDS: u64 = 12;

/// The builds asked for: the text of each, with the function it is of.
type Asked = Arc<Mutex<BTreeMap<String, String>>>;

/// The back end of an API that builds functions together, noting each build it is asked for and making none.
struct Noting(Box<dyn Backend>, Asked);

impl Backend for Noting {
    fn can_fuse(&self, plan: &Plan, reader: (usize, usize), writer: (usize, usize)) -> Result<(), String> {
        self.0.can_fuse(plan, reader, writer)
    }
    fn build(&self, plan: &Plan, n: usize, f: usize) -> Result<(Built, Vec<Bind>), Invalid> {
        let of = format!("{} of `{}`", plan.name(n, f), plan.instances[n].node);
        self.1.lock().unwrap().entry(self.0.source(plan, n, f).expect("a source of what is fused")).or_insert(of);
        Err(Invalid::new(Why::NotBuilt, plan.name(n, f), "noted alone"))
    }
}

/// `g` on the host, whatever its node instances were placed on.
fn on_the_host(mut g: BuiltPipeline) -> BuiltPipeline {
    g.topology.units.clear();
    for n in &mut g.instances {
        (n.unit, n.api) = (None, None);
        n.on.clear();
    }
    g
}

#[test]
fn every_function_is_called_as_its_author_wrote_it() {
    let _keep = mr_core::Keep::new();
    let lib = mr_testing::library();
    let backend = mr_testing::fusing_backend(&lib).expect("a native API that fuses");
    let asked = Asked::default();
    let noting: Bench = {
        let mut lib = lib.clone();
        let fuses = |a: &&mut (&'static str, ApiDecl)| a.1.facts.native && a.1.facts.fuses;
        for (_, api) in lib.apis_mut().iter_mut().filter(fuses) {
            let (inner, asked) = (api.open.clone(), asked.clone());
            api.open = mr_core::opener(move |device| Ok(Box::new(Noting(inner(device)?, asked.clone()))));
        }
        lib
    };
    let mut apart = BTreeMap::new();
    let (mut covered, mut without) = (BTreeSet::new(), vec![]);
    for &(name, _) in lib.nodes() {
        let (mut compiled, mut why) = (0, None);
        for g in (0..SEEDS).filter_map(|seed| sample_from(&lib, name, seed)).map(on_the_host) {
            let p = match CompiledPipeline::compile_with(&g, &lib, Options { fuse: false, ..Options::default() }) {
                Ok(p) => p,
                Err(e) => {
                    why = e.first().map(ToString::to_string);
                    continue;
                }
            };
            for n in &p.plan().instances {
                for (f, text) in backend.sources_of(p.plan(), &n.id).0 {
                    covered.insert(n.node.clone());
                    apart.entry(text).or_insert(format!("{f} of `{}`", n.node));
                }
            }
            // Refused where a build is noted: what is asked for is what is looked at.
            let _ = CompiledPipeline::compile_with(&g, &noting, Options::default());
            compiled += 1;
            if compiled == PIPELINES {
                break;
            }
        }
        if compiled == 0 {
            without.extend(why.map(|why| format!("{name}: {why}")));
        }
    }
    let fused = std::mem::take(&mut *asked.lock().unwrap());
    let (alone, together) = (apart.len(), fused.len());
    apart.extend(fused);
    let units: Vec<(String, String)> = apart.into_iter().map(|(text, of)| (of, text)).collect();
    let failed = backend.type_checked(&units);
    println!("{alone} functions type checked apart, {together} fused, of {} nodes; no pipeline of:\n{}", covered.len(), without.join("\n"));
    assert!(alone > 0 && together > 0);
    let report: Vec<String> = failed.iter().map(|(n, why)| format!("{n}:\n{why}")).collect();
    assert!(failed.is_empty(), "{} builds do not check:\n{}", failed.len(), report.join("\n"));
}
