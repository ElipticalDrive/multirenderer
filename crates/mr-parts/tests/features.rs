//! Features at no cost when unused, requested by the view. With the library: the spine lit and
//! unlit (its view requesting lighting or not) differ, each the same on the CPU and
//! the GPU; unlit, no built source holds the lit code or the
//! lights, no edge or input node binds them, and the output says lighting left out;
//! `multirenderer show` lists each output's supported and left-out features; every shipped
//! structure supports per output what its views request. With planted parts
//! and the planted features `shine` and `gleam`, requested by a view each featured part reads
//! (`mr_parts::planted::sight`): two outputs of one structure support different sets, traced
//! through a carrying node, one of a type no feature concerns asked nothing (else refused); an
//! input asks its writer for a feature its own node supports in another kind of information alone;
//! a feature read through a part nothing on the path gives, where something could, is refused, so a
//! shipped mesh whose hits are given no place in the texture map;
//! left out, an input existing only with a feature is not bound (its input node dropped); a
//! function writing only an output existing with a feature is called only with it on, and a reader
//! needing that output of a node made without it is refused naming the edge; a function writing
//! only an output nothing reads is neither built nor called, the feature on or off; an input and an
//! output existing with two features together, natively and on the GPU, are bound and built only
//! with both; open functions of a node made with a feature or without it cross every timing of an
//! edge as themselves, and a node made again for its open functions is made with the features its
//! view requests.
use mr_testing::{gated, group_of, input_node, recorded, show, wired};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use mr_core::{
    Access, ApiType, Builds, Category, Component, Domain, DynNode, Feature, FnDecl, BuiltStructure,
    InputElement, InputRole, Io, Kind, Library, Options, OutputRole, Port, Program, Read, Stored,
    UnitSpec, Value, Write, Why, Invalid,
};
use mr_parts::planted;
use mr_core::structure::{Edge, Gate, Input, Node, Part as _, Structure, Timing};
use mr_testing::{built, placed, set_field};

mr_core::roles! {
    in { glow, x, first, share, second, glimmer, gleam, y, f, h, view }
    out { out, sparkle, f, g, colour, h }
}

mr_core::parts! {
    Planted {
        Base = "base", Extra = "extra", Glimmers = "glimmers", Shiny = "shiny", Pass = "pass",
        Shades = "shades", Dull = "dull", Opaque = "opaque", Clear = "clear", Joined = "joined",
        Halves = "halves", Hand = "hand", Finisher = "finisher", See = "see", Opens = "opens",
        Asks = "asks", Tied = "tied", Formless = "formless", Wordless = "wordless",
        Joins = "joins", Tints = "tints", Dim = "dim", Grained = "grained", Plain = "plain",
        Shines = "shines", Gleams = "gleams", Block = "block", RelayStored = "relay_stored",
        Relay = "relay", TiedRequires = "tied_requires", TiedStored = "tied_stored",
        TiedNowhere = "tied_nowhere", Blind = "blind",
    }
}

const SIZE: [u32; 2] = [64, 40];

/// What a library's back ends record: one per library, so tests run side by side.
#[derive(Default)]
struct Seen {
    /// The sources its back ends built since the last [`Seen::recorded`].
    sources: recorded::Sources,
    /// Calls of the planted `extra.spark`.
    sparks: AtomicU64,
}

impl Seen {
    fn recorded(&self) -> Vec<String> {
        std::mem::take(&mut *self.sources.lock().unwrap())
    }
}

fn library(seen: &Arc<Seen>) -> Library {
    recorded::recording(mr_parts::library(), &seen.sources, |_| true)
}

fn compiled(g: &BuiltStructure, lib: &Library) -> Result<Program, String> {
    Program::compile_with(g, lib, Options { builds: Builds::Wait, ..Options::default() })
        .map_err(|e| mr_core::compile::said(&e))
}

/// [`compiled`], or why it cannot be reached here (`Err(None)`, said): a device that cannot be
/// opened or lacks a capability the code declares.
fn reached(g: &BuiltStructure, lib: &Library, said: &str) -> Result<Program, Option<String>> {
    match Program::compile_with(g, lib, Options { builds: Builds::Wait, ..Options::default() }) {
        Ok(p) => Ok(p),
        Err(e) if mr_core::compile::unreachable(&e) => {
            eprintln!("SKIPPED {said}: {e:?}");
            Err(None)
        }
        Err(e) => Err(Some(mr_core::compile::said(&e))),
    }
}

// ---- Lighting, with the library: sources recorded by wrapping every API's back end.

/// `name` with lighting requested by its view as `lighting` says (`None`: as the file states).
fn spine(name: &str, lighting: Option<f64>) -> BuiltStructure {
    let mut g = mr_testing::structure(name);
    if let Some(v) = lighting {
        set_field(&mut g, "view", "lighting", Some(v));
    }
    g
}

/// An image's words, the sources built for it, its program.
type Rendered = (Vec<u32>, Vec<String>, Program);

/// `name` with lighting set (or not) run for two frames: the image's words and the sources
/// built; `None` where a device does not open here.
fn rendered(name: &str, lighting: Option<f64>) -> Option<Rendered> {
    rendered_of(&spine(name, lighting), name)
}

/// [`rendered`] of the structure `g`, called `name`.
fn rendered_of(g: &BuiltStructure, name: &str) -> Option<Rendered> {
    let seen = Arc::<Seen>::default();
    let program = match reached(g, &library(&seen), name) {
        Ok(p) => p,
        Err(None) => return None,
        Err(Some(e)) => panic!("{name}: {e}"),
    };
    let sources = seen.recorded();
    let mut fed = mr_testing::fed(program);
    mr_parts::set_size(&mut fed, SIZE).unwrap();
    let mut words = vec![];
    for _ in 0..2 {
        words = fed.frame().unwrap().remove(0).words.to_vec();
    }
    Some((words, sources, fed.program))
}

/// The features the spine supports.
const SPINES: [&str; 9] = ["bounces", "coloured_shadows", "extent", "footprint", "light_textures", "lighting", "mesh_textures", "occlusion", "transparency"];

#[test]
fn the_spine_lit_and_unlit_are_alike_on_cpu_and_gpu() {
    let (lit, lit_src, lit_p) = rendered("spine", None).unwrap();
    let (unlit, unlit_src, unlit_p) = rendered("spine", Some(0.0)).unwrap();
    assert_ne!(lit, unlit, "lit and unlit give the same image");
    assert_eq!(rendered("spine", Some(1.0)).unwrap().0, lit);
    // Unlit: nothing binds the lights, no built source holds the lit code.
    assert!(lit_p.inputs().iter().any(|(n, _)| n == "world.lighting.sky"));
    assert!(lit_p.edges().iter().any(|e| e.edge.contains(".sky")));
    assert!(unlit_p.inputs().iter().all(|(n, _)| !n.starts_with("world.lighting")), "{:?}", unlit_p.inputs());
    assert!(unlit_p.edges().iter().all(|e| !e.edge.contains(".sky")));
    let (lit_without, unlit_without) = (&lit_p.features()[0].left_out, &unlit_p.features()[0].left_out);
    assert_eq!(lit_without, &SPINES.into_iter().filter(|f| *f != "lighting").collect::<Vec<_>>());
    assert_eq!(unlit_without, &SPINES);
    // The code built names the set of features it is made with, `Has` lighting where lit.
    let named = |s: &String, how: &str| s.split(how).skip(1).any(|t| t.split(['>', ',']).next().is_some_and(|p| p.ends_with("::features::lighting")));
    assert!(lit_src.iter().any(|s| named(s, "Has<")), "the lit code built: {lit_src:?}");
    // Beside the set naming lighting not held, nothing names the lights.
    let unlit_only = |s: &String| !named(s, "Has<") && !s.split("::features::lighting").collect::<String>().contains("ights");
    assert!(!unlit_src.is_empty() && unlit_src.iter().all(unlit_only), "{unlit_src:?}");
    let Some((gpu_lit, gpu_lit_src, _)) = rendered("spine walk.place=gpu prim.place=gpu shade.place=gpu", None) else { return };
    let (gpu_unlit, gpu_unlit_src, _) = rendered("spine walk.place=gpu prim.place=gpu shade.place=gpu", Some(0.0)).unwrap();
    assert_eq!((gpu_lit, gpu_unlit), (lit, unlit), "GPU = CPU");
    assert!(gpu_lit_src.iter().any(|s| s.contains("ights")), "the lights in the lit shader");
    assert!(!gpu_unlit_src.is_empty() && gpu_unlit_src.iter().all(|s| !s.contains("ights")), "{gpu_unlit_src:?}");
}

/// What a program does: the functions it calls, those handing it an input's value among them, those
/// its last run ran, and the values it stores for a node it runs, by edge.
fn done(p: &Program) -> [Vec<String>; 3] {
    let calls = p.calls();
    let runs = |edge: &str| {
        let reader = edge.split(" -> ").nth(1).and_then(|to| to.split('.').next()).expect("an edge into a node");
        calls.iter().any(|c| c.split('.').next() == Some(reader))
    };
    let stored = p.edges().iter().filter(|e| matches!(e.how, mr_core::EdgeHow::Stored(_)) && runs(&e.edge)).map(|e| e.edge.clone());
    [calls.clone(), p.ran(), stored.collect()]
}

/// Lit by the world's lights only where the view asks for lighting: without it the spine with
/// shadow rays, bounces and occlusion gives the picture of the plain program, unlit as
/// well, to the bit, calls the same functions (none handing it the lights) and stores the same
/// values; no source built for it names a light. On the CPU and on the GPU.
#[test]
fn unlit_the_world_s_lights_leave_no_trace() {
    for places in ["", " walk.place=gpu prim.place=gpu shade.place=gpu"] {
        for asked in ["", " view.occlusion=1", " view.bounces=1 view.coloured_shadows=1 view.extent=1"] {
            let lit = format!("spine{asked}{places}");
            let Some((image, sources, p)) = rendered(&lit, Some(0.0)) else { continue };
            let (want, _, plain) = rendered(&format!("plain{places}"), Some(0.0)).expect("a device opened just now");
            assert_eq!(done(&p), done(&plain), "{lit}: functions called, run, values stored");
            assert!(image == want, "{lit}: the picture is not the plain program's");
            assert!(!sources.is_empty() && !sources.iter().any(|s| names_a_light(s)), "{lit}: {sources:?}");
        }
    }
}

/// Whether the source `s` names the lights: not by the share of light a medium's depth takes away
/// (`lights_share`), which is no light of the world's.
fn names_a_light(s: &str) -> bool {
    let s = s.replace("lights_share", "");
    s.contains("lights") || s.contains("Lights")
}

/// A medium not lit takes light away by its own extinction and scatters none in: with media asked
/// and lighting not, every technique and every reference of a medium shows the surface's colour times
/// exp(-extinction t), t the hit's, of an even medium scattering all it takes (worked by hand);
/// nothing hands it the sky's light, the lights or their shares, no share is found or stored for it, and no
/// source built names a light; the media themselves are still read. On the CPU and on the GPU.
#[test]
fn an_unlit_medium_takes_light_away_and_adds_none() {
    const EXTINCTION: [f32; 3] = [0.25, 0.09375, 0.0625];
    fn feed(path: &str) -> Option<mr_parts::NewFeed> {
        if path == "lighting.media" {
            return Some(|_| {
                let numbers = EXTINCTION.into_iter().chain([1.0; 3]).chain([0.0; 6]).chain([1.0]);
                let words: Vec<u32> = numbers.map(f32::to_bits).collect();
                Box::new(move || words.clone())
            });
        }
        let worlds = mr_parts::worlds();
        (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path)
    }
    let picture = |technique: &str, media: i32, gpu: bool| {
        let mut g = mr_testing::structure(&format!("spine-lit-medium view.lighting=0 view.media={media}"));
        mr_testing::node_mut(&mut g, "shafts").component = technique.into();
        show(&mut g, "hits", "prim.hits");
        if gpu {
            mr_testing::all_on_gpu(&mut g);
        }
        let seen = Arc::<Seen>::default();
        let p = match reached(&g, &library(&seen), technique) {
            Ok(p) => p,
            Err(None) => return None,
            Err(Some(e)) => panic!("{technique}: {e}"),
        };
        let mut all = mr_parts::worlds();
        all.retain(|w| w.0 == mr_testing::tests_world());
        all[0].1.feed = feed;
        let chosen: Vec<_> = p.inputs().iter().map(|i| (i.0.clone(), all[0].0.to_string())).collect();
        let feeder = mr_parts::Feeder::among(&all, &p.inputs(), &chosen).unwrap_or_else(|e| panic!("{e}"));
        let mut fed = mr_parts::Fed::of(p, feeder);
        let out: Vec<(String, Vec<u32>)> = mr_testing::words(mr_testing::frame_stored(&mut fed, SIZE).unwrap());
        let of = |name: &str| out.iter().find(|o| o.0 == name).expect("shown").1.clone();
        let colours: Vec<f32> = of("image").into_iter().map(f32::from_bits).collect();
        let hits = mr_testing::hits8(&of("hits"), (SIZE[0] * SIZE[1]) as usize);
        Some((colours, hits, seen.recorded(), fed.program))
    };
    let techniques = [("lit_medium", true), ("lit_medium_reference", false)];
    for (technique, gpu) in techniques.into_iter().flat_map(|(t, wgsl)| [(t, false), (t, true)].into_iter().filter(move |p| wgsl || !p.1)) {
        let (Some((clear, hits, ..)), Some((got, _, sources, p))) = (picture(technique, 0, gpu), picture(technique, 1, gpu)) else { continue };
        let at = format!("{technique}, gpu {gpu}");
        let mut dimmed = 0;
        for (i, ((c, got), h)) in clear.as_chunks::<3>().0.iter().zip(got.as_chunks::<3>().0).zip(&hits).enumerate() {
            let t = f32::from_bits(h[0]);
            // A miss is black, whatever lies before it.
            let want = [0, 1, 2].map(|k| if h[7] == 0 { 0.0 } else { c[k] * (-EXTINCTION[k] * t).exp() });
            assert!((0..3).all(|k| (got[k] - want[k]).abs() < 1.0e-5), "{at}, pixel {i} at {t}: {got:?}, not {want:?}");
            dimmed += usize::from((0..3).any(|k| c[k] - want[k] > 0.25));
        }
        assert!(dimmed > 100, "{at}: {dimmed} pixels dimmed");
        let lights = |s: &String| s.contains("lighting.sky") || s.contains("lighting.lights") || s.split([' ', '.']).any(|n| n == "share");
        for done in done(&p) {
            assert!(!done.iter().any(lights), "{at}: {done:?}");
        }
        assert!(p.inputs().iter().any(|(n, _)| n == "world.lighting.media"), "{at}: {:?}", p.inputs());
        assert!(!sources.is_empty() && !sources.iter().any(|s| names_a_light(s)), "{at}: {sources:?}");
    }
}

