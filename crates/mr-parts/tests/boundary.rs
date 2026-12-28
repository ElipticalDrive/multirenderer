//! The boundary: input nodes set by the caller, output nodes handed to it. Names no part: a
//! planted pass-through node is made for each stored type of the library; the pipelines
//! with a pose are the shipped ones and their input found by what the pipeline's code says of it.
use mr_testing::{run_at, pipeline_fed};
use mr_parts::image::Image;
use std::{
    env,
    process::{Command, Stdio},
    sync::OnceLock,
};

use mr_core::{
    Access, Node, Domain, DynInstance, FnDecl, BuiltPipeline, InputElement, InputRole,
    InputValue, Io, Isolated, Library, Options, OutputRole, Port, CompiledPipeline, RendererThread, Stored, Worker,
    input, worker, Why,
};
use mr_testing::built;
use mr_parts::parts::{ChangesVolume, QueryHits, Shading, ViewCamera, VolumeQuery};

mr_core::roles! { in { r#in } out { out } }

mr_core::parts! { Planted { Pass0 = "pass_0" } }

const SCREEN: [u32; 2] = [4, 3];
/// What a worker started by this test serves: a pipeline's text.
const CHILD: &str = "MR_BOUNDARY_CHILD";

/// Every stored type of the library, by name.
fn types() -> &'static [(String, Port)] {
    static TYPES: OnceLock<Vec<(String, Port)>> = OnceLock::new();
    // A type of members has no stored form of its own: its members are listed as types.
    TYPES.get_or_init(|| {
        input::stored_types(&mr_parts::library()).into_iter().filter(|(_, p)| p.stored.is_some()).collect()
    })
}

/// A planted node reading its input whole and writing it again through the stored form.
struct Pass(Stored);

impl DynInstance for Pass {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = &self.0;
        let words = (stored.upload)(io.read_value(In::r#in).expect("connected"));
        io.write_value(Out::out, (stored.download)(&words, None, stored.held));
    }
}

/// The planted pass-through of the `k`-th stored type: input `in`, output `out`, the type as
/// declared (stating no parts given on demand: it passes the declared element's words), existing
/// with no feature (a view requests none here).
fn pass(k: usize) -> Node {
    let port = |name| Port { name, parts: None, only_with: vec![], ..types()[k].1.clone() };
    let stored = types()[k].1.stored.unwrap();
    // It hands on any words, whatever its type's checks find in them.
    let taking = stored.checks.expect("said").iter().fold(port("in"), |p, check| p.goes_on(*check, "it as it is"));
    Node {
        inputs: vec![taking],
        outputs: vec![port("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::AtAny)],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: mr_parts::library().native_apis(),
            ..FnDecl::new("pass", Domain::Once)
        }],
        doc: "Passes its input on.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Pass(stored))))
    }
    .passive()
}

/// The library with a planted pass-through `pass_K` for each stored type.
fn planted() -> Library {
    let mut lib = mr_parts::library();
    for k in 0..types().len() {
        lib.nodes_mut().push((Box::leak(format!("pass_{k}").into_boxed_str()), mr_core::node_maker(move || pass(k))));
    }
    lib
}

/// Words of a value of type `port`: three elements, each word a small number by its place,
/// `salt` choosing which.
fn value(port: &Port, salt: u32) -> Vec<u32> {
    let stored = port.stored.unwrap();
    let n = 3 * stored.words;
    (0..n as u32).map(|i| (i * 7 + salt) % 5 + 1).collect()
}

/// The words of the one output of the run `p` makes.
fn output(p: &mut CompiledPipeline) -> std::sync::Arc<[u32]> {
    let mut out = p.next_stored().unwrap();
    assert_eq!(out.len(), 1);
    out.remove(0).1
}

/// An input node `i` of type `ty`, its `fields` given, read by the planted node instance
/// `pass_{k}`, whose output is the pipeline's.
fn passed(ty: &str, k: usize, fields: &[(&str, i32)]) -> BuiltPipeline {
    built(|s| {
        let mut i = s.input(ty).named("i");
        for &(field, v) in fields {
            i = i.field(field, v);
        }
        let p = s.add(planted().listing(&format!("pass_{k}")).unwrap_or_else(|e| panic!("{e}"))).named("p");
        p.read(In::r#in, i);
        s.output(p.out(Out::out)).named("o");
    })
}

/// An input of each stored type, read by a planted node whose output is the pipeline's: unset it
/// is the type's empty value; set by the caller, the next run's output is it and holds, but for
/// a type of changes, which one run receives: the run after has the empty change; set
/// again, the next run changes. The output (of any stored type) is handed over as its stored
/// words, shown as an image only where an observer of its type exists. A type with fields
/// given in the text starts with them, as the type stores them.
#[test]
fn an_input_of_each_stored_type_reaches_its_reader_and_holds() {
    let lib = planted();
    for (k, (name, port)) in types().iter().enumerate() {
        let text = passed(name, k, &[]);
        let mut p = CompiledPipeline::compile(&text, &lib).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(p.inputs(), vec![("i".to_string(), name.clone())], "{name}");
        assert_eq!(p.outputs(), vec![("o".to_string(), name.clone())], "{name}");
        let empty = input::empty(port);
        assert_eq!(*output(&mut p), empty, "{name}: unset, the empty value");
        assert_eq!(p.sizeless(), [], "{name}: an empty value that is no grid is an answer");
        let stored = port.stored.unwrap();
        // What a type stating a form gives out: the canonical words put in the form by the
        // system's own function for it in the API it runs in, the knobs at their values where the
        // view requests none; a type stating none, the canonical words.
        let native = lib.system().expect("an API the system runs in").0.1.forms;
        let canonical = |w: &[u32]| {
            let mut v = (stored.download)(w, None, stored.held);
            if let Some(form) = stored.form {
                let Some(mr_core::FormCode::Native(code)) = form.in_api(native) else { panic!("{name}: no native form") };
                let knobs: Vec<f64> = form.knobs.iter().map(|k| k.1).collect();
                (form.apply)(&mut v, &knobs, code);
            }
            (stored.upload)(&v)
        };
        let (a, b) = (value(port, 0), value(port, 3));
        let element = InputElement::of(name, &[]);
        p.set_input("i", &element, a.clone()).unwrap();
        assert_eq!(*output(&mut p), canonical(&a), "{name}: set, the next run");
        let after = if port.changes.is_some() { empty } else { canonical(&a) };
        assert_eq!(*output(&mut p), after, "{name}: held, or changes received once");
        p.set_input("i", &element, b.clone()).unwrap();
        assert_eq!(*output(&mut p), canonical(&b), "{name}: set again");
        if stored.words > 1 {
            assert!(p.set_input("i", &element, vec![0; stored.words + 1]).is_err(), "{name}: not whole elements");
        }
        assert!(p.set_input("nobody", &element, a).is_err());
        if let Some(f) = stored.fields.first() {
            let given = passed(name, k, &[(f.name, 3)]);
            let mut p = CompiledPipeline::compile(&given, &lib).unwrap();
            let words = output(&mut p);
            // As the type itself stores an element holding the field alone (a type whose words
            // form one pipeline stores the canonical form of what it is given, as above).
            let kept = |x: f64| {
                let mut e = vec![0; stored.words];
                e[f.word] = f.word_of(x).unwrap();
                canonical(&e)[f.word]
            };
            assert_eq!(words[f.word], kept(3.0), "{name}: field given in the text");
            // A value already in the form is left unchanged, bit for bit.
            if stored.form.is_some() {
                let once = canonical(&value(port, 2));
                assert_eq!(canonical(&once), once, "{name}: a value in the form is kept");
            }
            p.set_input_field("i", f.name, 4.0).unwrap();
            assert_eq!(output(&mut p)[f.word], kept(4.0), "{name}: field set");
        }
    }
}

/// How often [`counted`]'s check was asked.
static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A list of numbers whose check finds a 9, and counts how often it is asked; read by a node that
/// `goes` on, cannot (`Some(false)`), or leaves the check out (`None`).
fn counted(name: &'static str, goes: Option<bool>) -> Port {
    const NINE: mr_core::DataCheck = mr_core::DataCheck::of::<Vec<u32>>("nine", |_, words| {
        ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        words.iter().position(|w| *w == 9).map(|at| format!("item {at} is 9"))
    });
    let upload = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    let stored = Stored { checks: Some(&[NINE]), ..Stored::new(1, upload, |w, _, _| Box::new(w.to_vec())) };
    let port = Port::of::<Vec<u32>>(name).modes(mr_core::asking::Modes::SYNCHRONOUS).stored(stored);
    match goes {
        Some(true) => port.goes_on(NINE, "it as it is"),
        Some(false) => port,
        None => port.leaves_out(NINE, "it passes on whatever numbers there are"),
    }
}

/// A value is held to its type's checks once as it is set, whoever many nodes read it and however
/// many runs do; each reader does what it says: one going on is a warning naming it, the input and
/// what is wrong, standing until another value is set; one saying nothing fails the pipeline; one
/// leaving the check out is told nothing, and where all do the check is never asked. An input nobody
/// set is held to nothing.
#[test]
fn a_value_is_checked_once_as_it_is_set_for_each_reader() {
    let asked = || ASKED.swap(0, std::sync::atomic::Ordering::SeqCst);
    let mut lib = mr_parts::library();
    for (name, goes) in [("goes", Some(true)), ("stops", Some(false)), ("leaves", None)] {
        lib.nodes_mut().push((name, mr_core::node_maker(move || Node {
            inputs: vec![counted("in", goes)],
            outputs: vec![counted("out", Some(false))],
            functions: vec![FnDecl {
                reads: vec![In::r#in.read(Access::AtAny)],
                writes: vec![Out::out.write(mr_core::Out::One)],
                apis: mr_parts::library().native_apis(),
                ..FnDecl::new("pass", Domain::Once)
            }],
            doc: "Passes numbers on.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(First)))
        })));
    }
    let reading = |instances: &[(&str, &str)]| {
        let edges: Vec<(String, String)> = instances.iter().map(|(n, _)| ("i.value".into(), format!("{n}.in"))).collect();
        let edges: Vec<(&str, &str)> = edges.iter().map(|(a, b)| (&**a, &**b)).collect();
        mr_testing::wired(instances, &edges, |g| {
            g.inputs.push(mr_testing::input_instance("i", &counted("", Some(false)).category_name(), &[]));
            instances.iter().for_each(|(n, _)| mr_testing::show(g, n, &format!("{n}.out")));
        })
    };
    let element = InputElement::of(&counted("", Some(false)).category_name(), &[]);
    let mut p = CompiledPipeline::compile(&reading(&[("one", "goes"), ("two", "goes")]), &lib).unwrap_or_else(|e| panic!("{e:?}"));
    p.next_stored().unwrap();
    assert_eq!((asked(), p.warned()), (0, vec![]), "unset");
    p.set_input("i", &element, vec![1, 9]).unwrap();
    // Each output is a section of its own, given its value when it is made.
    for _ in 0..4 {
        let out = p.settled_values().unwrap();
        assert_eq!((&*out[0].words, &*out[1].words), (&[1, 9][..], &[1, 9][..]));
    }
    let warned = p.warned();
    assert_eq!((asked(), warned.len()), (1, 2), "{warned:?}");
    for (instance, (at, said)) in ["one", "two"].iter().zip(&warned) {
        assert!(at == instance && [instance, "`i`", "`in`", "item 1 is 9", "it as it is"].iter().all(|w| said.contains(w)), "{said}");
    }
    // Another pipeline taken: its new reader is told of what was given before, one gone no more;
    // one refused changes nothing of it.
    let at = |p: &CompiledPipeline| p.warned().into_iter().map(|w| w.0).collect::<std::collections::BTreeSet<_>>();
    for (instances, refused) in [([("one", "goes"), ("three", "goes")], false), ([("one", "goes"), ("four", "nowhere")], true)] {
        p.take_pipeline(&reading(&instances));
        p.finish_builds();
        p.next_stored().unwrap();
        assert_eq!(p.took_pipeline().map(|t| t.is_err()), Some(refused));
        assert_eq!(at(&p), ["one", "three"].map(String::from).into(), "{instances:?}");
    }
    asked();
    p.set_input("i", &element, vec![1]).unwrap();
    p.next_stored().unwrap();
    assert_eq!((asked(), p.warned()), (1, vec![]), "set right");
    let mut p = CompiledPipeline::compile(&reading(&[("one", "goes"), ("two", "stops")]), &lib).unwrap_or_else(|e| panic!("{e:?}"));
    p.set_input("i", &element, vec![1]).unwrap();
    p.next_stored().unwrap();
    assert!(p.set_input("i", &element, vec![9]).is_err());
    for _ in 0..2 {
        let f = p.next_stored().unwrap_err();
        assert!(f.at == "two" && f.reason.starts_with("refused: ") && f.reason.contains("item 0 is 9"), "{f}");
    }
    // Left out by one, it is asked for the other alone; by both, not at all.
    asked();
    for (instances, times, warned) in [([("one", "leaves"), ("two", "goes")], 1, 1), ([("one", "leaves"), ("two", "leaves")], 0, 0)] {
        let mut p = CompiledPipeline::compile(&reading(&instances), &lib).unwrap_or_else(|e| panic!("{e:?}"));
        p.set_input("i", &element, vec![1, 9]).unwrap();
        assert_eq!(&*p.settled_values().unwrap()[0].words, [1, 9]);
        let said = p.warned();
        assert_eq!((asked(), said.len()), (times, warned), "{instances:?}: {said:?}");
        assert!(said.iter().all(|w| w.0 == "two"), "{said:?}");
    }
}

/// Passes its first input on.
struct First;

impl DynInstance for First {
    fn call(&mut self, _: usize, io: &mut Io) {
        let numbers = io.read::<Vec<u32>>(In::r#in).clone();
        io.write(Out::out, numbers);
    }
}

/// An input nothing reads is dropped; one bound to an input of another type is a type
/// mismatch; one read by an output node directly hands its value over.
#[test]
fn unread_mismatched_and_shown_inputs() {
    let lib = planted();
    let (a, b) = (&types()[0].0, &types()[1].0);
    let text = built(|s| {
        let i = s.input(a).named("i");
        s.input(b).named("unused");
        let p = s.add(Planted::Pass0).named("p");
        p.read(In::r#in, i);
        s.output(p.out(Out::out)).named("o");
    });
    let mut p = CompiledPipeline::compile(&text, &lib).unwrap();
    assert_eq!(p.inputs().len(), 1);
    assert!(p.set_input("unused", &InputElement::of(b, &[]), vec![]).is_err());
    let wrong = passed(b, 0, &[]);
    let errors = CompiledPipeline::compile(&wrong, &lib).err().expect("a mismatch compiled");
    assert_eq!(errors, [(Why::TypeMismatch, "i.value -> p.in")]);
    let shown = |ty: &str| {
        built(|s| {
            s.output(s.input(ty).named("i")).named("o");
        })
    };
    let mut p = CompiledPipeline::compile(&shown(a), &lib).unwrap();
    // A pipeline output asks every part its type states, so the value holds them all.
    let port = types()[0].1.holding(mr_core::PartBits::MAX);
    let words = value(&port, 1);
    let element = InputElement::of(a, &port.parts.map_or(vec![], |p| p.names(mr_core::PartBits::MAX)));
    p.set_input("i", &element, words.clone()).unwrap();
    let stored = port.stored.unwrap();
    assert_eq!(*output(&mut p), (stored.upload)(&(stored.download)(&words, None, stored.held)));
    let unknown = shown("NoSuchType");
    let errors = CompiledPipeline::compile(&unknown, &lib).err().expect("an unknown type compiled");
    assert_eq!(errors, [(Why::Unknown, "i")]);
}

/// The input of `g` (it has one) and the words of its value with its type's first field set
/// to `v`, as the pipeline would give it.
fn moved(g: &BuiltPipeline, lib: &Library, v: f64) -> InputValue {
    let i = g.inputs.iter().find(|i| i.name == "view").expect("an input `view`");
    let port = input::stored_type(lib, &i.ty).unwrap();
    let f = port.stored.unwrap().fields[0];
    (i.name.clone(), InputElement::of(&i.ty, &[]), input::with_fields(&port, None, &[(f.name.to_string(), v)]).unwrap().unwrap())
}

/// The spine's pose given through its input by the caller equals the same pose given in the
/// pipeline, run by run; setting it builds nothing (fused code built before the first
/// run) and the next run moves.
#[test]
fn a_pose_set_by_the_caller_equals_one_given_in_the_pipeline() {
    let lib = mr_parts::library();
    let wait = Options::default();
    let g = pipeline_fed("spine");
    let (name, element, words) = moved(&g, &lib, 3.0);
    let mut text = g.clone();
    let f = input::stored_type(&lib, &g.inputs[0].ty).unwrap().stored.unwrap().fields[0];
    text.inputs[0].fields.push((f.name.into(), 3.0));
    let mut given = mr_testing::fed(CompiledPipeline::compile_with(&text, &lib, wait).unwrap());
    let mut set = mr_testing::fed(CompiledPipeline::compile_with(&g, &lib, wait).unwrap());
    let before = set.builds().len();
    let unmoved = run_at(&mut set, SCREEN).unwrap();
    set.set_input(&name, &element, words.clone()).unwrap();
    for k in 0..3 {
        let (a, b) = (run_at(&mut given, SCREEN).unwrap(), run_at(&mut set, SCREEN).unwrap());
        assert_eq!(a, b, "run {k}");
        assert_ne!(b, unmoved, "run {k}: the pose did not move");
        set.set_input(&name, &element, words.clone()).unwrap();
    }
    assert_eq!(set.builds().len(), before, "setting an input built something");
}

/// Serves the renderer named as a worker, when this test binary is run again as one.
#[test]
fn child() {
    if env::var(CHILD).is_err() || !worker::asked_to_serve() {
        return;
    }
    worker::serve(|name| {
        CompiledPipeline::compile(&pipeline_fed(name), &mr_parts::library()).map_err(|e| format!("{e:?}"))
    })
    .unwrap();
}

/// An input set on a renderer in a worker process (its value crossing in its stored form) and
/// on one on a thread: equal runs, and the value shows.
#[test]
fn an_input_set_in_a_worker_equals_one_set_on_a_thread() {
    let lib = mr_parts::library();
    let g = pipeline_fed("spine");
    let (name, element, words) = moved(&g, &lib, 3.0);
    let source = g.clone();
    let thread = RendererThread::start("thread", move || {
        CompiledPipeline::compile(&source, &mr_parts::library()).map_err(|e| format!("{e:?}"))
    });
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", mr_testing::test_name(module_path!(), "child").as_str(), "--nocapture", "--test-threads=1"]).env(CHILD, "1").stdout(Stdio::null());
    let process = Worker::start("process", command, "spine");
    let inputs: Vec<(String, String)> = mr_parts::inputs_of(&g);
    // The worlds fed to each, alike.
    let (mut fed_thread, mut fed_process) = (mr_testing::feeder(&inputs), mr_testing::feeder(&inputs));
    let mut size = mr_parts::sized(&g, SCREEN).unwrap();
    size.extend(fed_thread.values(&[]));
    let unmoved = thread.shoot_with(vec![], size.clone(), true).wait().unwrap().outputs.unwrap();
    fed_process.values(&[]);
    let _ = process.shoot_with(vec![], size, true).wait().unwrap();
    for k in 0..3 {
        let mut inputs = if k == 0 { vec![(name.clone(), element.clone(), words.clone())] } else { vec![] };
        inputs.extend(fed_thread.values(&[]));
        assert_eq!(inputs.last(), fed_process.values(&[]).last());
        let a = thread.shoot_with(vec![], inputs.clone(), true).wait().unwrap();
        let b = process.shoot_with(vec![], inputs, true).wait().unwrap();
        assert!(a.refused.is_empty() && b.refused.is_empty(), "{:?} {:?}", a.refused, b.refused);
        let (a, b) = (a.outputs.unwrap(), b.outputs.unwrap());
        assert_eq!(a, b, "run {k}");
        assert_ne!(a, unmoved, "run {k}: the pose did not move");
    }
    let refused = thread.shoot_with(vec![], vec![("nobody".into(), element, vec![])], false).wait().unwrap();
    assert_eq!(refused.refused.len(), 1);
}

/// Two cameras' data of different output sizes feed two outputs in one pipeline: each output is a
/// grid of its own camera's size and the same pixels as the spine at that size.
#[test]
fn two_cameras_of_two_sizes_feed_two_outputs() {
    let lib = mr_parts::library();
    let spine = pipeline_fed("plain");
    let two = built(|s| {
        let view = |name: &str, w: i32, h: i32| {
            s.input("camera data").named(name).field("w", w).field("h", h).field("lighting", 1)
        };
        let (big, small) = (view("big", 40, 30), view("small", 16, 8));
        let world = s.input("world").named("world");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        store.changes(world);
        walk.volume(store.volume);
        for (size, view) in [("big", big), ("small", small)] {
            let cam = s.add(ViewCamera::PinholeCamera).named(&format!("cam_{size}"));
            let prim = s.add(QueryHits::Primary).named(&format!("prim_{size}"));
            let shade = s.add(Shading::FaceShade).named(&format!("shade_{size}"));
            cam.view(view);
            prim.camera(cam.camera);
            prim.query(walk.query);
            shade.hits(prim.hits);
            prim.view(view);
            shade.view(view);
            shade.materials(world);
            shade.lights(world);
            shade.sky(world);
            s.output(shade.colour).named(&format!("{size}_image"));
        }
    });
    let mut p = mr_testing::fed(CompiledPipeline::compile(&two, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    for fused in p.edges().iter().filter(|e| e.edge.contains(".hits")) {
        assert_eq!(fused.how, mr_core::EdgeHow::Fused, "{fused}");
    }
    for _ in 0..2 {
        let out = p.run_once().unwrap();
        for (name, [w, h]) in [("big_image", [40, 30]), ("small_image", [16, 8])] {
            let o = out.iter().find(|o| o.name == name).unwrap();
            assert_eq!(o.extent, Some([w, h]), "{name}");
            assert_eq!(o.words.len(), (w * h * 3) as usize, "{name}");
            let mut alone = mr_testing::fed(CompiledPipeline::compile(&spine, &lib).unwrap());
            mr_parts::set_size(&mut alone, [w, h]).unwrap();
            alone.run_once().unwrap();
            let theirs = alone.run_once().unwrap().into_iter().find(|o| o.name == "image").unwrap();
            assert_eq!(o.words, theirs.words, "{name}: the spine's pixels at {w}x{h}");
        }
    }
}

/// A PPM image (P6, 8-bit) kept in `tests/fixtures/`: width, height, pixels.
fn kept(name: &str) -> (u32, u32, Vec<[u8; 3]>) {
    let bytes = std::fs::read(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut fields = vec![];
    let mut at = 0;
    while fields.len() < 4 {
        while bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        fields.push(String::from_utf8(bytes[start..at].to_vec()).unwrap());
    }
    assert_eq!((fields[0].as_str(), fields[3].as_str()), ("P6", "255"), "{name}");
    let pixels = bytes[at + 1..].as_chunks::<3>().0.to_vec();
    (fields[1].parse().unwrap(), fields[2].parse().unwrap(), pixels)
}

/// The world given through spine's input by the pipeline's code (the test world, 24 edits a
/// run after the first) equals the world the pipeline's own world node made before the world
/// became an input: four runs at 64x40, pixel for pixel the runs kept from then
/// (`tests/fixtures/world/`); the edits change the image.
#[test]
fn a_world_given_through_the_input_equals_the_node_it_replaced() {
    let mut p = mr_testing::fed(CompiledPipeline::compile(&pipeline_fed("plain"), &mr_parts::library()).unwrap());
    p.feeder.set("world", "edits", 24.0).unwrap();
    let mut images = vec![];
    for k in 0..4 {
        let image = run_at(&mut p, [64, 40]).unwrap().remove(0).1;
        let (w, h, rgb) = kept(&format!("world/spine-edits-{k}.ppm"));
        assert_eq!((image.w, image.h), (w, h), "run {k}");
        assert!(image.rgb == rgb, "run {k}: {} of the pixels kept", image.matching(&Image { w, h, rgb: rgb.clone() }));
        images.push(image);
    }
    assert!(images[0].rgb != images[3].rgb, "the edits left the image as it was");
}

/// The view's height in cells is said with the view, as its field of view is: it changes what a
/// camera of parallel rays shows, a camera of a field of view does not read it, and it stays
/// when the camera of the pipeline holding it is exchanged.
#[test]
fn the_view_s_height_is_said_with_the_view_whatever_camera_reads_it() {
    let lib = mr_parts::library();
    let shot = |g: &BuiltPipeline| {
        let mut p = mr_testing::fed(CompiledPipeline::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}")));
        run_at(&mut p, [64, 40]).unwrap().remove(0).1
    };
    let with = |node: &str, height: Option<f64>| {
        let mut g = pipeline_fed("spine");
        let view = g.inputs.iter_mut().find(|i| i.name == "view").expect("a view");
        view.fields.extend(height.map(|h| ("height".into(), h)));
        g.instances.iter_mut().find(|n| n.id == "cam").expect("a camera").node = node.into();
        g
    };
    let mut swapped = with("pinhole_camera", Some(8.0));
    assert!(shot(&swapped) == shot(&with("pinhole_camera", None)), "a pinhole camera reads the height");
    swapped.instances.iter_mut().find(|n| n.id == "cam").expect("a camera").node = "orthographic_camera".into();
    let near = shot(&swapped);
    assert!(near == shot(&with("orthographic_camera", Some(8.0))), "the height was lost with the camera");
    let unsaid = shot(&with("orthographic_camera", None));
    assert!(near != unsaid, "the height changes nothing");
    assert!(unsaid == shot(&with("orthographic_camera", Some(32.0))), "unsaid, the view is 32 cells high");
}

/// The camera data's size changed between runs: each run is a grid of the size it was
/// given and the same pixels as a pipeline given that size from its first run.
#[test]
fn the_size_changes_between_runs() {
    let lib = mr_parts::library();
    let mut p = mr_testing::fed(CompiledPipeline::compile(&pipeline_fed("spine"), &lib).unwrap());
    for s in [[40, 30], [16, 8], [16, 8], [40, 30], [7, 5]] {
        let got = run_at(&mut p, s).unwrap().remove(0).1;
        assert_eq!([got.w, got.h], s);
        let mut fresh = mr_testing::fed(CompiledPipeline::compile(&pipeline_fed("spine"), &lib).unwrap());
        assert!(run_at(&mut fresh, s).unwrap().remove(0).1 == got, "at {s:?}");
    }
}

/// How the world ideally looks enters through input nodes the pipeline feeds from the world (the
/// test world: its colours, sky and side lights). A material's colour and the sky changed there
/// change the run, on the CPU and on the GPU alike.
#[test]
fn the_look_the_world_feeds_shades_the_run() {
    let lib = mr_parts::library();
    let s = [64, 40];
    let (colours, sky) = ("world.materials.colours", "world.lighting.sky");
    let changed: &[(&str, &str, f64)] = &[(colours, "r", 0.0), (colours, "b", 1.0), (sky, "r", 1.0), (sky, "yp", 0.5)];
    let shot = |name: &str, set: &[(&str, &str, f64)]| {
        let made = mr_testing::compiled(&pipeline_fed(name), &lib, Options::default())?;
        let mut p = mr_testing::fed(made.unwrap());
        mr_parts::set_size(&mut p, s).unwrap();
        // What the world gives is set as a run begins: its fields are set over it after that.
        p.run_once().unwrap();
        for (input, field, v) in set {
            p.compiled.set_input_field(input, field, *v).unwrap();
        }
        Some(mr_parts::images(&p.compiled.next_values().unwrap(), Some(s)).remove(0).1)
    };
    let [plain, other] = [&[][..], changed].map(|set| shot("spine", set).expect("on the CPU"));
    assert!(plain.rgb != other.rgb, "the changed look left the run as it was");
    for (what, set, want) in [("as fed", &[][..], &plain), ("with the look changed", changed, &other)] {
        let Some(got) = shot("spine walk.place=gpu prim.place=gpu shade.place=gpu", set) else {
            return eprintln!("SKIPPED on the GPU: none can be opened here");
        };
        assert!(got == *want, "on the GPU {what}: {} of the CPU's pixels", got.matching(want));
    }
}

/// A world that offers no look leaves nothing to feed a shading node's inputs of it: the spine
/// without those input nodes is refused, saying which inputs its shading and who says it a surface's
/// colour lack.
#[test]
fn a_pipeline_without_the_look_cannot_shade() {
    let mut g = pipeline_fed("spine");
    g.edges.retain(|e| e.from.instance != "world" || !["shade", "surface"].contains(&e.to.instance.as_str()));
    let err = CompiledPipeline::compile(&g, &mr_parts::library()).err().expect("refused");
    let missing = |instance: &str, input: &str| err.iter().any(|e| *e == (Why::MissingInput, instance) && e.reason.contains(&format!("`{input}`")));
    assert!(missing("surface", "materials") && missing("shade", "sky"), "{err:?}");
}

/// One output named with several sinks goes to every one, by the pipeline run: here a words file
/// and an image file. Nowhere beside another sink is refused, naming the output.
#[test]
fn an_output_goes_to_every_sink_named() {
    let dir = mr_testing::Scratch::new("boundary-several");
    let bin = mr_testing::binary().expect("the binary multirenderer beside the test");
    let run = |to: &[String]| {
        let mut c = Command::new(&bin);
        c.args(["run", "spine", "64x40", "view.media=0"]).arg(dir.join("bin")).args(to).arg(format!("world={}", mr_testing::tests_world())).env_remove("LD_LIBRARY_PATH");
        c.output().unwrap()
    };
    let (words, image) = (dir.join("a.words"), dir.join("a.ppm"));
    let to = |p: &std::path::Path| format!("image=file:{}", p.display());
    let ran = run(&[to(&words), to(&image)]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert!(words.exists() && image.exists(), "words {}, image {}", words.exists(), image.exists());
    let ran = run(&[to(&words), "image=none".into()]);
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(!ran.status.success() && said.contains("`image`"), "{said}");
}

/// An input whose empty value states a grid of nothing, never given a size, gives an empty picture
/// as before, and that is said once, naming the input and the fields setting the size, whatever
/// else of it was given; a size given, though of nothing, by the caller or in the pipeline, says
/// nothing.
#[test]
fn an_output_empty_for_an_input_never_given_a_size_says_so_once() {
    let lib = mr_parts::library();
    let mut g = pipeline_fed("spine");
    let (name, d) = mr_parts::dimensioned(&mr_parts::inputs_of(&g)).remove(0);
    let [w, h] = d.fields;
    let at = g.inputs.iter().position(|i| i.name == name).unwrap();
    g.inputs[at].fields.retain(|f| !d.fields.contains(&f.0.as_str()));
    let element = InputElement::of(&g.inputs[at].ty, &[]);
    let fed = |g: &BuiltPipeline| mr_testing::fed(CompiledPipeline::compile(g, &lib).unwrap());
    let run_at = |p: &mut mr_parts::feed::Fed| {
        let o = p.run_once().unwrap().remove(0);
        (o.extent, o.words.len())
    };
    let mut p = fed(&g);
    p.set_input_field(&name, "x", 1.0).unwrap();
    assert_eq!(p.sizeless(), [], "before a run");
    for _ in 0..3 {
        assert_eq!(run_at(&mut p), (Some([0, 0]), 0));
        let said = p.sizeless();
        assert_eq!(said.len(), 1, "{said:?}");
        for named in [format!("input node `{name}`"), format!("`{w}` and `{h}` of `{name}`")] {
            assert!(said[0].0 == name && said[0].1.contains(&named), "{said:?}");
        }
    }
    mr_parts::set_size(&mut p, SCREEN).unwrap();
    assert_eq!(run_at(&mut p).0, Some(SCREEN));
    // Given a size of nothing: by a field, whole, or in the pipeline.
    let mut by_field = fed(&g);
    by_field.set_input_field(&name, w, 0.0).unwrap();
    let mut whole = fed(&g);
    let words = input::empty(&input::stored_type(&lib, &g.inputs[at].ty).unwrap());
    whole.set_input(&name, &element, words).unwrap();
    let mut stated = g.clone();
    stated.inputs[at].fields.push((h.into(), 0.0));
    for (how, mut p) in [("a field", by_field), ("whole", whole), ("the pipeline", fed(&stated))] {
        assert_eq!(run_at(&mut p), (Some([0, 0]), 0), "{how}");
        assert_eq!(p.sizeless(), [], "{how}");
    }
}

/// The same renderer, unchanged, run with its output connected to nothing, to a words file,
/// to an image file and (where a display exists) to a window: by the pipeline here through
/// `sink`, and by `multirenderer run` with `OUTPUT=SINK` arguments (the renderer in a worker
/// process, the caller connecting the sink). The words handed over are the pipeline's words
/// each time; a window, which shows them, is given them by the same worker.
#[test]
fn the_same_pipeline_runs_headless_to_a_file_and_to_a_window() {
    use mr_parts::sink::{self, Sink};
    let lib = mr_parts::library();
    let path = "spine";
    let g = mr_testing::pipeline_fed(path);
    let size = [64, 40];
    let run = || {
        let mut p = mr_testing::fed(CompiledPipeline::compile(&g, &lib).unwrap());
        mr_parts::set_size(&mut p, size).unwrap();
        p.run_once().unwrap()
    };
    let headless = run().remove(0);
    let dir = mr_testing::Scratch::new("boundary-sinks");
    let named = [(headless.name.clone(), headless.ty.clone())];
    let words_file = dir.join("image.words");
    let image_file = dir.join("image.ppm");

    // Through `sink`: nothing, a words file, an image file.
    for (given, display) in [(Sink::Nowhere, true), (Sink::File(words_file.clone()), true), (Sink::File(image_file.clone()), false)] {
        let to = sink::connect(&named, &[(headless.name.clone(), given.clone())], display, &dir, false).unwrap();
        assert_eq!(to[0].1, vec![given.clone()]);
        let o = run().remove(0);
        assert_eq!(o.words, headless.words, "{given:?}");
        assert_eq!(sink::deliver(&o, &to[0].1[0], None).unwrap(), match &given { Sink::File(p) => Some(p.clone()), _ => None });
    }
    assert_eq!(sink::words_of(&std::fs::read(&words_file).unwrap()), *headless.words, "the words file");
    let image = mr_parts::show(&headless, None).unwrap();
    let mut ppm = format!("P6\n{} {}\n255\n", image.w, image.h).into_bytes();
    ppm.extend(image.rgb.iter().flatten());
    assert!(std::fs::read(&image_file).unwrap() == ppm, "the image file");
    // Defaults: the first display when there is one, else a file; a window refused without one.
    let default = |display| sink::connect(&named, &[], display, &dir, false).unwrap()[0].1.clone();
    assert_eq!((default(true), default(false)), (vec![Sink::Window], vec![Sink::File(dir.join(format!("{}.ppm", headless.name)))]));
    // Several, each once, in the order named; nowhere stands alone.
    let several = |to: &[Sink]| sink::connect(&named, &to.iter().map(|s| (headless.name.clone(), s.clone())).collect::<Vec<_>>(), true, &dir, false);
    let file = Sink::File(words_file.clone());
    assert_eq!(several(&[Sink::Window, file.clone(), Sink::Window]).unwrap()[0].1, [Sink::Window, file.clone()]);
    assert!(several(&[file, Sink::Nowhere]).is_err());
    assert!(sink::connect(&named, &[(headless.name.clone(), Sink::Window)], false, &dir, false).is_err());
    assert!(sink::connect(&named, &[("nobody".into(), Sink::Nowhere)], true, &dir, false).is_err());
    // The window's renderer on a thread gives the same words.
    let source = g.clone();
    let thread = RendererThread::start("window", move || CompiledPipeline::compile(&source, &mr_parts::library()).map_err(|e| format!("{e:?}")));
    let mut inputs = mr_parts::sized(&g, size).unwrap();
    inputs.extend(mr_testing::feeder(&mr_parts::inputs_of(&g)).values(&[]));
    let shot = thread.shoot_with(vec![], inputs, true).wait().unwrap().outputs.unwrap();
    assert_eq!(shot[0].words, headless.words, "the window's renderer");

    // By the binary, the renderer as it is.
    let Some(bin) = mr_testing::binary() else {
        panic!("the binary multirenderer is not beside the test (`cargo test --workspace` builds it)");
    };
    let out = |connection: &str, display: bool| {
        let mut c = Command::new(&bin);
        // Its own libraries, found beside it, not those cargo points this test at.
        c.args(["run", path, "64x40", "view.media=0"]).arg(dir.join("bin")).arg(connection).arg(format!("world={}", mr_testing::tests_world())).env("MR_FLY_SECONDS", "1.5").env_remove("LD_LIBRARY_PATH");
        if !display {
            c.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
        }
        let ended = c.output().unwrap();
        let (said, printed) = (String::from_utf8_lossy(&ended.stderr), String::from_utf8_lossy(&ended.stdout));
        assert!(ended.status.success(), "{connection}: {}\nstderr: {said}\nstdout: {printed}", ended.status);
        ended
    };
    let _ = std::fs::remove_dir_all(dir.join("bin"));
    out("image=none", true);
    assert!(!dir.join("bin").exists(), "connected to nothing, yet written");
    let to_words = format!("image=file:{}", dir.join("bin/image.words").display());
    out(&to_words, true);
    assert_eq!(sink::words_of(&std::fs::read(dir.join("bin/image.words")).unwrap()), *headless.words, "the binary's words file");
    // Unconnected and no display: the image file, as the pipeline here writes it. Where a display is
    // there whatever the environment says, the default is a window: the file is named.
    let always = cfg!(any(windows, target_os = "macos"));
    let to_image = format!("image=file:{}", dir.join("bin/image.ppm").display());
    out(if always { &to_image } else { "--option=fuse=off" }, false);
    assert!(std::fs::read(dir.join("bin/image.ppm")).unwrap() == ppm, "the binary's image file");
    // A window is drawn on an adapter: told by a pipeline whose nodes run on one.
    let gpu = mr_testing::pipeline_fed("plain walk.place=gpu prim.place=gpu shade.place=gpu");
    let adapter = mr_testing::compiled(&gpu, &lib, Default::default()).is_some();
    if !adapter {
        eprintln!("SKIPPED: no GPU adapter draws a window: the window connection left out, 1 of the sinks");
    } else if sink::display() {
        let window = out("image=window", true);
        let said = String::from_utf8_lossy(&window.stderr);
        let presented: u64 = said.lines().find_map(|l| l.split(" frames presented").next().filter(|_| l.contains("frames presented"))?.parse().ok()).unwrap_or(0);
        assert!(presented > 0, "no frame presented in the window: {said}");
    } else {
        eprintln!("no display: the window connection not run");
    }
}
