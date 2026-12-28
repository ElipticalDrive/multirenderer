//! A library whose back ends record the sources they build: to show what a pipeline builds, and
//! what it does not.
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mr_core::{ApiDecl, Backend, Bind, Buf, Built, Calls, DynInstance, Group, Invalid, Io, Library, Plan};

/// The sources a library's back ends have built.
pub type Sources = Arc<Mutex<Vec<String>>>;

struct Recording(Box<dyn Backend>, Sources);

impl Backend for Recording {
    fn device_name(&self) -> String {
        self.0.device_name()
    }
    fn gone(&self) -> Option<String> {
        self.0.gone()
    }
    fn offers(&self, plan: &Plan, n: usize, f: usize) -> Result<(), String> {
        self.0.offers(plan, n, f)
    }
    fn can_fuse(&self, plan: &Plan, reader: (usize, usize), writer: (usize, usize)) -> Result<(), String> {
        self.0.can_fuse(plan, reader, writer)
    }
    fn build(&self, plan: &Plan, n: usize, f: usize) -> Result<(Built, Vec<Bind>), Invalid> {
        if let Some(src) = self.0.source(plan, n, f) {
            self.1.lock().unwrap().push(src);
        }
        self.0.build(plan, n, f)
    }
    fn build_note(&self, built: &Built) -> String {
        self.0.build_note(built)
    }
    fn bakes_knobs(&self, plan: &Plan, n: usize) -> bool {
        self.0.bakes_knobs(plan, n)
    }
    fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
        self.0.call(instance, f, io)
    }
    fn call_built(&self, built: &Built, group: &mut Group) {
        self.0.call_built(built, group)
    }
    fn run(&self, built: &Built, binds: &[Option<&Buf>], calls: Calls<'_>, extent: [u32; 2], limit: Option<Duration>) {
        self.0.run(built, binds, calls, extent, limit)
    }
    fn upload(&self, words: &[u32]) -> Buf {
        self.0.upload(words)
    }
    fn alloc(&self, words: usize) -> Buf {
        self.0.alloc(words)
    }
    fn copy(&self, buf: &Buf, words: usize, into: Option<Buf>) -> Buf {
        self.0.copy(buf, words, into)
    }
    fn read(&self, bufs: &[(&Buf, usize)], into: &mut [Vec<u32>]) {
        self.0.read(bufs, into)
    }
}

/// The library with its probes, every API's back end recording the sources it builds into `sources`.
pub fn library(sources: &Sources) -> Library {
    recording(crate::library().into_library(), sources, |_| true)
}

/// `lib`, the back ends of its APIs `which` takes recording the sources they build into
/// `sources`.
pub fn recording(mut lib: Library, sources: &Sources, which: impl Fn(&ApiDecl) -> bool) -> Library {
    for (_, api) in lib.apis_mut().iter_mut().filter(|(_, a)| which(a)) {
        let (inner, sources) = (api.open.clone(), sources.clone());
        api.open = mr_core::opener(move |device| Ok(Box::new(Recording(inner(device)?, sources.clone()))));
    }
    lib
}

/// The image the first run of `g` shows, settled ([`crate::first_settled`]; its output `image`,
/// pixels as r, g, b), the parts of each edge holding any, and the sources built: `g` holding `world`
/// ([`crate::planted`]) compiled in [`library`] recording them, its size `size` and what `set` sets.
/// `None` where the device does not open here.
pub fn image(g: &mr_core::BuiltPipeline, size: [u32; 2], world: mr_parts::World, set: impl FnOnce(&mut mr_core::CompiledPipeline)) -> Option<Shown> {
    let sources = Sources::default();
    let options = mr_core::Options::default();
    let mut lib = library(&sources);
    let g = &crate::planting(g, &mut lib, world);
    let p = match mr_core::CompiledPipeline::compile_with(g, &lib, options) {
        Ok(p) => p,
        Err(e) if crate::unopened(&e) => return None,
        Err(e) => panic!("{e:?}\n{g}"),
    };
    let edges = p.edges().iter().filter(|e| !e.parts.is_empty()).map(|e| (e.edge.clone(), e.parts.clone())).collect();
    let mut p = crate::running(p);
    set(&mut p);
    mr_parts::set_size(&mut p, size).unwrap();
    let f = crate::first_settled(&mut p);
    let words = f.into_iter().find(|o| o.name == "image").expect("image").words;
    let built = std::mem::take(&mut *sources.lock().unwrap());
    Some((words.chunks(3).map(|c| [c[0], c[1], c[2]].map(f32::from_bits)).collect(), edges, built))
}

/// What [`image`] gives: the pixels (r, g, b), each edge holding parts with its parts, the
/// sources built.
pub type Shown = (Vec<[f32; 3]>, Vec<(String, Vec<&'static str>)>, Vec<String>);