/// `multirenderer show` lists each output's supported and left-out features. The binary is the
/// test build's, its library holding the planted features too: each is looked for by name.
#[test]
fn show_lists_each_outputs_features() {
    let bin = mr_testing::binary().expect("the binary `multirenderer` beside the test");
    let show = |field: Option<&str>| {
        let out = Command::new(&bin).args(["show", "spine", "view.media=0"]).args(field).arg(format!("--world={}", mr_testing::tests_world())).env_remove("LD_LIBRARY_PATH").output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(), "{said}{}", String::from_utf8_lossy(&out.stderr));
        said
    };
    // The features of the line of output `image` after each heading, by name.
    let listed = |said: &str| -> Vec<(String, Vec<String>)> {
        let line = said.lines().find_map(|l| l.strip_prefix("// output node image features: ")).unwrap_or_else(|| panic!("{said}"));
        line.split("; ").map(|part| {
            let at = ["supported ", "left out ", "does not apply ", "not supported "].iter().find(|h| part.starts_with(*h)).unwrap_or_else(|| panic!("{part}"));
            let names = part[at.len()..].split(", ").filter(|n| *n != "none").map(str::to_owned).collect();
            (at.trim_end().to_owned(), names)
        }).collect()
    };
    let check = |said: &str, left_out: &[&str]| {
        let lists = listed(said);
        let of = |h: &str| lists.iter().find(|(k, _)| k == h).map(|(_, n)| n.clone()).unwrap_or_else(|| panic!("no `{h}`: {said}"));
        assert_eq!(of("supported"), SPINES, "{said}");
        assert_eq!(of("left out"), left_out, "{said}");
        assert_eq!(of("does not apply"), [""; 0], "{said}");
        let unsupported = of("not supported");
        for name in ["fractional_coordinates", "media", "media_between_surfaces", "mip_levels", "textures"] {
            assert!(unsupported.iter().any(|n| n == name), "`{name}` not among the unsupported: {said}");
        }
    };
    let without: Vec<&str> = SPINES.into_iter().filter(|f| *f != "lighting").collect();
    check(&show(None), &without);
    // The view not requesting lighting: left out.
    check(&show(Some("view.lighting=0")), &SPINES);
}

/// An output beside the picture supporting no feature the picture leaves out: support holds per
/// output. Of the library's features, each output's supported, unsupported and not applying
/// partition them, its left-out among its supported: the picture supports lighting, the
/// footprint and textures on meshes (its shader can read pictures) and leaves all three out,
/// lacking every other feature concerning what lighting concerns; the hits, a type carrying no
/// kind of information, are asked none.
#[test]
fn each_output_says_its_own_features() {
    let lib = mr_parts::library();
    let mut g = mr_testing::structure("plain");
    mr_testing::set_field(&mut g, "view", "lighting", Some(0.0));
    mr_testing::show(&mut g, "hits", "prim.hits");
    let p = compiled(&g, &lib).unwrap();
    let declared = mr_core::features::declared(&lib);
    let all: Vec<&str> = declared.keys().copied().collect();
    for f in p.features() {
        let mut each = [&f.supported, &f.unsupported, &f.does_not_apply].map(|s| s.iter().copied()).into_iter().flatten().collect::<Vec<_>>();
        each.sort_unstable();
        assert_eq!(each, all, "output `{}`: supported, unsupported and not applying partition the features", f.output);
        assert!(f.left_out.iter().all(|l| f.supported.contains(l)), "output `{}`: left out {:?}", f.output, f.left_out);
    }
    let lit = declared["lighting"].concerns;
    let alike: Vec<&str> = declared.values().filter(|f| !["lighting", "footprint", "mesh_textures"].contains(&f.name) && f.concerns.iter().any(|k| lit.contains(k))).map(|f| f.name).collect();
    let said: Vec<_> = p.features().iter().map(|f| (f.output.as_str(), f.supported.clone(), f.left_out.clone(), f.unsupported.clone())).collect();
    assert_eq!(said, [("image", vec!["footprint", "lighting", "mesh_textures"], vec!["footprint", "lighting", "mesh_textures"], alike), ("hits", vec![], vec![], vec![])]);
    assert_eq!(p.features()[0].does_not_apply, ["coloured_shadows"], "a colour is no share of a light");
    assert_eq!(p.features()[1].does_not_apply, all);
}

/// Every shipped structure supports, at each of its outputs, every feature its views
/// request (or states that the feature does not apply): support holds per output. Checked by the
/// trace alone, without a device.
#[test]
fn every_shipped_structure_supports_per_output_what_its_views_request() {
    let lib = mr_parts::library();
    // Beside the shipped programs, the components a setting chooses in them.
    let set = &[
        "spine walk=brute_walk",
        "spine view.extent=1",
        "faces raster=hardware_face_raster raster.place=gpu shade.place=gpu",
    ];
    let structures = mr_testing::shipped_and(set);
    assert!(!structures.is_empty());
    let refused: Vec<String> = structures
        .iter()
        .flat_map(|(name, g)| match mr_core::features::apply_with_origins(g, &lib) {
            Ok((_, _, _, lacking)) => lacking.iter().map(|i| format!("{name}: {i}")).collect(),
            Err(e) => e.iter().map(|i| format!("{name}: {i}")).collect::<Vec<_>>(),
        })
        .collect();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// A lit structure showing the hits of its rays as a second output beside its picture compiles:
/// support is asked by the edge, and the hits' type carries no kind of information lighting
/// concerns, so the program's reader of that output asks nothing of it.
#[test]
fn a_lit_structure_shows_hits_as_a_second_output() {
    let lib = mr_parts::library();
    let mut g = mr_testing::structure("plain");
    let hits = mr_core::structure::End { node: "prim".into(), port: "hits".into() };
    g.outputs.push(("hits".into(), hits));
    let (_, supported, _, lacking) = mr_core::features::apply_with_origins(&g, &lib).expect("applied");
    assert!(lacking.is_empty(), "{lacking:?}");
    let image = supported.iter().find(|s| s.output == "image").expect("the picture");
    assert!(image.supported.contains(&"lighting") && image.left_out == ["footprint", "mesh_textures"], "{supported:?}");
}

/// An isolated renderer (a thread) of the spine lit and of it unlit, side by side, each gives
/// what the same structure gives run here; unlit, the lights it is given are passed over.
#[test]
fn isolated_renderers_lit_and_unlit_give_what_they_give_here() {
    let structures = [spine("spine", None), spine("spine", Some(0.0))];
    let renderers: Vec<mr_core::Renderer> = structures
        .iter()
        .map(|g| {
            let g = g.clone();
            mr_core::Renderer::start("spine", move || compiled(&g, &mr_parts::library()))
        })
        .collect();
    let given = |g: &BuiltStructure| {
        let inputs: Vec<(String, String)> = mr_parts::inputs_of(g);
        let mut v = mr_parts::sized(g, SIZE).unwrap();
        v.extend(mr_testing::feeder(&inputs).values(&[]));
        v
    };
    let replies: Vec<_> = renderers.iter().zip(&structures).map(|(r, g)| mr_core::Isolated::shoot_with(r, vec![], given(g), true)).collect();
    let mut images = vec![];
    for (reply, lighting) in replies.into_iter().zip([None, Some(0.0)]) {
        let words = reply.wait().unwrap().outputs.unwrap()[0].words.to_vec();
        assert_eq!(words, rendered("spine", lighting).unwrap().0, "lighting {lighting:?}");
        images.push(words);
    }
    assert_ne!(images[0], images[1]);
}

// ---- Planted parts and the planted features `shine` and `gleam`, requested by a view
// (`input v : Vec<Sight<0>> shine=1`, `mr_parts::planted::sight`) each featured part reads.

/// The planted kind of information the planted features concern, carried by [`Words`].
const LOOK: Kind = Kind { name: "look", doc: "planted" };
const SHINE: Feature = Feature { name: "shine", doc: "planted", concerns: &[LOOK] };
const GLEAM: Feature = Feature { name: "gleam", doc: "planted", concerns: &[LOOK] };

/// A planted value: a list of words.
struct Words(Vec<u32>);

fn upload(v: &Value) -> Vec<u32> {
    v.downcast_ref::<Words>().expect("words").0.clone()
}

fn download(w: &[u32], _: Option<Value>, _: mr_core::PartBits) -> Value {
    Box::new(Words(w.to_vec()))
}

fn words(name: &'static str) -> Port {
    let category = Category::new("Words", "A planted list of words.").carrying(&[LOOK]);
    Port::of::<Words>(name).stored(Stored { ..Stored::new(1, upload, download) }).category(category)
}

/// A planted value carrying no kind of information: a list of words no feature concerns.
struct Marks(Vec<u32>);

fn marks(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Marks>().expect("marks").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Marks(w.to_vec())) };
    Port::of::<Marks>(name).stored(Stored { ..Stored::new(1, upload, download) })
}

fn native(lib: &Library) -> &'static str {
    planted::apis(lib).0
}

/// An API holding words (no native one).
fn holding(lib: &Library) -> &'static str {
    planted::apis(lib).1
}

/// The input `view` of a featured part, reading the features `features`.
fn view(features: &[Feature]) -> Port {
    let lib = mr_parts::library();
    let port = planted::sight::sight("view", native(&lib), holding(&lib));
    features.iter().fold(port, |p, f| p.reads(f.name))
}

/// The first word of input `i`, 0 when none.
fn first(io: &Io, input: In) -> u32 {
    io.read::<Words>(input).0.first().copied().unwrap_or(0)
}

fn once(name: &'static str, reads: &[usize], writes: &[usize]) -> FnDecl {
    FnDecl {
        reads: reads.iter().map(|&input| Read::Input { input, how: Access::AtAny }).collect(),
        writes: writes.iter().map(|&port| Write::Output { port, how: mr_core::Out::One }).collect(),
        apis: vec![native(&mr_parts::library())],
        ..FnDecl::new(name, Domain::Once)
    }
}

fn planted(inputs: Vec<Port>, outputs: Vec<Port>, functions: Vec<FnDecl>, new: impl Fn(&mr_core::Knobs) -> Box<dyn DynNode> + Send + Sync + 'static) -> Component {
    Component { inputs, outputs, functions, ..Component::new("A planted part.", mr_core::node_maker(new)) }
}

/// Gives `[1]`.
struct Base;
impl DynNode for Base {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![1]));
    }
}

/// Its input `x`, plus its input `glow` when made with `shine`.
struct Shiny(bool);
impl DynNode for Shiny {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = if self.0 { first(io, In::glow) } else { 0 };
        io.write(Out::out, Words(vec![first(io, In::x) + glow]));
    }
}

/// Its input as it is, as marks.
struct Marked;
impl DynNode for Marked {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Marks(vec![first(io, In::x)]));
    }
}

/// Its input as it is.
struct Same;
impl DynNode for Same {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![first(io, In::x)]));
    }
}

/// `main`: its input; `spark` (only with `shine`): 100 times it, counted.
struct Extra(Arc<Seen>);
impl DynNode for Extra {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            io.write(Out::out, Marks(vec![first(io, In::x)]));
        } else {
            self.0.sparks.fetch_add(1, Ordering::Relaxed);
            io.write(Out::sparkle, Words(vec![100 * first(io, In::x)]));
        }
    }
}

fn base() -> Component {
    planted(vec![], vec![words("out")], vec![once("make", &[], &[0])], |_| Box::new(Base))
}
fn shiny() -> Component {
    let inputs = vec![words("x"), words("glow").only_with(SHINE), view(&[SHINE])];
    planted(inputs, vec![words("out")], vec![once("paint", &[0, 1], &[0])], |k| Box::new(Shiny(k.with(SHINE.name))))
}
fn pass() -> Component {
    planted(vec![words("x").starts_as(In::first), words("first").optional()], vec![words("out").carries(In::x)], vec![once("pass", &[0], &[0])], |_| Box::new(Same))
}
fn block() -> Component {
    planted(vec![words("x")], vec![words("out")], vec![once("block", &[0], &[0])], |_| Box::new(Same))
}
/// `block` whose output's type carries no kind of information `shine` concerns: asked nothing.
fn blind() -> Component {
    planted(vec![words("x")], vec![marks("out")], vec![once("block", &[0], &[0])], |_| Box::new(Marked))
}
fn extra(seen: Arc<Seen>) -> Component {
    planted(
        vec![words("x"), view(&[SHINE])],
        vec![marks("out"), words("sparkle").only_with(SHINE)],
        vec![once("main", &[0], &[0]), once("spark", &[0], &[1])],
        move |_| Box::new(Extra(seen.clone())),
    )
}

/// The library with the planted parts, recording into `seen`.
fn planted_library(seen: &Arc<Seen>) -> Library {
    let mut lib = library(seen);
    let sparks = seen.clone();
    lib.components_mut().extend([
        (Planted::Base.name(), mr_core::component_maker(base)),
        (Planted::Shiny.name(), mr_core::component_maker(shiny)),
        (Planted::Pass.name(), mr_core::component_maker(pass)),
        // Its input of a type synchronous only.
        ("pass_in_run", mr_core::component_maker(|| {
            let mut c = pass();
            c.inputs[0] = c.inputs[0].clone().modes(mr_core::asking::Modes::SYNCHRONOUS);
            c
        })),
        (Planted::Block.name(), mr_core::component_maker(block)),
        ("blind", mr_core::component_maker(blind)),
        (Planted::Extra.name(), mr_core::component_maker(move || extra(sparks.clone()))),
    ]);
    lib
}

/// `v` requesting `shine`, and `e`, the node of `extra`, over the node `base`: `e`.
fn extra_of(s: &Structure, shine: i32) -> Node<'_> {
    let v = requesting(s, &[("shine", shine)]);
    let base = s.add(Planted::Base).named("base");
    let e = s.add(Planted::Extra).named("e");
    e.read(In::x, base.out(Out::out));
    e.read(In::view, v);
    e
}

/// `v` requesting `shine` and `gleam`, and `e`, the node of `glimmers` (on the GPU, in unit
/// `words`, where `gpu`), its inputs from `base` and the inputs `g`, `h` and `k`: `e`.
fn glimmering(s: &Structure, shine: i32, gleam: i32, gpu: bool) -> Node<'_> {
    let unit = gpu.then(|| s.unit(&["gpu"]).named("words"));
    let v = requesting(s, &[("shine", shine), ("gleam", gleam)]);
    let [g, h, k] = ["g", "h", "k"].map(|name| s.input("Words").named(name));
    let base = s.add(Planted::Base).named("base");
    let e = placed(s.add(Planted::Glimmers).named("e"), unit);
    e.read(In::view, v);
    e.read(In::x, base.out(Out::out));
    e.read(In::glow, g);
    e.read(In::gleam, h);
    e.read(In::glimmer, k);
    e
}

fn refused(g: &BuiltStructure, lib: &Library) -> Vec<Invalid> {
    Program::compile_with(g, lib, Options { builds: Builds::Wait, ..Options::default() }).err().expect("refused")
}

/// Whether `e` holds a refusal of kind `why` at `at`, naming each of `named`.
fn holds(e: &[Invalid], why: Why, at: &str, named: &[&str]) -> bool {
    e.iter().any(|e| *e == (why, at) && named.iter().all(|n| e.reason.contains(n)))
}

/// Each output's first word, by name.
fn first_words(p: &mut Program) -> Vec<(String, u32)> {
    p.next_values().unwrap().into_iter().map(|o| (o.name, o.words.first().copied().unwrap_or(0))).collect()
}

/// The input `v` of views, `knobs` set on it.
fn requesting<'s>(s: &'s Structure, knobs: &[(&str, i32)]) -> Input<'s> {
    let v = s.input("Vec<Sight<0>>").named("v");
    knobs.iter().fold(v, |v, &(knob, value)| v.field(knob, value))
}

/// The view `v` requesting `shine` as `shine` says; shiny glows from the input `g`; `a` shows it
/// through a carrying node, `b` through a node of component `blocking`. Returns `v` and the
/// carrying node before `a`.
fn two_in<'s>(s: &'s Structure, shine: i32, blocking: Planted) -> (Input<'s>, Node<'s>) {
    let v = requesting(s, &[("shine", shine)]);
    let glow = s.input("Words").named("g");
    let base = s.add(Planted::Base).named("base");
    let shiny = s.add(Planted::Shiny).named("s");
    let p = s.add(Planted::Pass).named("p");
    let q = s.add(Planted::Pass).named("q");
    let b = s.add(blocking).named("b");
    shiny.read(In::view, v);
    shiny.read(In::x, base.out(Out::out));
    shiny.read(In::glow, glow);
    p.read(In::x, shiny.out(Out::out));
    q.read(In::x, p.out(Out::out));
    b.read(In::x, shiny.out(Out::out));
    s.output(q.out(Out::out)).named("a");
    s.output(b.out(Out::out)).named("b");
    (v, q)
}

/// [`two_in`], `b` shown through one that carries nothing.
fn two(shine: i32) -> BuiltStructure {
    two_by(shine, Planted::Block)
}

/// [`two_in`] alone.
fn two_by(shine: i32, blocking: Planted) -> BuiltStructure {
    built(|s| {
        two_in(s, shine, blocking);
    })
}

/// Two outputs of one structure support different sets, traced through the carrying node; one node
/// is made, with the feature its view requests, and both read it. Support is asked by the edge:
/// `b`, of a type carrying the kind of information the feature concerns, not supporting it is
/// refused, naming the edge where support is lost; of a type carrying no such kind it is asked
/// nothing (and supports none).
#[test]
fn two_outputs_of_one_structure_support_different_sets() {
    let lib = planted_library(&Arc::default());
    let e = refused(&two(1), &lib);
    assert!(holds(&e, Why::Unsupported, "b, v", &["`shine`", "`s.out -> b.x`"]), "{e:?}");
    let mut p = compiled(&two_by(1, Planted::Blind), &lib).unwrap();
    let f = p.features().to_vec();
    assert_eq!((f[0].output.as_str(), f[0].supported.clone(), f[0].left_out.clone()), ("a", vec!["shine"], vec![]));
    assert_eq!((f[1].output.as_str(), f[1].supported.clone()), ("b", vec![]));
    assert!(f[1].does_not_apply.contains(&"shine") && !f[1].unsupported.contains(&"shine"), "{f:?}");
    assert!(!f[0].unsupported.contains(&"shine") && !f[0].does_not_apply.contains(&"shine"), "{f:?}");
    p.set_input("g", &InputElement::of("Words", &[]), vec![10]).unwrap();
    assert_eq!(first_words(&mut p), [("a".to_string(), 11), ("b".to_string(), 11)]);
}

/// Conversions a program defines, each taking values of a type features concern.
mod own {
    use mr_core::structure::Conversion;

    use super::Words;

    /// Gives another thing than the words it takes.
    pub mod counted {
        use super::*;

        mr_core::conversion! {
            Counted: "Counts words.";
            takes { x: Words }
            gives { out: Words }
        }

        #[derive(Clone)]
        pub struct Count;

        impl Conversion for Count {
            const NAME: &'static str = "count";
            const DOC: &'static str = "How many words it takes.";
            type Is<'s> = Counted<'s>;
            fn run(&mut self, takes: Takes) -> Gives {
                Gives { out: Words(vec![takes.x.0.len() as u32]) }
            }
        }
    }

    /// Gives the words it takes, changed.
    pub mod doubled {
        use super::*;

        mr_core::conversion! {
            Doubled: "Doubles words.";
            takes { x: Words }
            gives { out: Words }
            carries { out: [x] }
        }

        #[derive(Clone)]
        pub struct Double;

        impl Conversion for Double {
            const NAME: &'static str = "double";
            const DOC: &'static str = "Each word twice as large.";
            type Is<'s> = Doubled<'s>;
            fn run(&mut self, takes: Takes) -> Gives {
                Gives { out: Words(takes.x.0.iter().map(|w| 2 * w).collect()) }
            }
        }
    }
}

/// An output of a program's own conversion supports no feature by silence, though it is of the
/// type of an input: asked one, it is refused, naming the edge where support is lost. One stating
/// that it carries the input supports what that does.
#[test]
fn a_conversion_supports_no_feature_by_silence() {
    let shown = |place: &dyn for<'s> Fn(&'s Structure, Node<'s>)| {
        let s = Structure::default();
        let (v, glow, base, shiny) = (requesting(&s, &[("shine", 1)]), s.input("Words").named("g"), s.add(Planted::Base).named("base"), s.add(Planted::Shiny).named("s"));
        shiny.read(In::view, v);
        shiny.read(In::x, base.out(Out::out));
        shiny.read(In::glow, glow);
        place(&s, shiny);
        s.assembled(planted_library(&Arc::default())).unwrap()
    };
    let silent = shown(&|s, shiny| {
        s.output(s.add(own::counted::Count).x(shiny.out(Out::out)).out).named("a");
    });
    let e = refused(&silent.structure, &silent.library);
    assert!(holds(&e, Why::Unsupported, "a, v", &["`shine`", "`s.out -> count.x`"]), "{e:?}");
    let stated = shown(&|s, shiny| {
        s.output(s.add(own::doubled::Double).x(shiny.out(Out::out)).out).named("a");
    });
    let mut p = compiled(&stated.structure, &stated.library).unwrap();
    assert_eq!(p.features()[0].supported, ["shine"]);
    p.set_input("g", &InputElement::of("Words", &[]), vec![10]).unwrap();
    assert_eq!(first_words(&mut p), [("a".to_string(), 22)]);
}

/// A planted kind of information apart from [`LOOK`], carried by [`Share`], and a planted feature
/// concerning both.
const PASSING: Kind = Kind { name: "passing", doc: "planted" };
const GLINT: Feature = Feature { name: "glint", doc: "planted", concerns: &[LOOK, PASSING] };

/// A planted value of another kind than [`Words`]: a word.
struct Share(u32);

fn share(name: &'static str) -> Port {
    let upload = |v: &Value| vec![v.downcast_ref::<Share>().expect("a share").0];
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Share(w[0])) };
    let category = Category::new("Share", "A planted share.").carrying(&[PASSING]);
    Port::of::<Share>(name).stored(Stored { ..Stored::new(1, upload, download) }).category(category)
}

/// Gives the share 2.
struct Shares;
impl DynNode for Shares {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Share(2));
    }
}

/// The first of its shares.
struct First;
impl DynNode for First {
    fn call(&mut self, _: usize, io: &mut Io) {
        let s = io.read::<Share>(In::first).0;
        io.write(Out::out, Share(s));
    }
}

/// Its share as words.
struct Shaded;
impl DynNode for Shaded {
    fn call(&mut self, _: usize, io: &mut Io) {
        let s = io.read::<Share>(In::share).0;
        io.write(Out::out, Words(vec![s]));
    }
}

/// A node supporting a feature in what it gives asks it of what it reads of another kind too: the
/// shading `s` brings `glint` to its words, and reads a share from `o`, which has none of it, from
/// `c`, which has, or from both joined. Requested, a share without it is refused, once, naming the
/// edge, also where the other one joined has it; not requested, the structure compiles and says it
/// does not support it. The words `s` reads (`k`'s, fed by the view) it does not ask it of, as
/// it brings it to them itself.
#[test]
fn an_input_asks_its_writer_for_a_feature_its_node_supports_in_another_kind() {
    let mut lib = planted_library(&Arc::default());
    let gives = |clear: bool| move || {
        let out = share("out");
        let (inputs, reads): (Vec<Port>, &[usize]) = match clear {
            true => (vec![view(&[GLINT]), words("glow").only_with(GLINT)], &[1]),
            false => (vec![view(&[GLINT])], &[]),
        };
        planted(inputs, vec![out], vec![once("give", reads, &[0])], |_| Box::new(Shares))
    };
    let joined = || {
        let out = share("out").carries(In::first).carries(In::second);
        planted(vec![share("first"), share("second")], vec![out], vec![once("join", &[0, 1], &[0])], |_| Box::new(First))
    };
    let shades = || {
        let inputs = vec![share("share"), words("glow").only_with(GLINT), words("x"), view(&[GLINT])];
        planted(inputs, vec![words("out")], vec![once("shade", &[0, 1, 2], &[0])], |_| Box::new(Shaded))
    };
    let dull = || planted(vec![view(&[GLINT])], vec![words("out")], vec![once("make", &[], &[0])], |_| Box::new(Base));
    lib.components_mut().extend([
        (Planted::Opaque.name(), mr_core::component_maker(gives(false))),
        (Planted::Clear.name(), mr_core::component_maker(gives(true))),
        (Planted::Joined.name(), mr_core::component_maker(joined)),
        (Planted::Shades.name(), mr_core::component_maker(shades)),
        (Planted::Dull.name(), mr_core::component_maker(dull)),
    ]);
    let structure = |from: &str, glint: i32| {
        built(|s| {
            let v = requesting(s, &[("glint", glint)]);
            let glow = s.input("Words").named("g");
            let shade = s.add(Planted::Shades).named("s");
            let k = s.add(Planted::Dull).named("k");
            k.read(In::view, v);
            let opaque = || {
                let o = s.add(Planted::Opaque).named("o");
                o.read(In::view, v);
                o.out(Out::out)
            };
            let clear = || {
                let c = s.add(Planted::Clear).named("c");
                c.read(In::view, v);
                c.read(In::glow, glow);
                c.out(Out::out)
            };
            let share = match from {
                "o" => opaque(),
                "c" => clear(),
                _ => {
                    let m = s.add(Planted::Joined).named("m");
                    m.read(In::first, clear());
                    m.read(In::second, opaque());
                    m.out(Out::out)
                }
            };
            shade.read(In::share, share);
            shade.read(In::glow, glow);
            shade.read(In::x, k.out(Out::out));
            shade.read(In::view, v);
            s.output(shade.out(Out::out)).named("a");
        })
    };
    let options = Options { builds: Builds::Wait, ..Options::default() };
    for (from, at) in [("o", "s.share"), ("m", "m.second")] {
        let said = Program::refused(&structure(from, 1), &lib, options);
        assert_eq!(said, [(Why::Unsupported, at)], "{from}");
        assert!(holds(&said, Why::Unsupported, at, &["`o.out`", "`glint`", "`v.value -> o.view`"]), "{said:?}");
    }
    for (from, glint, supported) in [("c", 1, true), ("c", 0, true), ("o", 0, false), ("m", 0, false)] {
        let mut p = compiled(&structure(from, glint), &lib).unwrap();
        let f = &p.features()[0];
        assert_eq!((f.supported.contains(&"glint"), f.unsupported.contains(&"glint")), (supported, !supported), "{from}: {f:?}");
        if glint == 1 {
            p.set_input("g", &InputElement::of("Words", &[]), vec![10]).unwrap();
        }
        assert_eq!(first_words(&mut p), [("a".to_string(), 2)], "{from}");
    }
}

/// A node carrying the features of an input supports none it does only in part: `h` brings `glint`
/// by its optional input `glow` and carries what its share supports. With `glow` bound both do it;
/// left unbound, the share alone would: not supported, and refused where requested.
#[test]
fn a_carried_feature_an_unbound_input_exists_only_with_is_not_supported() {
    let mut lib = planted_library(&Arc::default());
    let clear = || planted(vec![view(&[GLINT]), words("glow").only_with(GLINT)], vec![share("out")], vec![once("give", &[1], &[0])], |_| Box::new(Shares));
    let halves = || {
        let inputs = vec![share("share"), words("glow").only_with(GLINT).optional(), view(&[GLINT])];
        planted(inputs, vec![words("out").carries(In::share)], vec![once("shade", &[0, 1], &[0])], |_| Box::new(Shaded))
    };
    lib.components_mut().extend([(Planted::Clear.name(), mr_core::component_maker(clear)), (Planted::Halves.name(), mr_core::component_maker(halves))]);
    let structure = |bound: bool, glint: i32| {
        built(|s| {
            let v = requesting(s, &[("glint", glint)]);
            let glow = s.input("Words").named("g");
            let c = s.add(Planted::Clear).named("c");
            c.read(In::view, v);
            c.read(In::glow, glow);
            let h = s.add(Planted::Halves).named("h");
            h.read(In::share, c.out(Out::out));
            h.read(In::view, v);
            if bound {
                h.read(In::glow, glow);
            }
            s.output(h.out(Out::out)).named("a");
        })
    };
    for bound in [true, false] {
        let p = compiled(&structure(bound, 0), &lib).unwrap();
        assert_eq!(p.features()[0].supported.contains(&"glint"), bound, "{:?}", p.features()[0]);
        let options = Options { builds: Builds::Wait, ..Options::default() };
        let said = Program::refused(&structure(bound, 1), &lib, options);
        let refused = holds(&said, Why::Unsupported, "a, v", &["`glint`"]);
        assert_eq!(refused, !bound, "{said:?}");
        assert_eq!(said.is_empty(), bound, "{said:?}");
    }
}

/// A planted list of words whose type states two parts: `grain`, given by a node alone, and
/// `finish`, which the type gives by itself where no node does.
struct Layers(Vec<u32>);

fn layers(name: &'static str) -> Port {
    const PARTS: &[mr_core::TypePart] =
        &[mr_core::TypePart { name: "grain", doc: "planted", needs: &[] }, mr_core::TypePart { name: "finish", doc: "planted", needs: &[] }];
    fn holding(held: mr_core::PartBits) -> Port {
        let upload = |v: &Value| v.downcast_ref::<Layers>().expect("layers").0.clone();
        let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Layers(w.to_vec())) };
        let native = |v: &Value, _: mr_core::PartBits| -> Value { Box::new(Layers(v.downcast_ref::<Layers>().expect("layers").0.clone())) };
        let parts = mr_core::Parts { parts: PARTS, variant: mr_core::variant(holding), stated: &[], members: false, input_knobs: &[] };
        Port::of::<Layers>("")
            .stored(Stored { held, ..Stored::new(1, upload, download) })
            .category(Category::new("Layers", "A planted list of words in layers."))
            .parts(parts)
            .follows(mr_core::Follows { parts: &["finish"], native, code: &[] })
    }
    Port { name, ..holding(0) }
}

/// Gives the layers `[1]`.
struct Layered;
impl DynNode for Layered {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Layers(vec![1]));
    }
}

/// The first word of its layers, as words.
struct Seeing;
impl DynNode for Seeing {
    fn call(&mut self, _: usize, io: &mut Io) {
        let word = io.read::<Layers>(In::x).0[0];
        io.write(Out::out, Words(vec![word]));
    }
}

/// A feature read through a part its type gives by itself is supported only where something on the
/// path gives the part, wherever something could. `see` reads `finish` with `shine`; `finisher`
/// gives it, reading `grain` for it. After `grained`, which gives `grain`, the finisher is asked for:
/// left out, `shine` is not supported and refused where requested, naming the feature, the reader and
/// the node giving none, through a node handing the layers on too. After `plain`, which gives no
/// `grain`, nobody could give `finish`: supported without.
#[test]
fn a_feature_read_through_a_part_nothing_on_the_path_gives_is_not_supported() {
    let mut lib = planted_library(&Arc::default());
    let make = |out: Port| planted(vec![], vec![out], vec![once("make", &[], &[0])], |_| Box::new(Layered));
    let grained = move || make(layers("out").gives("grain"));
    let plain = move || make(layers("out"));
    let hand = || planted(vec![layers("x")], vec![layers("out").carries(In::x)], vec![once("hand", &[0], &[0])], |_| Box::new(Layered));
    let finisher = || {
        let inputs = vec![layers("x").reads_with("grain", SHINE), view(&[SHINE])];
        planted(inputs, vec![layers("out").carries(In::x).gives("finish")], vec![once("finish", &[0], &[0])], |_| Box::new(Layered))
    };
    let see = || planted(vec![layers("x").reads_with("finish", SHINE), view(&[SHINE])], vec![words("out")], vec![once("see", &[0], &[0])], |_| Box::new(Seeing));
    lib.components_mut().extend([
        (Planted::Grained.name(), mr_core::component_maker(grained)),
        (Planted::Plain.name(), mr_core::component_maker(plain)),
        (Planted::Hand.name(), mr_core::component_maker(hand)),
        (Planted::Finisher.name(), mr_core::component_maker(finisher)),
        (Planted::See.name(), mr_core::component_maker(see)),
    ]);
    // What writes the layers, and whether the finisher follows.
    let structure = |from: Planted, finished: bool, shine: i32| {
        built(|s| {
            let v = requesting(s, &[("shine", shine)]);
            let from = s.add(from).named("from");
            let hand = s.add(Planted::Hand).named("hand");
            hand.read(In::x, from.out(Out::out));
            let mut last = hand;
            if finished {
                last = s.add(Planted::Finisher).named("f");
                last.read(In::x, hand.out(Out::out));
                last.read(In::view, v);
            }
            let see = s.add(Planted::See).named("see");
            see.read(In::x, last.out(Out::out));
            see.read(In::view, v);
            s.output(see.out(Out::out)).named("a");
        })
    };
    let bare = "support is lost at `from.out -> hand.x`, where `see` does it by the part `finish` of its input `x`: \
                `from` gives none, though it gives `grain`, of which `finisher` placed after it gives it";
    for (from, finished, lost) in [(Planted::Grained, false, Some(bare)), (Planted::Grained, true, None), (Planted::Plain, false, None)] {
        let p = compiled(&structure(from, finished, 0), &lib).unwrap_or_else(|e| panic!("{from:?}, finished {finished}: {e}"));
        assert_eq!(p.features()[0].supported.contains(&"shine"), lost.is_none(), "{from:?}, finished {finished}: {:?}", p.features()[0]);
        let options = Options { builds: Builds::Wait, ..Options::default() };
        let said = Program::refused(&structure(from, finished, 1), &lib, options);
        assert_eq!(said.len(), usize::from(lost.is_some()), "{from:?}, finished {finished}: {said:?}");
        if let Some(lost) = lost {
            assert!(holds(&said, Why::Unsupported, "a, v", &["`shine`", lost]), "{said:?}");
        }
    }
}

/// The shipped programs of a mesh, alone and beside voxels, do textures on meshes; with the node
/// giving the mesh's hits their place in the texture map left out they do not, and are refused
/// where the view requests it, naming the feature and the mesh's query, compiled where it does not.
#[test]
fn a_mesh_without_its_place_in_the_texture_map_is_refused_textures_on_meshes() {
    let lib = mr_parts::library();
    for name in ["mesh", "spine-mesh"] {
        let shipped = |asked: f64| {
            let mut g = mr_testing::structure(name);
            set_field(&mut g, "view", "mesh_textures", Some(asked));
            g
        };
        let bare = |asked: f64| {
            let mut g = shipped(asked);
            g.nodes.retain(|n| n.id != "mapped");
            let query = g.edges.iter().find(|e| e.to.to_string() == "mapped.inner").expect("the mesh's query").from.clone();
            g.edges.retain(|e| e.to.node != "mapped");
            g.edges.iter_mut().filter(|e| e.from.node == "mapped").for_each(|e| e.from = query.clone());
            g
        };
        compiled(&shipped(1.0), &lib).unwrap_or_else(|e| panic!("{name}: {e}"));
        let e = refused(&bare(1.0), &lib);
        let named = ["`mesh_textures`", "`tris.query -> ", "`shade` does it by the part `mapped` of its input `hits`: `tris` gives none"];
        assert!(e.iter().any(|e| e.why == Why::Unsupported && named.iter().all(|n| e.reason.contains(n))), "{name}: {e:?}");
        let p = compiled(&bare(0.0), &lib).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(p.features()[0].unsupported.contains(&"mesh_textures"), "{name}: {:?}", p.features()[0]);
    }
}

/// `g` with the edges into `input` left out, one at least.
fn unwired(mut g: BuiltStructure, input: &str) -> BuiltStructure {
    let before = g.edges.len();
    g.edges.retain(|e| e.to.to_string() != input);
    assert!(g.edges.len() < before, "no edge into {input}");
    g
}

/// The node giving a mesh's hits their place in the texture map does so by the mesh's triangles: fed
/// none it stands there giving nothing, and textures on meshes are refused as with the node
/// left out, naming the input; where the view does not request them it compiles. The placements of
/// copies are a spare input: a mesh standing once has none and is textured.
#[test]
fn a_mesh_s_place_in_the_texture_map_is_refused_without_the_triangles() {
    let lib = mr_parts::library();
    for name in ["mesh", "spine-mesh"] {
        let asking = |asked: f64| {
            let mut g = mr_testing::structure(name);
            set_field(&mut g, "view", "mesh_textures", Some(asked));
            g
        };
        assert!(asking(1.0).edges.iter().all(|e| e.to.to_string() != "mapped.instances"), "{name} places no copies");
        compiled(&asking(1.0), &lib).unwrap_or_else(|e| panic!("{name}: {e}"));
        let e = refused(&unwired(asking(1.0), "mapped.triangles"), &lib);
        let named = ["`mesh_textures`", "`mapped.query -> ", "`mapped` gives it only by its input `triangles`, which nothing feeds"];
        assert!(e.iter().any(|e| e.why == Why::Unsupported && named.iter().all(|n| e.reason.contains(n))), "{name}: {e:?}");
        let p = compiled(&unwired(asking(0.0), "mapped.triangles"), &lib).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(p.features()[0].unsupported.contains(&"mesh_textures"), "{name}: {:?}", p.features()[0]);
    }
}

/// What the media take the textures for is what refines the light let through: fed none, they see a
/// picture right wherever the view asks for media and not for transparency and textures too, or for
/// media between surfaces, which the shading then sees itself. All three asked, it is refused, naming the
/// input; and any one of them that would complete the three is said not to be supported.
#[test]
fn the_media_need_the_textures_only_where_these_refine_what_they_see_through() {
    let lib = mr_parts::library();
    let asking = |of: [bool; 4]| {
        let mut g = mr_testing::structure("spine-lit-medium");
        let more = [
            ("walk.query", "shade.query"), ("world", "shade.transmission"), ("world", "shade.pictures"), ("shafts.stretch", "shade.stretch"),
            ("world", "share.transmission"), ("world", "share.pictures"),
        ];
        g.edges.extend(more.map(|(from, to)| mr_testing::link(from, to)));
        for (f, on) in ["media", "transparency", "textures", "media_between_surfaces"].into_iter().zip(of) {
            set_field(&mut g, "view", f, Some(f64::from(u8::from(on))));
        }
        g
    };
    for of in (0..16).map(|k| [0, 1, 2, 3].map(|b| k >> b & 1 != 0)) {
        let [media, transparency, textures, between] = of;
        if between && !(media && transparency) {
            continue; // Asked of nothing alone.
        }
        compiled(&asking(of), &lib).unwrap_or_else(|e| panic!("{of:?}, fed: {e}"));
        let bare = unwired(asking(of), "seen.pictures");
        if of == [true, true, true, false] {
            let e = refused(&bare, &lib);
            let named = ["requests `textures`", "support is lost at `seen.pictures`", "which `seen` needs where `media`, `transparency` and `textures` are requested together"];
            assert!(holds(&e, Why::Unsupported, "image, view", &named), "{e:?}");
            continue;
        }
        let p = compiled(&bare, &lib).unwrap_or_else(|e| panic!("{of:?}: {e}"));
        let lacks = |f| p.features()[0].unsupported.contains(&f);
        let one = |f, others: [bool; 2]| assert_eq!(lacks(f), !between && others == [true; 2], "{f} of {of:?}");
        one("media", [transparency, textures]);
        one("transparency", [media, textures]);
        one("textures", [media, transparency]);
    }
}

/// How open the sky is and the light arriving from other surfaces are found by rays going on
/// through what lets light through, so with transparency requested each is refused where its node
/// is not fed what the world's materials let through, naming the node; where the shading does not
/// ask for either, or no transparency is requested, the same structure compiles.
#[test]
fn openness_and_arriving_light_without_what_lets_light_through_are_refused_transparency() {
    let lib = mr_parts::library();
    for (feature, node) in [("occlusion", "openness"), ("bounces", "arriving")] {
        let asking = |own: f64, through: f64| {
            let mut g = mr_testing::structure("spine");
            for f in ["occlusion", "bounces"] {
                set_field(&mut g, "view", f, Some(if f == feature { own } else { 0.0 }));
            }
            set_field(&mut g, "view", "transparency", Some(through));
            g
        };
        let without = |own, through| unwired(asking(own, through), &format!("{node}.transmission"));
        compiled(&asking(1.0, 1.0), &lib).unwrap_or_else(|e| panic!("{node}: {e}"));
        let e = refused(&without(1.0, 1.0), &lib);
        assert!(holds(&e, Why::Unsupported, &format!("shade.{node}"), &[&format!("`{node}.{node}`"), "`transparency`"]), "{node}: {e:?}");
        for (own, through) in [(0.0, 1.0), (1.0, 0.0)] {
            compiled(&without(own, through), &lib).unwrap_or_else(|e| panic!("{node}: {e}"));
        }
    }
}

/// A chain of two nodes each adding a feature of its own to one kind of information, both
/// requested, is valid in both orders: neither asks the one before it for what it brings itself,
/// so nobody asks that one for it. Before one supporting neither, on the way to the output, both are
/// lost, each said once.
#[test]
fn a_chain_of_nodes_each_bringing_its_own_feature_is_valid_in_any_order() {
    let mut lib = planted_library(&Arc::default());
    let adding = |f: Feature| move || {
        let inputs = vec![words("x"), words("glow").only_with(f), view(&[f])];
        planted(inputs, vec![words("out").carries(In::x)], vec![once("paint", &[0, 1], &[0])], move |k| Box::new(Shiny(k.with(f.name))))
    };
    lib.components_mut().extend([
        (Planted::Shines.name(), mr_core::component_maker(adding(SHINE))),
        (Planted::Gleams.name(), mr_core::component_maker(adding(GLEAM))),
    ]);
    let chain = |order: [Planted; 2], last: Planted| {
        built(|s| {
            let v = requesting(s, &[("shine", 1), ("gleam", 1)]);
            let glow = s.add(Planted::Base).named("glow");
            let mut x = s.add(Planted::Base).named("base").out(Out::out);
            for component in order {
                let n = s.add(component).named(component.name());
                n.read(In::x, x);
                n.read(In::glow, glow.out(Out::out));
                n.read(In::view, v);
                x = n.out(Out::out);
            }
            let end = s.add(last).named("end");
            end.read(In::x, x);
            s.output(end.out(Out::out)).named("a");
        })
    };
    let options = Options { builds: Builds::Wait, ..Options::default() };
    for order in [[Planted::Shines, Planted::Gleams], [Planted::Gleams, Planted::Shines]] {
        let mut p = compiled(&chain(order, Planted::Pass), &lib).unwrap_or_else(|e| panic!("{order:?}: {e}"));
        assert_eq!(p.features()[0].supported, ["gleam", "shine"], "{order:?}");
        assert_eq!(first_words(&mut p), [("a".to_string(), 3)], "{order:?}");
        let said = Program::refused(&chain(order, Planted::Block), &lib, options);
        assert_eq!(said, [(Why::Unsupported, "a, v"); 2], "{order:?}");
    }
}

/// Every refusal of a structure is gathered before any code of it is made, none hiding another: an
/// output lacking support beside a knob its node does not have, both named, by the gathering
/// alone (which makes no code) as by compiling.
#[test]
fn two_unrelated_faults_are_refused_together() {
    let lib = planted_library(&Arc::default());
    let g = built(|s| {
        two_in(s, 1, Planted::Block).1.knob("zz", 1);
    });
    let options = Options { builds: Builds::Wait, ..Options::default() };
    let gathered = Program::refused(&g, &lib, options);
    assert!(holds(&gathered, Why::Unsupported, "b, v", &["`s.out -> b.x`"]), "{gathered:?}");
    assert!(gathered.iter().any(|e| e.why == Why::Unknown && e.reason.contains("`zz`")), "{gathered:?}");
    assert_eq!(gathered.len(), 2, "{gathered:?}");
    assert_eq!(refused(&g, &lib), gathered);
    assert!(Program::refused(&two_by(1, Planted::Blind), &lib, options).is_empty());
}

/// The nodes a fault is planted among: the producer `o`, its view `v` and the edge binding it.
#[derive(Clone, Copy)]
struct Faulty<'s> {
    s: &'s Structure,
    v: Input<'s>,
    o: Node<'s>,
    bound: Edge<'s>,
}

/// Puts a fault into a producer's part.
type Plant = for<'s> fn(Faulty<'s>);

/// A node `id` of `component` in the producer, reading `o.f`.
fn reading<'s>(f: Faulty<'s>, id: &str, component: Planted) -> Node<'s> {
    let u = f.s.add(component).named(id);
    u.read(In::f, f.o.out(Out::f));
    u
}

/// [`reading`] as `u`, its `x` from the node `ub` of `base`: both.
fn based<'s>(f: Faulty<'s>, component: Planted) -> (Node<'s>, Node<'s>) {
    let u = reading(f, "u", component);
    let ub = f.s.add(Planted::Base).named("ub");
    u.read(In::x, ub.out(Out::out));
    (u, ub)
}

/// A node `u` of `tied` reading `o.f`, its `x` starting as what the node `ub` of `base` gives.
fn looped(f: Faulty<'_>) -> Node<'_> {
    let u = reading(f, "u", Planted::Tied);
    u.read(In::first, f.s.add(Planted::Base).named("ub").out(Out::out));
    u
}

/// [`based`] of `tied` and beside it `r`, a node of `component` reading `o.f`.
fn relayed<'s>(f: Faulty<'s>, component: Planted) -> Node<'s> {
    based(f, Planted::Tied);
    reading(f, "r", component)
}

/// The planted library with the parts faults are made of, and an API no device of which opens.
fn faulty_library() -> Library {
    let mut lib = planted_library(&Arc::default());
    // Not native: only what lists it and has code for it fits it.
    let (name, mut nowhere) = mr_testing::unopenable(&lib);
    nowhere.facts.native = false;
    lib.apis_mut().push((name, nowhere));
    lib.components_mut().extend([
        (Planted::Opens.name(), mr_core::component_maker(opens)),
        (Planted::Asks.name(), mr_core::component_maker(asks)),
        (Planted::Tied.name(), mr_core::component_maker(|| tied(Access::Calls, false, None))),
        ("tied_stored", mr_core::component_maker(|| tied(Access::AtAny, false, None))),
        ("tied_requires", mr_core::component_maker(|| tied(Access::Calls, true, None))),
        ("tied_nowhere", mr_core::component_maker(|| tied(Access::Calls, false, Some("unopenable")))),
        (Planted::Wordless.name(), mr_core::component_maker(wordless)),
        ("relay", mr_core::component_maker(|| relay(Access::Calls))),
        ("relay_stored", mr_core::component_maker(|| relay(Access::AtAny))),
        // One stored value of a type stating no stored form.
        (Planted::Formless.name(), mr_core::component_maker(|| planted(vec![], vec![opened("h")], vec![once("hold", &[], &[0])], |_| Box::new(Opens)))),
        ("unwritten", mr_core::component_maker(|| planted(vec![], vec![words("out")], vec![], |_| Box::new(Base)))),
    ]);
    lib
}

/// A fault of each check a structure passes before any code is made, in the order they are made,
/// all in one structure: each says what it says alone, and what reads what is refused says nothing.
#[test]
fn a_fault_of_each_check_is_refused_beside_every_other() {
    mr_testing::refused_beside_each_other(&faulty_library(), &[
        // A generic part of no type.
        (
            wired(&[("bare", "join"), ("bp", "pass")], &[("bare.whole", "bp.x")], |_| {}),
            &[(Why::MissingInput, "bare")],
        ),
        // The features: an output made without one.
        (
            wired(&[("fb", "base"), ("fe", "extra"), ("fp", "pass")], &[("fb.out", "fe.x"), ("fv", "fe.view"), ("fe.sparkle", "fp.x")], |g| g.inputs.push(input_node("fv", "Vec<Sight<0>>", &[]))),
            &[(Why::Unknown, "fp.x")],
        ),
        // Groups, and what an input node states.
        (
            wired(&[("ga", "base"), ("gp", "pass")], &[("g", "gp.x")], |g| g.groups.push(group_of("g", "Words", &[("x", "ga.out")]))),
            &[(Why::TypeMismatch, "g")],
        ),
        (
            wired(&[("kb", "base"), ("ke", "extra")], &[("kb.out", "ke.x"), ("kv", "ke.view")], |g| g.inputs.push(input_node("kv", "Vec<Sight<0>>", &[("shine", 2.0)]))),
            &[(Why::Value, "kv")],
        ),
        // Input nodes: of no type, two of a name, of no such field.
        (
            wired(&[("ip", "pass")], &[("it", "ip.x")], |g| {
                g.inputs.push(input_node("it", "Nothing", &[]));
                show(g, "io", "it");
            }),
            &[(Why::Unknown, "it")],
        ),
        (
            wired(&[("dp", "pass")], &[("dt", "dp.x")], |g| {
                g.inputs.push(input_node("dt", "Words", &[]));
                g.inputs.push(input_node("dt", "Words", &[]));
            }),
            &[(Why::Twice, "dt"), (Why::Twice, "dt")],
        ),
        (
            wired(&[("fq", "pass")], &[("ff", "fq.x")], |g| g.inputs.push(input_node("ff", "Words", &[("zz", 1.0)]))),
            &[(Why::Value, "ff")],
        ),
        // Gates, and an edge's mode.
        (
            wired(&[("tb", "base"), ("tp", "pass")], &[("tb.out", "tp.x")], |g| g.edges[0].gates.push(gated(&[("loss", 2.0)]))),
            &[(Why::Value, "tb.out -> tp.x")],
        ),
        (
            wired(&[("sb", "base"), ("sp", "pass_in_run")], &[("sb.out", "sp.x")], |g| g.edges[0].timing = Timing::asynchronous()),
            &[(Why::TypeMismatch, "sb.out -> sp.x")],
        ),
        // Nodes: of no component, one declaring itself wrongly, two of a name.
        (
            wired(&[("ub", "nothing"), ("up", "pass")], &[("ub.out", "up.x")], |g| show(g, "uo", "ub.out")),
            &[(Why::Unknown, "ub")],
        ),
        (
            wired(&[("wd", "unwritten"), ("wp", "pass")], &[("wd.out", "wp.x")], |_| {}),
            &[(Why::Part, "wd")],
        ),
        (
            wired(&[("nn", "base"), ("nn", "base"), ("np", "pass")], &[("nn.out", "np.x")], |_| {}),
            &[(Why::Twice, "nn")],
        ),
        // Binding: unbound, of another type, bound twice, late in a circle.
        (
            wired(&[("mb", "pass")], &[], |_| {}),
            &[(Why::MissingInput, "mb")],
        ),
        (
            wired(&[("xb", "base"), ("xm", "blind"), ("xp", "pass")], &[("xb.out", "xm.x"), ("xm.out", "xp.x")], |_| {}),
            &[(Why::TypeMismatch, "xm.out -> xp.x")],
        ),
        (
            wired(&[("ya", "base"), ("yp", "pass")], &[("ya.out", "yp.x"), ("ya.out", "yp.x")], |_| {}),
            &[(Why::Twice, "ya.out -> yp.x")],
        ),
        // From no node, from no output, what an iterated edge's input starts as from no node, and a
        // knob the edge's timing does not have.
        (
            wired(&[("qp", "pass")], &[("gone.out", "qp.x")], |_| {}),
            &[(Why::Unknown, "gone.out")],
        ),
        (
            wired(&[("qb", "base"), ("qo", "pass")], &[("qb.nothing", "qo.x")], |_| {}),
            &[(Why::Unknown, "qb.nothing")],
        ),
        (
            wired(&[("qw", "wordless"), ("qr", "relay"), ("qk", "asks")], &[("qw.f", "qr.f"), ("gone.g", "qr.first"), ("qr.g", "qr.h"), ("qr.g", "qk.f")], |g| g.edges[2].timing = Timing::Iterated),
            &[(Why::Unknown, "gone.g")],
        ),
        (
            wired(&[("qs", "opens"), ("qt", "asks")], &[("qv", "qs.view"), ("qs.f", "qt.f")], |g| {
                g.inputs.push(input_node("qv", "Vec<Sight<0>>", &[]));
                g.edges[1].timing = Timing::Asynchronous { knobs: vec![("zz".into(), 1.0)] };
                show(g, "qshown", "qt.out");
            }),
            &[(Why::Unknown, "qs.f -> qt.f")],
        ),
        (
            wired(&[("lw", "wordless"), ("lr", "relay"), ("lk", "asks")], &[("lw.f", "lr.f"), ("lr.g", "lr.h"), ("lr.g", "lk.f")], |g| g.edges[1].timing = Timing::Late),
            &[(Why::SelfReference, "lr.h")],
        ),
        (
            wired(&[("vw", "wordless"), ("vr", "relay"), ("vk", "asks")], &[("vw.f", "vr.f"), ("vr.g", "vr.h"), ("vr.g", "vk.f")], |g| g.edges[1].gates.push(gated(&[]))),
            &[(Why::Cycle, "gate 1 of vr.g -> vr.h")],
        ),
        // A device not opened, and placement.
        (
            wired(&[("of", "wordless"), ("ob", "base"), ("ot", "tied_nowhere"), ("op", "pass")], &[("of.f", "ot.f"), ("ob.out", "ot.x"), ("ot.out", "op.x")], |g| {
                g.edges[2].timing = Timing::InRun { fuse: Some(true), said: false };
                show(g, "oshown", "op.out");
            }),
            &[(Why::unopened(), "cpu")],
        ),
        (
            wired(&[("pf", "wordless"), ("pb", "base"), ("pt", "tied_stored")], &[("pf.f", "pt.f"), ("pb.out", "pt.x")], |_| {}),
            &[(Why::TypeMismatch, "pt.f")],
        ),
        // Order, rounds, and the marks of edges.
        (
            wired(&[("ca", "pass"), ("cb", "pass")], &[("ca.out", "cb.x"), ("cb.out", "ca.x")], |_| {}),
            &[(Why::Cycle, "ca.pass, cb.pass")],
        ),
        (
            wired(&[("rb", "base"), ("rp", "pass")], &[("rb.out", "rp.first"), ("rp.out", "rp.x")], |g| g.edges[1].timing = Timing::Iterated),
            &[(Why::TypeMismatch, "rp.out -> rp.x")],
        ),
        (
            wired(&[("ma", "base"), ("mp", "pass")], &[("ma.out", "mp.x")], |g| g.edges[0].timing = Timing::InRun { fuse: Some(true), said: false }),
            &[(Why::Conflict, "ma.out -> mp.x")],
        ),
        // What a check follows through an input refused: open functions handed between programs made
        // over one of no component, a cycle closed through an edge refused.
        (
            wired(&[("eo", "opens"), ("er", "relay"), ("en", "nothing"), ("ek", "asks")], &[("ev", "eo.view"), ("eo.f", "er.f"), ("en.g", "er.h"), ("er.g", "ek.f")], |g| {
                g.inputs.push(input_node("ev", "Vec<Sight<0>>", &[]));
                g.edges[3].timing = Timing::asynchronous();
                show(g, "eshown", "ek.out");
            }),
            &[(Why::Unknown, "en")],
        ),
        (
            wired(&[("ha", "base"), ("hp", "pass"), ("hq", "pass")], &[("ha.out", "hp.first"), ("hp.out", "hq.x"), ("hq.out", "hp.x")], |g| {
                g.edges[1].gates.push(gated(&[("loss", 2.0)]));
                g.edges[2].timing = Timing::Iterated;
            }),
            &[(Why::Value, "hp.out -> hq.x")],
        ),
        // An input fed in rounds that starts as an open function that did not cross a gate.
        (
            wired(&[("jw", "wordless"), ("jr", "relay"), ("jk", "asks"), ("jo", "relay")], &[("jw.f", "jr.f"), ("jr.g", "jr.h"), ("jr.g", "jo.f"), ("jr.g", "jo.first"), ("jo.g", "jo.h"), ("jo.g", "jk.f")], |g| {
                g.edges[1].gates.push(gated(&[]));
                g.edges[3].gates.push(gated(&[]));
                g.edges[4].timing = Timing::Iterated;
            }),
            &[(Why::Cycle, "gate 1 of jr.g -> jr.h"), (Why::Cycle, "gate 1 of jr.g -> jo.first")],
        ),
        // One in a program of its own.
        (
            wired(&[("ao", "opens"), ("ak", "asks")], &[("av", "ao.view"), ("ao.f", "ak.f")], |g| {
                g.inputs.push(input_node("av", "Vec<Sight<0>>", &[]));
                g.edges[0].timing = Timing::InRun { fuse: Some(true), said: false };
                g.edges[1].timing = Timing::asynchronous();
                show(g, "shown", "ak.out");
            }),
            &[(Why::Conflict, "av.value -> ao.view")],
        ),
        // Units: two of a name.
        (
            wired(&[], &[], |g| g.topology.units = vec![UnitSpec::on("twin", &["cpu"]), UnitSpec::on("twin", &["cpu"])]),
            &[(Why::Twice, "twin")],
        ),
    ]);
}

/// A producer's fault (in a part run asynchronously) beside an output lacking support, for each
/// check a producer's part passes: both named, by the gathering alone (which makes no code) as by
/// compiling.
#[test]
fn a_producers_fault_is_refused_beside_another() {
    let lib = faulty_library();
    // `two` and beside it the producer `o`, reading `v`, read asynchronously by `t`, the fault
    // `plant` puts there.
    let produced = |blocking: Planted, plant: Plant| {
        built(|s| {
            let v = two_in(s, 1, blocking).0;
            let o = s.add(Planted::Opens).named("o");
            let t = s.add(Planted::Asks).named("t");
            let bound = o.read(In::view, v);
            t.read(In::f, o.out(Out::f)).asynchronous();
            s.output(t.out(Out::out)).named("c");
            plant(Faulty { s, v, o, bound });
        })
    };
    let options = Options { builds: Builds::Wait, ..Options::default() };
    // Per check (its nodes, edge binding, what is observed, fusion marks; engines opened,
    // placement, order, rounds, offers, an input unconnected, types mismatched: planted in a
    // node `u` of the producer reading `o.f`):
    // the producer's fault (on its node, on the edge into it, in what is planted), what names it
    // and how many refusals there are in all (the lacking support and the fault, once per output
    // lacking it and per place at fault).
    let faults: [(Plant, Why, &str, usize); 19] = [
        (|f| { f.o.knob("zz", 1); }, Why::Unknown, "o", 2),
        (|f| { f.o.read(In::view, f.v); }, Why::Twice, "v.value -> o.view", 2),
        (|f| { f.bound.fuse(); }, Why::Conflict, "v.value -> o.view", 2),
        // (Read, as a device nobody reads anything on is not opened: by an output, lacking the
        // support too.)
        (|f| { f.s.output(based(f, Planted::TiedNowhere).0.out(Out::out)).named("d"); }, Why::unopened(), "cpu", 3),
        (|f| { based(f, Planted::TiedStored); }, Why::TypeMismatch, "u.f", 2),
        (|f| { let u = reading(f, "u", Planted::Tied); u.read(In::x, u.out(Out::out)); }, Why::Cycle, "u.tie", 2),
        (|f| { let u = looped(f); u.read(In::x, u.out(Out::out)).iterated(); }, Why::TypeMismatch, "u.out -> u.x", 2),
        (|f| { based(f, Planted::TiedRequires); }, Why::TypeMismatch, "u", 2),
        (|f| { reading(f, "u", Planted::Tied); }, Why::MissingInput, "u", 2),
        (|f| {
            let base = based(f, Planted::Tied).1;
            let w = f.s.add(Planted::Tied).named("w");
            w.read(In::f, base.out(Out::out));
            w.read(In::x, base.out(Out::out));
        }, Why::TypeMismatch, "ub.out -> w.f", 2),
        (|f| {
            let u = looped(f);
            u.read(In::x, u.out(Out::out)).iterated();
            u.read(In::x, u.out(Out::out)).iterated();
        }, Why::Twice, "u.out -> u.x", 2),
        (|f| { let r = relayed(f, Planted::Relay); r.read(In::h, r.out(Out::g)).late(); }, Why::SelfReference, "r.h", 2),
        (|f| { let r = relayed(f, Planted::Relay); r.read(In::h, r.out(Out::g)).gate(Gate::default()); }, Why::Cycle, "gate 1 of r.g -> r.h", 2),
        (|f| {
            let r = relayed(f, Planted::RelayStored);
            r.read(In::h, f.s.add(Planted::Formless).named("w").out(Out::h));
            f.s.add(Planted::Asks).named("k").read(In::f, r.out(Out::g)).gate(Gate::default());
        }, Why::TypeMismatch, "gate 1 of r.g -> k.f", 2),
        (|f| { let r = relayed(f, Planted::RelayStored); r.read(In::h, r.out(Out::g)).gate(Gate::default()); }, Why::TypeMismatch, "r.h", 2),
        (|f| { based(f, Planted::Tied); f.s.unit(&["nowhere"]).named("k"); }, Why::Unknown, "k", 2),
        (|f| { based(f, Planted::Tied); f.s.unit(&["cpu", "cpu"]).named("k"); }, Why::Twice, "k", 2),
        (|f| {
            based(f, Planted::Tied);
            let u = reading(f, "u2", Planted::Tied);
            u.read(In::x, u.out(Out::out)).iterated();
        }, Why::MissingInput, "u2.out -> u2.x", 2),
        // What only a node's object says: whether it takes the words of a state that arrives.
        (|f| {
            let u = f.s.add(Planted::Asks).named("u");
            // Two values let wait: `w` and `u` are no one part in lockstep, so the state arrives
            // (`u` makes an output in no group with `c`: a producer of its own).
            u.read(In::f, f.s.add(Planted::Wordless).named("w").out(Out::f)).asynchronous().knob("waiting", 2);
            f.s.output(u.out(Out::out)).named("d");
        }, Why::Unfit, "w as it arrived.give", 2),
    ];
    for (plant, why, at, refusals) in faults {
        let g = produced(Planted::Block, plant);
        let gathered = Program::refused(&g, &lib, options);
        assert!(gathered.iter().any(|e| e.why == Why::Unsupported && e.reason.contains("`s.out -> b.x`")), "{gathered:?}");
        assert!(holds(&gathered, why, at, &[]), "{why:?} at {at}: {gathered:?}");
        assert_eq!(gathered.len(), refusals, "{why:?} at {at}: {gathered:?}");
        assert_eq!(refused(&g, &lib), gathered);
    }
    let fine = produced(Planted::Blind, |_| {});
    assert!(Program::refused(&fine, &lib, options).is_empty());
}

/// Each feature a statement supports adds as many lines to its scalar code, and as many
/// choices, as the one before it: one feature more never doubles them.
#[test]
fn a_feature_adds_as_much_scalar_code_as_the_one_before() {
    let choice = |l: &str| ["$if ", "$with ", "$holds "].iter().any(|c| l.trim().starts_with(c));
    let count = |code: &str| [code.lines().count(), code.lines().filter(|l| choice(l)).count()];
    let [one, two, three] = planted::glint::GROWN.map(count);
    for (k, what) in ["lines", "choices"].iter().enumerate() {
        assert_eq!(three[k] - two[k], two[k] - one[k], "{what} of one, two and three features: {}, {}, {}", one[k], two[k], three[k]);
    }
}

/// The view not requesting `shine`: the output says it left out, the glow's input node is
/// dropped and no edge binds it.
#[test]
fn left_out_its_input_is_not_bound() {
    let lib = planted_library(&Arc::default());
    let mut p = compiled(&two(0), &lib).unwrap();
    assert_eq!(p.features()[0].left_out, ["shine"]);
    assert!(p.inputs().iter().all(|(n, _)| n != "g"), "the glow's input node is dropped: {:?}", p.inputs());
    assert!(p.edges().iter().all(|e| !e.edge.contains("glow")), "{:?}", p.edges().iter().map(|e| &e.edge).collect::<Vec<_>>());
    assert_eq!(first_words(&mut p), [("a".to_string(), 1), ("b".to_string(), 1)]);
}

/// [`two_by`], what shiny glows from made of the input `g` by a node `n`, then by a ring of two over
/// a late edge, `r` and `t`; beside them `w`, which nothing reads, of the input `u`.
fn glowing_from_afar(shine: i32) -> BuiltStructure {
    let mut g = two_by(shine, Planted::Blind);
    g.inputs.push(mr_testing::input_node("u", "Words", &[]));
    g.nodes.extend(["n", "r", "t", "w"].map(|id| mr_testing::node_of(id, "pass")));
    mr_testing::edge_mut(&mut g, "g", "s.glow").from = mr_testing::end("t.out");
    let links = [("g", "n.x"), ("n.out", "r.first"), ("t.out", "r.x"), ("r.out", "t.x"), ("u", "w.x")];
    g.edges.extend(links.map(|(a, b)| mr_testing::link(a, b)));
    mr_testing::edge_mut(&mut g, "t.out", "r.x").timing = mr_core::structure::Timing::Late;
    g
}

/// What only an input existing with `shine` leads to is not there without it, a ring of nodes too:
/// neither made nor called, its input nodes none of the program's. What nothing read as the
/// structure was given stands as it did, and a node of no known component is refused all the same.
#[test]
fn what_a_feature_turned_off_leaves_unread_is_not_there() {
    let lib = planted_library(&Arc::default());
    for (shine, there) in [(0, false), (1, true)] {
        let p = compiled(&glowing_from_afar(shine), &lib).unwrap();
        let has = |id: &str| p.inputs().iter().any(|(n, _)| n == id);
        assert_eq!((has("g"), has("u")), (there, true), "shine {shine}: {:?}", p.inputs());
        let made = |id: &str| p.edges().iter().any(|e| e.edge.contains(&format!("-> {id}.")));
        for id in ["n", "r", "t"] {
            assert_eq!(made(id), there, "shine {shine}, {id}: {:?}", p.edges().iter().map(|e| &e.edge).collect::<Vec<_>>());
        }
        assert!(made("w") && made("s"), "shine {shine}");
    }
    let mut g = glowing_from_afar(0);
    mr_testing::node_mut(&mut g, "n").component = "nothing".into();
    let e = refused(&g, &lib);
    assert!(holds(&e, Why::Unknown, "n", &["`nothing`"]), "{e:?}");
}

/// An edge observed is read, though the input it goes into exists only with `shine`: what it carries
/// is handed out without it too. One from an output that is not there is refused, by both names.
#[test]
fn an_edge_observed_is_read_though_its_feature_is_off() {
    let lib = planted_library(&Arc::default());
    for shine in [0, 1] {
        let mut g = glowing_from_afar(shine);
        mr_testing::edge_mut(&mut g, "t.out", "s.glow").observe = Some("seen".into());
        let mut p = compiled(&g, &lib).unwrap();
        p.set_input("g", &InputElement::of("Words", &[]), vec![10]).unwrap();
        let got = first_words(&mut p);
        assert!(got.contains(&("seen".to_string(), 10)), "shine {shine}: {got:?}");
        assert!(got.contains(&("a".to_string(), 1 + 10 * shine as u32)), "shine {shine}: {got:?}");
    }
    let sparkling = |shine| {
        let mut g = built(|s| {
            let e = extra_of(s, shine);
            let j = s.add(Planted::Shiny).named("j");
            j.read(In::x, s.add(Planted::Base).named("other").out(Out::out));
            j.read(In::glow, e.out(Out::sparkle));
            s.output(j.out(Out::out)).named("o");
        });
        g.edges.push(mr_testing::link("v", "j.view"));
        mr_testing::edge_mut(&mut g, "e.sparkle", "j.glow").observe = Some("seen".into());
        g
    };
    assert!(first_words(&mut compiled(&sparkling(1), &lib).unwrap()).contains(&("seen".to_string(), 100)));
    let e = refused(&sparkling(0), &lib);
    assert!(holds(&e, Why::Unknown, "e.sparkle -> j.glow", &["`seen`", "`e.sparkle`", "`shine`"]), "{e:?}");
}

/// A function writing only an output existing with `shine` is called only with it on; a reader
/// needing that output of a node made without it is refused, the reason naming the edge.
#[test]
fn a_function_existing_only_with_a_feature_is_called_only_with_it() {
    let seen = Arc::<Seen>::default();
    let lib = planted_library(&seen);
    for (shine, sparkles, called) in [(0, false, false), (1, true, true)] {
        let at = format!("shine={shine} sparkles shown: {sparkles}");
        seen.sparks.store(0, Ordering::Relaxed);
        let g = built(|s| {
            let e = extra_of(s, shine);
            s.output(e.out(Out::out)).named("o");
            if sparkles {
                s.output(e.out(Out::sparkle)).named("s");
            }
        });
        let mut p = compiled(&g, &lib).unwrap();
        let mut ran = 0;
        let frames: Vec<_> = (0..3)
            .map(|_| {
                let f = first_words(&mut p);
                ran += p.ran().iter().filter(|c| *c == "e.spark").count() as u64;
                f
            })
            .collect();
        assert_eq!(p.calls().contains(&"e.spark".to_string()), called, "{at}: {:?}", p.calls());
        // Called each time it runs (once: the frames after the first read what it read).
        assert_eq!(seen.sparks.load(Ordering::Relaxed), ran, "{at}");
        assert_eq!(ran > 0, called, "{at}");
        assert_eq!(frames[2][0], ("o".to_string(), 1), "{at}");
        if called {
            assert_eq!(frames[2][1], ("s".to_string(), 100), "{at}");
        }
    }
    let g = built(|s| {
        let e = extra_of(s, 0);
        let p = s.add(Planted::Pass).named("p");
        p.read(In::x, e.out(Out::sparkle));
        s.output(p.out(Out::out)).named("o");
    });
    let e = refused(&g, &lib);
    assert!(holds(&e, Why::Unknown, "p.x", &["`e.sparkle`", "`shine`"]), "{e:?}");
}

/// `paint`: its input `x`, plus `glow` made with `shine`, `gleam` made with `gleam`, `glimmer`
/// made with both; `spark` (writing the output existing only with both): 7 times `glimmer`.
struct Glimmers(bool, bool);
impl DynNode for Glimmers {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 1 {
            return io.write(Out::sparkle, Words(vec![7 * first(io, In::glimmer)]));
        }
        let mut v = first(io, In::x);
        for (input, on) in [(In::glow, self.0), (In::gleam, self.1), (In::glimmer, self.0 && self.1)] {
            v += if on { first(io, input) } else { 0 };
        }
        io.write(Out::out, Words(vec![v]));
    }
}

const GLIMMERS: &str = "
fn $self.paint() -> u32 {
    var v = $any.x(0u);
$with shine
    v += $any.glow(0u);
$end
$with gleam
    v += $any.gleam(0u);
$end
$with shine
$with gleam
    v += $any.glimmer(0u) * GLIMMER_HELD;
$end
$end
    return v;
}
$with shine
$with gleam
fn $self.spark() -> u32 {
    return 7u * $any.glimmer(0u);
}
$end
$end
";

/// `words` as code of the API holding words sees them, with `decls` for it.
fn held(name: &'static str, decls: &'static str) -> Port {
    static TYPES: OnceLock<[ApiType; 1]> = OnceLock::new();
    let api = holding(&mr_parts::library());
    let mut port = words(name).code(api, decls);
    let stored = port.stored.as_mut().expect("stored");
    stored.types = TYPES.get_or_init(|| [ApiType { api, name: "u32", decls: "" }]);
    port
}

fn glimmers() -> Component {
    let lib = mr_parts::library();
    let mut functions = vec![once("paint", &[0, 1, 2, 3], &[0]), once("spark", &[3], &[1])];
    functions.iter_mut().for_each(|f| f.apis.push(holding(&lib)));
    let both = |p: Port| p.only_with(SHINE).only_with(GLEAM);
    let mut c = planted(
        vec![
            held("x", ""),
            held("glow", "").only_with(SHINE),
            held("gleam", "").only_with(GLEAM),
            both(held("glimmer", "const GLIMMER_HELD = 1u;")),
            view(&[SHINE, GLEAM]),
        ],
        vec![held("out", ""), both(held("sparkle", ""))],
        functions,
        |k| Box::new(Glimmers(k.with(SHINE.name), k.with(GLEAM.name))),
    );
    c.code = vec![(holding(&lib), GLIMMERS)];
    c
}

/// Its input `x` plus, where bound, its input `y`.
struct Joins;
impl DynNode for Joins {
    fn call(&mut self, _: usize, io: &mut Io) {
        let y = io.read_value(In::y).map_or(0, |_| first(io, In::y));
        io.write(Out::out, Words(vec![first(io, In::x) + y]));
    }
}

fn joins() -> Component {
    planted(
        vec![words("x"), words("y").optional()],
        vec![words("out").carries(In::x).carries(In::y)],
        vec![once("join", &[0, 1], &[0])],
        |_| Box::new(Joins),
    )
}

/// An input and an output existing only with two features together: bound, written and their
/// function built and called with both requested by the view, and not with one of them or none,
/// natively and on the GPU; a reader needing that output of a node made without one is refused.
#[test]
fn a_port_existing_with_two_features_is_built_and_bound_only_with_both() {
    let seen = Arc::<Seen>::default();
    let mut lib = planted_library(&seen);
    lib.components_mut().extend([(Planted::Glimmers.name(), mr_core::component_maker(glimmers)), (Planted::Joins.name(), mr_core::component_maker(joins))]);
    for (gpu, device) in [(false, "native"), (true, "gpu")] {
        for (shine, gleam) in [(1, 1), (1, 0), (0, 1), (0, 0)] {
            let at = format!("{device}, shine {shine}, gleam {gleam}");
            let joined = built(|s| {
                let e = glimmering(s, shine, gleam, gpu);
                let j = s.add(Planted::Joins).named("j");
                j.read(In::x, e.out(Out::out));
                j.read(In::y, e.out(Out::sparkle));
                s.output(j.out(Out::out)).named("o");
            });
            let mut p = match reached(&joined, &lib, &at) {
                Ok(p) => p,
                Err(None) => continue,
                Err(Some(e)) => panic!("{at}: {e}"),
            };
            let sources = seen.recorded();
            let both = shine + gleam == 2;
            assert_eq!(p.inputs().iter().any(|(n, _)| n == "k"), both, "{at}: {:?}", p.inputs());
            for port in ["e.glimmer", "e.sparkle"] {
                assert_eq!(p.edges().iter().any(|e| e.edge.contains(port)), both, "{at}: {port}");
            }
            assert_eq!(p.calls().contains(&"e.spark".to_string()), both, "{at}: {:?}", p.calls());
            let shaders: Vec<&String> = sources.iter().filter(|s| s.contains("@compute")).collect();
            assert_eq!(shaders.len(), if device == "gpu" { 1 + usize::from(both) } else { 0 }, "{at}: {sources:?}");
            assert_eq!(shaders.iter().any(|s| s.contains("GLIMMER_HELD")), both && device == "gpu", "{at}");
            for (name, on, v) in [("g", shine == 1, 10), ("h", gleam == 1, 300), ("k", both, 1000)] {
                if on {
                    p.set_input(name, &InputElement::of("Words", &[]), vec![v]).unwrap();
                }
            }
            let want = 1 + 10 * shine + 300 * gleam + if both { 8000 } else { 0 };
            assert_eq!(first_words(&mut p), [("o".to_string(), want as u32)], "{at}");
        }
    }
    let passed = built(|s| {
        let e = glimmering(s, 1, 0, false);
        let p = s.add(Planted::Pass).named("p");
        p.read(In::x, e.out(Out::sparkle));
        s.output(p.out(Out::out)).named("o");
    });
    let e = refused(&passed, &lib);
    assert!(holds(&e, Why::Unknown, "p.x", &["`shine` and `gleam`", "without `gleam`"]), "{e:?}");
}

/// An output no edge reads, not shown and not observed: the function writing only it is neither
/// built (no unit of its own) nor called, its feature requested by the view or not, natively and on the GPU.
#[test]
fn a_function_writing_only_an_output_nothing_reads_is_neither_built_nor_called() {
    let seen = Arc::<Seen>::default();
    let mut lib = planted_library(&seen);
    lib.components_mut().push((Planted::Glimmers.name(), mr_core::component_maker(glimmers)));
    for shine in [0, 1] {
        let at = format!("extra, shine {shine}");
        seen.sparks.store(0, Ordering::Relaxed);
        let shown = built(|s| {
            let e = extra_of(s, shine);
            s.output(e.out(Out::out)).named("o");
        });
        let mut p = compiled(&shown, &lib).unwrap();
        for _ in 0..2 {
            assert_eq!(first_words(&mut p), [("o".to_string(), 1)], "{at}");
        }
        assert!(!p.calls().contains(&"e.spark".to_string()), "{at}: {:?}", p.calls());
        assert_eq!(seen.sparks.load(Ordering::Relaxed), 0, "{at}");
    }
    for (gpu, device) in [(false, "native"), (true, "gpu")] {
        let at = format!("glimmers, {device}");
        let shown = built(|s| {
            let e = glimmering(s, 1, 1, gpu);
            s.output(e.out(Out::out)).named("o");
        });
        let mut p = match reached(&shown, &lib, &at) {
            Ok(p) => p,
            Err(None) => continue,
            Err(Some(e)) => panic!("{at}: {e}"),
        };
        let sources = seen.recorded();
        assert!(!p.calls().contains(&"e.spark".to_string()), "{at}: {:?}", p.calls());
        // One unit on the GPU, `paint`'s: none is built for `spark`.
        let shaders = sources.iter().filter(|s| s.contains("@compute")).count();
        assert_eq!(shaders, usize::from(device == "gpu"), "{at}: {sources:?}");
        for (name, v) in [("g", 10), ("h", 300), ("k", 1000)] {
            p.set_input(name, &InputElement::of("Words", &[]), vec![v]).unwrap();
        }
        assert_eq!(first_words(&mut p), [("o".to_string(), 1311)], "{at}");
    }
}

/// Open functions of a number.
type Opened = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

/// `spark` (only with `shine`): 1000 times the number; `plain`: the number and 1.
struct Opens;
impl DynNode for Opens {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            io.write::<Opened>(Out::sparkle, std::sync::Arc::new(|x| 1000 * x));
        } else {
            io.write::<Opened>(Out::f, std::sync::Arc::new(|x| x + 1));
        }
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, _: Vec<Vec<u32>>) {}
}

/// What the open functions it takes give for 7.
struct Asks;
impl DynNode for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let f = io.read::<Opened>(In::f).clone();
        io.write(Out::out, Marks(vec![f(7)]));
    }
}

fn opened(name: &'static str) -> Port {
    Port::of::<Opened>(name).empty(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 0u32) as Opened), code: &[], offers: &[] })
}

fn opens() -> Component {
    let open = |name, port| FnDecl { domain: Domain::Open, writes: vec![Write::Output { port, how: mr_core::Out::Callable }], ..once(name, &[], &[]) };
    let outputs = vec![opened("sparkle").only_with(SHINE), opened("f")];
    planted(vec![view(&[SHINE])], outputs, vec![open("spark", 0), open("plain", 1)], |_| Box::new(Opens))
}

/// Open functions over a state its component cannot take as words.
struct Wordless;
impl DynNode for Wordless {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 1 {
            io.write::<Opened>(Out::f, std::sync::Arc::new(|x| x));
        }
    }
}

fn wordless() -> Component {
    let keep = FnDecl { writes: vec![Write::State], ..once("keep", &[], &[]) };
    let writes = vec![Out::f.write(mr_core::Out::Callable)];
    let give = FnDecl { domain: Domain::Open, reads: vec![Read::State], writes, ..once("give", &[], &[]) };
    planted(vec![], vec![opened("f")], vec![keep, give], |_| Box::new(Wordless))
}

fn asks() -> Component {
    let mut f = once("ask", &[], &[0]);
    f.reads = vec![In::f.read(Access::Calls)];
    planted(vec![opened("f")], vec![marks("out").carries(In::f)], vec![f], |_| Box::new(Asks))
}

/// Gives `[0]`.
struct Tied;
impl DynNode for Tied {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![0]));
    }
}

/// A planted node reading an open value `f` as `how` says and (as stored) words `x`, giving
/// words `out`; `requires` the optional function `top` of `f` (which no provider offers), its
/// function run where `apis` say.
fn tied(how: Access, requires: bool, apis: Option<&'static str>) -> Component {
    let top = mr_core::TypeFn { name: "top", ..Default::default() };
    let f = if requires { opened("f").type_fn(top).requires("top") } else { opened("f") };
    let mut tie = once("tie", &[], &[0]);
    tie.reads = vec![Read::Input { input: 0, how }, In::x.read(Access::AtAny)];
    if let Some(api) = apis {
        tie.apis = vec![api];
    }
    let c = planted(vec![f, words("x").starts_as(In::first), words("first").optional()], vec![words("out")], vec![tie], |_| Box::new(Tied));
    Component { code: apis.map(|api| (api, "")).into_iter().collect(), ..c }
}

/// A planted node with open inputs `f` and `h`, giving the open value `g`, whose function reads
/// `f` by calling it and `h` as `how` says.
fn relay(how: Access) -> Component {
    let mut g = FnDecl { domain: Domain::Open, writes: vec![Out::g.write(mr_core::Out::Callable)], ..once("relay", &[], &[]) };
    g.reads = vec![In::f.read(Access::Calls), In::h.read(how)];
    planted(vec![opened("f"), opened("h").starts_as(In::first), opened("first").optional()], vec![opened("g")], vec![g], |_| Box::new(Opens))
}

/// How a table's row marks an edge.
type Mark = fn(Edge<'_>) -> Edge<'_>;

const TIMINGS: [(&str, Mark); 7] = [
    ("", |e| e),
    ("late", |e| e.late()),
    ("gate", |e| e.gate(Gate::default())),
    ("gate gate", |e| e.gate(Gate::default()).gate(Gate::default())),
    ("late gate", |e| e.late().gate(Gate::default())),
    ("async", |e| e.asynchronous()),
    ("async gate", |e| e.asynchronous().gate(Gate::default())),
];

/// The first word of output 0 of `p` once one is there (the empty value gives 0 until then).
fn first_given(p: &mut Program, at: &str) -> u32 {
    let start = std::time::Instant::now();
    loop {
        assert!(start.elapsed().as_secs() < 30, "{at}: nothing came");
        let got = first_words(p)[0].1;
        if got != 0 {
            return got;
        }
    }
}

/// Open functions of a node made with a feature or without it cross every timing of an edge
/// as themselves.
#[test]
fn open_functions_of_a_node_made_without_a_feature_cross_as_themselves() {
    let seen = Arc::<Seen>::default();
    let mut lib = planted_library(&seen);
    lib.components_mut().extend([(Planted::Opens.name(), mr_core::component_maker(opens)), (Planted::Asks.name(), mr_core::component_maker(asks))]);
    for shine in [0, 1] {
        for (timing, mark) in TIMINGS {
            let at = format!("shine={shine} {timing}");
            let asked = built(|s| {
                let v = requesting(s, &[("shine", shine)]);
                let o = s.add(Planted::Opens).named("o");
                let t = s.add(Planted::Asks).named("t");
                o.read(In::view, v);
                mark(t.read(In::f, o.out(Out::f)));
                s.output(t.out(Out::out)).named("out");
            });
            let mut p = compiled(&asked, &lib).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(first_given(&mut p, &at), 8, "{at}");
        }
    }
}

/// `spark` (only with `shine`): 1000 times the number; `plain`: the number and 1, made with
/// `shine` also 100 times what its input `glow` gives.
struct Tints(bool);
impl DynNode for Tints {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            return io.write::<Opened>(Out::sparkle, std::sync::Arc::new(|x| 1000 * x));
        }
        let glow = self.0.then(|| io.read::<Opened>(In::glow).clone());
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |x| x + 1 + glow.as_ref().map_or(0, |g| 100 * g(x))));
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, _: Vec<Vec<u32>>) {}
}

fn tints() -> Component {
    let mut c = opens();
    c.inputs = vec![opened("glow").only_with(SHINE), view(&[SHINE])];
    c.functions[1].reads = vec![Read::Input { input: 0, how: Access::Calls }];
    c.new = mr_core::node_maker(|k| Box::new(Tints(k.with(SHINE.name))));
    c
}

/// A node made again for its open functions (across a late, gated or asynchronous edge) is
/// made with the features its view requests.
#[test]
fn a_node_made_again_for_its_open_functions_is_made_with_the_features_it_is_made_with() {
    let seen = Arc::<Seen>::default();
    let mut lib = planted_library(&seen);
    lib.components_mut().extend([
        (Planted::Opens.name(), mr_core::component_maker(opens)),
        (Planted::Tints.name(), mr_core::component_maker(tints)),
        (Planted::Asks.name(), mr_core::component_maker(asks)),
    ]);
    for (shine, want) in [(1, 7 + 1 + 100 * 8), (0, 7 + 1)] {
        for (timing, mark) in TIMINGS {
            let at = format!("shine={shine} {timing}");
            let tinted = built(|s| {
                let v = requesting(s, &[("shine", shine)]);
                let o = s.add(Planted::Opens).named("o");
                let t = s.add(Planted::Tints).named("t");
                let a = s.add(Planted::Asks).named("a");
                o.read(In::view, v);
                t.read(In::view, v);
                t.read(In::glow, o.out(Out::f));
                mark(a.read(In::f, t.out(Out::f)));
                s.output(a.out(Out::out)).named("out");
            });
            let mut p = compiled(&tinted, &lib).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(first_given(&mut p, &at), want, "{at}");
        }
    }
}

/// A node object is one type for every set of the features its component supports inside
/// itself: made with none of them, with every one and with each alone, it is of one type, so its
/// native code is built once per component, not once per set of features (a feature more would
/// double it).
#[test]
fn a_node_object_is_one_type_for_every_set_of_its_features() {
    use mr_core::AsAny;
    let lib = mr_parts::library();
    let mut featured = 0;
    for (name, make) in lib.components() {
        let c = make();
        let mut names: Vec<&'static str> = c.inputs.iter().chain(&c.outputs).flat_map(Port::features).map(|f| f.name).collect();
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            continue;
        }
        featured += 1;
        let made = |without: Vec<&'static str>| {
            let knobs = mr_core::Knobs { without, ..mr_core::Knobs::checked(&c) };
            (c.new)(&knobs).as_any().type_id()
        };
        let mut types = vec![made(names.clone()), made(vec![])];
        types.extend(names.iter().map(|n| made(names.iter().copied().filter(|m| m != n).collect())));
        types.sort_unstable();
        types.dedup();
        assert_eq!(types.len(), 1, "component `{name}`: a type of node object per set of its features {names:?}");
    }
    assert!(featured >= 10, "the library's components supporting features inside themselves: {featured}");
}

/// A technique is scored with each feature it declares on through the path the feature adds,
/// and with it left out without: of the reference `material_shade` planted as a technique
/// beside it, a copy wrong only with lighting on (made as without it where made with it) scores
/// below its total at every setting but the one leaving lighting out, which scores fully; a
/// copy wrong only with lighting left out (a word of what it gives changed) the other way
/// round; a copy none of whose inputs reads lighting is refused, naming it as never on.
#[test]
fn a_technique_is_scored_through_each_features_path() {
    const REFERENCE: &str = "material_shade";
    const FEATURE: &str = "lighting";
    let lib = mr_parts::library();
    let r = lib.component(REFERENCE).unwrap();
    let technique = |wrong_on: bool| {
        let r = r.clone();
        mr_core::component_maker(move || {
            let inner = r.new.clone();
            let outputs = r.outputs.clone();
            let new = mr_core::node_maker(move |k| {
                let on = k.with(FEATURE);
                if wrong_on && on {
                    let mut without = k.clone();
                    without.without.push(FEATURE);
                    return inner(&without);
                }
                if wrong_on || on {
                    return inner(k);
                }
                // A word changed in the first element of each output it gives.
                let outputs = outputs.clone();
                mr_testing::around::around(inner(k), move |inner, function, io| {
                    inner.call(function, io);
                    for port in &outputs {
                        let (Some(stored), Some(v)) = (&port.stored, io.take_written(port.role())) else { continue };
                        let mut words = (stored.upload)(&v);
                        if let Some(w) = words.first_mut() {
                            *w = if *w == 12345.0f32.to_bits() { 54321.0f32.to_bits() } else { 12345.0f32.to_bits() };
                        }
                        io.write_value(port.role(), (stored.download)(&words, Some(v), stored.held));
                    }
                })
            });
            Component { meta: &[], tested: Some(REFERENCE), known: mr_core::known_maker(Vec::new), new, ..r.clone() }
        })
    };
    let sampling = mr_core::check::Sampling { seeds: vec![1], frames: 1, ways: 1 };
    for wrong_on in [true, false] {
        let mut planted = lib.clone();
        planted.components_mut().push(("planted_shade", technique(wrong_on)));
        let scores = mr_core::check::check(&planted, "planted_shade", &sampling);
        assert!(scores.iter().any(|s| s.modes.contains(&(FEATURE, "without"))), "{} scores, none leaving {FEATURE} out", scores.len());
        for s in &scores {
            println!("{s}");
            let i = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e:?}"));
            assert_eq!(s.reference, REFERENCE, "{s}");
            let left_out = s.modes.contains(&(FEATURE, "without"));
            assert_eq!(i.equal < i.total, left_out != wrong_on, "wrong with {FEATURE} {}: {s}", if wrong_on { "on" } else { "left out" });
        }
    }
    // A copy with an optional input more, existing only with the feature, which the reference
    // lacks: scored fully with the feature and without.
    let feature = r.inputs.iter().chain(&r.outputs).flat_map(Port::features).find(|f| f.name == FEATURE).expect("declared");
    let mut more = r.clone();
    more.inputs.push(Port { name: "planted_more", ..r.inputs[0].clone() }.only_with(feature).optional());
    let mut planted = lib.clone();
    planted.components_mut().push(("planted_more", mr_core::component_maker(move || Component { meta: &[], tested: Some(REFERENCE), known: mr_core::known_maker(Vec::new), ..more.clone() })));
    mr_testing::retyped(&mut planted, "shading", || mr_testing::naming("shading", "planted_more", "hits"));
    let scores = mr_core::check::check(&planted, "planted_more", &sampling);
    for left_out in [true, false] {
        assert!(scores.iter().any(|s| s.modes.contains(&(FEATURE, "without")) == left_out), "{FEATURE} left out {left_out}: no score");
    }
    for s in &scores {
        let i = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e:?}"));
        assert!(i.total > 0 && i.equal == i.total && s.reference == REFERENCE, "{s}");
    }
    // A copy whose inputs read the feature from none of them: never on, refused by name.
    let mut unread = r.clone();
    for p in &mut unread.inputs {
        p.reads.retain(|(n, _)| *n != FEATURE);
    }
    let mut planted = lib.clone();
    planted.components_mut().push(("planted_unread", mr_core::component_maker(move || Component { meta: &[], tested: Some(REFERENCE), ..unread.clone() })));
    let scores = mr_core::check::check(&planted, "planted_unread", &sampling);
    let why: Vec<String> = scores.iter().filter_map(|s| s.outcome.as_ref().err().map(|e| e.why.clone())).collect();
    assert!(scores.len() == 1 && why.len() == 1 && why[0].contains(&format!("`{FEATURE}`")) && why[0].contains("never on"), "{why:?}");
}

/// The most words of an output [`Small`] shows its feature in: the known answers', fewer than any
/// a generator makes.
const SMALL: usize = 64;

/// A node made `with` a feature and `without` it, giving what the first does only where its output
/// is [`SMALL`]: a feature no generated input shows.
struct Small {
    with: Box<dyn DynNode>,
    without: Box<dyn DynNode>,
    output: Port,
}

impl DynNode for Small {
    fn call(&mut self, function: usize, io: &mut Io) {
        self.with.call(function, io);
        let v = io.take_written(Out::colour).expect("the output written");
        match (self.output.stored.expect("stored").upload)(&v).len() <= SMALL {
            true => io.write_value(Out::colour, v),
            false => self.without.call(function, io),
        }
    }
    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        self.with.extents()
    }
}

/// A component declaring a feature and giving the same without it, where its reference does not,
/// is told by its check: the component, the feature and the inputs, out of the test and failing
/// nothing. One whose reference gives the same too fails it: its inputs do not show the
/// feature. One heeding the feature is told nothing of it.
#[test]
fn a_feature_declared_and_ignored_is_told_and_one_no_input_shows_apart() {
    const REFERENCE: &str = "material_shade";
    const FEATURE: &str = "lighting";
    let lib = mr_parts::library();
    let r = lib.component(REFERENCE).unwrap();
    // `c` as made by `new`, given its own maker, a node made without the feature by the second.
    type Making = fn(Box<dyn DynNode>, Box<dyn DynNode>, &Component) -> Box<dyn DynNode>;
    let made = |new: Making, technique: bool| {
        let r = r.clone();
        mr_core::component_maker(move || {
            let of = r.clone();
            let node = mr_core::node_maker(move |k| {
                let mut without = k.clone();
                without.without.push(FEATURE);
                new((of.new)(k), (of.new)(&without), &of)
            });
            match technique {
                true => Component { meta: &[], tested: Some(REFERENCE), known: mr_core::known_maker(Vec::new), new: node, ..r.clone() },
                false => Component { new: node, ..r.clone() },
            }
        })
    };
    let told = |lib: &Library| told_of(lib, "planted_shade", 2, &[FEATURE]);
    let ignoring: Making = |_, without, _| without;
    let small: Making = |with, without, of| Box::new(Small { with, without, output: of.outputs[0].clone() });
    let heeding: Making = |with, _, _| with;
    let mut planted = lib.clone();
    planted.components_mut().push(("planted_shade", made(ignoring, true)));
    let said = told(&planted);
    println!("{said:#?}");
    assert_eq!(said.len(), 1, "{said:#?}");
    let names = [mr_core::guard::IGNORED, "`planted_shade` declares feature `lighting` and ignores it", "hits by ", "`material_shade` does not"];
    assert!(names.iter().all(|n| said[0].contains(n)), "{said:#?}");
    let mut planted = lib.clone();
    planted.components_mut().push(("planted_shade", made(heeding, true)));
    assert_eq!(told(&planted), Vec::<String>::new());
    // Shown by no input, whoever is asked.
    for new in [small, ignoring] {
        let mut planted = lib.clone();
        mr_testing::remade(&mut planted, REFERENCE, made(small, false));
        planted.components_mut().push(("planted_shade", made(new, true)));
        let said = told(&planted);
        println!("{said:#?}");
        assert_eq!(said.len(), 1, "{said:#?}");
        let names = [mr_core::guard::NOT_SHOWN, "`planted_shade`'s check do not show feature `lighting`", "hits by "];
        assert!(names.iter().all(|n| said[0].contains(n)), "{said:#?}");
    }
}

/// What the check of component `name`, `frames` frames of one seed, tells of the features and knobs
/// `of`, failing or not; that it fails for nothing but a feature or knob.
pub(crate) fn told_of(lib: &Library, name: &str, frames: usize, of: &[&str]) -> Vec<String> {
    let scores = mr_core::check::check(lib, name, &mr_core::check::Sampling { seeds: vec![1], frames, ways: 4 });
    let judged = mr_core::guard::Records::default().judge(lib, &scores);
    let failed = mr_core::guard::failures(&judged);
    assert!(failed.iter().all(|f| [mr_core::guard::NOT_SHOWN, mr_core::guard::MISSTATED].iter().any(|l| f.starts_with(l))), "{failed:#?}");
    failed.into_iter().chain(mr_core::guard::declared(&judged)).filter(|l| of.iter().any(|f| l.contains(&format!("`{f}`")))).collect()
}

/// A feature or knob a feature hides, as its node type states, is shown by the check leaving that
/// one out: with the statement taken from the type, no input shows it. Its sets of modes are as
/// many either way.
#[test]
fn a_feature_another_hides_is_shown_with_that_one_left_out() {
    let lib = mr_parts::library();
    let mut unsaid = lib.clone();
    let c = lib.component("through_media").unwrap();
    let at = lib.types().iter().position(|(_, t)| t().is == c.is).expect("its node type");
    let stated = lib.types()[at].1;
    assert!(!stated().hides.is_empty());
    unsaid.types_mut()[at].1 = || {
        let lib = mr_parts::library();
        let is = lib.component("through_media").unwrap().is;
        let stated = lib.types().iter().map(|(_, t)| t()).find(|t| t.is == is).unwrap();
        mr_core::NodeType { hides: vec![], ..stated }
    };
    let told = |lib: &Library| told_of(lib, "through_media", 4, &["transparency", "cells"]);
    assert_eq!(told(&lib), Vec::<String>::new());
    let said = told(&unsaid);
    println!("{said:#?}");
    assert!(said.iter().all(|l| l.starts_with(mr_core::guard::NOT_SHOWN)), "{said:#?}");
    assert!(["`transparency`", "`cells`"].iter().all(|n| said.iter().any(|l| l.contains(n))), "{said:#?}");
    let sets = |lib: &Library| mr_core::check::mode_sets(lib, &c).len();
    assert_eq!(sets(&lib), sets(&unsaid));
}

/// No component of the library declares a feature it can never be made with
/// ([`mr_core::check::never_on`]).
#[test]
fn every_feature_declared_can_be_on() {
    let lib = mr_parts::library();
    let never: Vec<String> = lib.components().iter().filter_map(|(n, c)| mr_core::check::never_on(n, &c()).err()).collect();
    assert!(never.is_empty(), "{never:#?}");
}

/// Every component giving a kind of information a feature concerns, and reading that kind, says which
/// input's its output carries on: else a view asking that feature of what is read is refused behind
/// it, though the component hands it on.
#[test]
fn what_hands_on_a_kind_of_information_says_so() {
    let lib = mr_parts::library();
    let kinds: Vec<Kind> = mr_core::features::declared(&lib).values().flat_map(|f| f.concerns).copied().collect();
    let (mut silent, mut handing) = (vec![], 0);
    for (name, c) in lib.components() {
        let c = c();
        let holds = |p: &Port, k: &Kind| p.category.is_some_and(|c| c.carries(k));
        for out in &c.outputs {
            let read = |k: &&Kind| holds(out, k) && c.inputs.iter().any(|i| holds(i, k));
            if kinds.iter().any(|k| read(&k)) {
                handing += 1;
                if out.carries.is_empty() {
                    silent.push(format!("{name}.{}", out.name));
                }
            }
        }
    }
    assert!(handing > 0 && silent.is_empty(), "of {handing}: {silent:#?}");
}

/// `glimmers` reduced to `x` and `glow`, whose code holding words forgot `shine`: it reads `x`
/// alone, where its native object adds `glow` with `shine`.
fn dim() -> Component {
    let lib = mr_parts::library();
    let mut functions = vec![once("paint", &[0, 1], &[0])];
    functions.iter_mut().for_each(|f| f.apis.push(holding(&lib)));
    let inputs = vec![held("x", ""), held("glow", "").only_with(SHINE), view(&[SHINE])];
    let mut c = planted(inputs, vec![held("out", "")], functions, |k| Box::new(Shiny(k.with(SHINE.name))));
    c.code = vec![(holding(&lib), "fn $self.paint() -> u32 {\n    return $any.x(0u);\n}\n")];
    c
}

/// A component whose code for an API lacks a feature its ports declare says so
/// ([`Component::lacks`]), and placed there with the feature requested it is refused before any
/// code is made, naming the feature, the function, the API and the node, beside the structure's
/// other refusals; without the feature, or natively, it runs.
#[test]
fn a_feature_the_code_of_an_api_lacks_is_refused_there() {
    let mut lib = planted_library(&Arc::default());
    lib.components_mut().push((Planted::Dim.name(), mr_core::component_maker(dim)));
    let api = holding(&lib);
    assert_eq!(dim().lacks(api), ["shine"]);
    assert!(dim().lacks(native(&lib)).is_empty() && glimmers().lacks(api).is_empty());
    let structure = |shine: i32, gpu: bool, fault: bool| {
        built(|s| {
            let unit = gpu.then(|| s.unit(&["gpu"]).named("words"));
            let v = requesting(s, &[("shine", shine)]);
            let g = s.input("Words").named("g");
            let base = s.add(Planted::Base).named("base");
            // A second fault, refused beside it.
            let base = if fault { base.knob("zz", 1) } else { base };
            let e = placed(s.add(Planted::Dim).named("e"), unit);
            e.read(In::view, v);
            e.read(In::x, base.out(Out::out));
            e.read(In::glow, g);
            s.output(e.out(Out::out)).named("o");
        })
    };
    let options = Options { builds: Builds::Wait, ..Options::default() };
    let gathered = Program::refused(&structure(1, true, true), &lib, options);
    // The planted fault beside it is refused either way.
    if gathered.iter().any(|e| e.why == Why::Unreachable) {
        eprintln!("SKIPPED dim on the GPU: {gathered:?}");
        return;
    }
    let named = ["`gpu`", &format!("`{api}`"), "`shine`", "`e`"];
    assert!(holds(&gathered, Why::Unfit, "e.paint", &named), "{gathered:?}");
    assert!(gathered.iter().any(|e| e.why == Why::Unknown && e.reason.contains("`zz`")), "{gathered:?}");
    assert_eq!(gathered.len(), 2, "{gathered:?}");
    assert!(holds(&refused(&structure(1, true, false), &lib), Why::Unfit, "e.paint", &["`shine`"]));
    for (shine, gpu) in [(0, true), (1, false)] {
        let at = format!("shine {shine}, gpu {gpu}");
        let mut p = match reached(&structure(shine, gpu, false), &lib, &at) {
            Ok(p) => p,
            Err(None) => continue,
            Err(Some(e)) => panic!("{at}: {e}"),
        };
        // Without `shine` the input existing only with it is not bound, its input node dropped.
        if shine == 1 {
            p.set_input("g", &InputElement::of("Words", &[]), vec![10]).unwrap();
        }
        assert_eq!(first_words(&mut p), [("o".to_string(), 1 + 10 * shine as u32)], "{at}");
    }
}

/// Every library component's code for an API that lacks a feature its ports declare, from
/// [`Component::lacks`], said; each such feature is had by its code for another API (else no
/// placement of it would have it).
#[test]
fn the_library_says_which_features_each_apis_code_lacks() {
    let lib = mr_parts::library();
    let (mut said, mut judged) = (vec![], 0);
    for &(name, _) in lib.components() {
        let c = lib.component(name).expect("listed");
        let apis: Vec<&str> = lib.apis().iter().map(|(a, _)| *a).filter(|a| c.code(a).is_some()).collect();
        let declares = c.inputs.iter().chain(&c.outputs).any(|p| !p.features().is_empty());
        judged += apis.len() * usize::from(declares);
        for &api in &apis {
            for f in c.lacks(api) {
                let elsewhere = apis.iter().any(|&b| b != api && !c.lacks(b).contains(&f));
                assert!(elsewhere, "`{name}`: no API's code has the feature `{f}` it declares");
                said.push(format!("{name} {api} {f}"));
            }
        }
    }
    println!("lacking, of {judged} codes for an API of components declaring features: {said:?}");
    assert!(judged > 0, "no component's code for an API was judged");
}

/// Every shipped program takes a view requesting lighting, which every world uses: its shading
/// supports it, one that shades lit whether asked or not too, and what is between it and the
/// output carries it on.
#[test]
fn every_shipped_program_takes_a_view_requesting_lighting() {
    let lib = mr_parts::library();
    let refused = mr_core::check::each_at_once(&mr_parts::programs(), |p| {
        let mut g = p.built().unwrap();
        set_field(&mut g, "view", "lighting", Some(1.0));
        let mut why = Program::refused(&g, &lib, Options::default());
        why.retain(|e| !mr_testing::unopened(std::slice::from_ref(e)));
        (!why.is_empty()).then(|| format!("{}: {}", p.name, mr_core::compile::said(&why)))
    });
    let refused: Vec<String> = refused.into_iter().flatten().collect();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
