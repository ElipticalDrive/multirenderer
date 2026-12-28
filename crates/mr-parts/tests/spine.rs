//! The spine (camera and world, one voxel storage, a walk, primary rays, shading) and the world's
//! faces scattered into the screen, each held to itself: what the compiler does to a pipeline
//! (placements on devices, node instances split across devices, APIs chosen, one-unit units, live
//! knobs, fusion) leaves its picture what the same pipeline gives unfused on the host ([`plain`]),
//! word for word, their nodes being exact. Nodes themselves are checked against their
//! types' references by the node checks (`tests/nodes.rs`), and each edge type for
//! each way it can travel by `tests/joints.rs`.
use mr_testing::drawn::{Rng, seed};
use mr_testing::{unfed, edge_between, run_at, pipeline, rays, shown, twice, unopened, walk};

use mr_parts::image::Image;
use mr_core::{BuiltPipeline, Library, Options, CompiledPipeline, UnitSpec, Why, Invalid};

const SCREEN: [u32; 2] = [160, 100];

/// The spine's nodes and edges as the pipeline's shape gives them: the node its output shows
/// (shading), the one feeding it (the rays), the feeder of the rays that is itself fed by a
/// node (the walk), the feeder of the rays that nothing feeds (the camera).
struct Spine {
    cam: String,
    walk: String,
    prim: String,
    shade: String,
    /// The rays' hits as the rays end it and as the shading does.
    hits_out: String,
    hits_in: String,
    /// The camera's edge into the rays, at the rays' end.
    camera_in: String,
}

impl Spine {
    fn of(g: &BuiltPipeline) -> Spine {
        let (shade, prim, walk, cam) = (shown(g), rays(g), walk(g), unfed(g));
        let hits = edge_between(g, &prim.id, &shade.id);
        Spine {
            cam: cam.id.clone(),
            walk: walk.id.clone(),
            prim: prim.id.clone(),
            shade: shade.id.clone(),
            hits_out: hits.from.to_string(),
            hits_in: hits.to.to_string(),
            camera_in: edge_between(g, &cam.id, &prim.id).to.to_string(),
        }
    }
}

/// Two runs of `g`'s image output (the world arrives on the first, nothing changes on the
/// second).
fn runs(g: &BuiltPipeline) -> Vec<Image> {
    runs_with(g, Options::default())
}

fn runs_with(g: &BuiltPipeline, options: Options) -> Vec<Image> {
    runs_in(&mr_parts::library(), g, options)
}

fn runs_in(lib: &Library, g: &BuiltPipeline, options: Options) -> Vec<Image> {
    let mut p = CompiledPipeline::compile_with(g, lib, options).map(mr_testing::running).unwrap_or_else(|e| panic!("{e:?}"));
    (0..2)
        .map(|_| {
            run_at(&mut p, SCREEN).unwrap()
                .into_iter()
                .find(|(n, _)| n == "image")
                .unwrap()
                .1
        })
        .collect()
}

/// The spine's views: the default camera and a low one looking across the floor.
fn views(g: &BuiltPipeline) -> Vec<BuiltPipeline> {
    let mut low = g.clone();
    let view = low.inputs.iter_mut().find(|i| i.name == "view").unwrap();
    view.fields.extend([
        ("x".into(), 30.0),
        ("y".into(), 2.5),
        ("z".into(), -6.0),
        ("ty".into(), 6.0),
    ]);
    vec![g.clone(), low]
}

/// `g` with every node on the default unit, its API the one the compiler takes.
fn plain(g: &BuiltPipeline) -> BuiltPipeline {
    let mut g = g.clone();
    g.topology = Default::default();
    for n in &mut g.instances {
        (n.unit, n.api, n.on) = (None, None, vec![]);
    }
    g
}

fn no_fusion() -> Options {
    Options { fuse: false, ..Options::default() }
}

fn assert_matches(g: &BuiltPipeline, what: &str) {
    assert_matches_in(&mr_parts::library(), g, what);
}

/// `g` gives, in each view and run, what it gives [`plain`] and unfused; one with a node having
/// no code for the host ([`lacking`]), what it gives unfused where it is.
fn assert_matches_in(lib: &Library, g: &BuiltPipeline, what: &str) {
    let mut held = plain(g);
    if let Err(errs) = CompiledPipeline::compile_with(&held, lib, no_fusion()) {
        assert!(errs.iter().all(lacking), "{what}, on the host: {errs:?}");
        held = g.clone();
    }
    for (v, (view, held)) in views(g).iter().zip(views(&held)).enumerate() {
        let held = runs_in(lib, &held, no_fusion());
        for (f, image) in runs_in(lib, view, Options::default()).iter().enumerate() {
            let share = image.matching(&held[f]);
            assert_eq!(share, 1.0, "{what}, view {v}, run {f}: {:.3} % of pixels equal", 100.0 * share);
        }
    }
}

/// Whether `g` compiles in `lib`; where it does not for want of a device only, `false`, said
/// as skipped.
fn opens(g: &BuiltPipeline, lib: &Library) -> bool {
    let Err(e) = CompiledPipeline::compile(g, lib).map(mr_testing::running) else { return true };
    assert!(unopened(&e), "{e:?}");
    eprintln!("SKIPPED: {e:?}");
    false
}

/// The plain pipeline, every node in a unit `gpu` of the device `gpu`.
fn all_on_the_gpu() -> BuiltPipeline {
    let mut g = pipeline("plain");
    mr_testing::all_on_gpu(&mut g);
    g
}

/// The world's faces scattered into the screen, the nearest winning per pixel (on the host, by
/// compute on the GPU and by the hardware rasteriser), are the same fused as the rules decide and
/// with fusion off. The two on `gpu` are skipped where it cannot be opened.
#[test]
fn scattered_faces_are_the_same_fused_or_not() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    for name in ["faces.rs", "faces raster.place=gpu shade.place=gpu", "faces raster=hardware_face_raster raster.place=gpu shade.place=gpu"] {
        let g = pipeline(name);
        if !opens(&g, &mr_parts::library()) {
            return;
        }
        for (v, view) in views(&g).iter().enumerate() {
            for (f, (a, b)) in runs(view).iter().zip(&runs_with(view, no_fusion())).enumerate() {
                assert_eq!(a.matching(b), 1.0, "{name}, view {v}, run {f}");
            }
        }
    }
}

/// The pieces placements are made of are tested, not every placement: a placement is right where
/// each of its node instances is right on its device and each edge crossing between devices is
/// right. Each node on each device its code offers is held to its type's reference by the
/// node checks (`tests/nodes.rs`, at every placement), each edge type crossing between devices
/// (or engines) each way by `tests/joints.rs`; here a fixed number is drawn per run ([`DRAWN`],
/// from [`seed`]: `MR_DRAW_SEED` draws them again), so the work never grows with the product of
/// node instances, nodes and places.
const DRAWN: usize = 12;

/// The node of `g` with the most alternatives ([`alternatives`]; the first among equals), so
/// that each of them in its place tries the most.
fn most_varied(made: &mr_core::meta::Made, g: &BuiltPipeline) -> usize {
    (0..g.instances.len()).rev().max_by_key(|&i| alternatives(made, &g.instances[i].node).len()).expect("a node instance")
}

/// The nodes that may stand in the place of node `c`, which a node instance of a shipped pipeline
/// is, and give its answer: those of its node type doing its job
/// ([`mr_core::meta::job`]; another job, such as a camera of another projection, gives
/// another answer by design), but for a generator, whose values answer nothing. `c`
/// among them.
fn alternatives(made: &mr_core::meta::Made, c: &str) -> Vec<&'static str> {
    let p = made.part(c).unwrap_or_else(|| panic!("`{c}` in the library"));
    let ty = p.ty.unwrap_or_else(|| panic!("`{c}` has a node type"));
    let own = mr_core::meta::job(made, &p.node);
    made.of_type(made.types[ty].0)
        .filter(|q| q.meaning != Some(mr_core::Meaning::Generator) && mr_core::meta::job(made, &q.node) == own)
        .map(|q| q.name)
        .collect()
}

/// Only nodes doing the slot's job stand in its place: a planted node of the camera's
/// node type naming a reference of another projection is of its type but not among the alternatives
/// of the camera of faces, and one naming the camera's own reference is.
#[test]
fn alternatives_do_the_slot_s_job() {
    let mut lib = mr_parts::library();
    let cam = pipeline("faces.rs").instances.iter().find(|n| n.id == "cam").expect("a camera node instance").node.clone();
    let base = lib.node(&cam).expect("the camera");
    let named = base.tested.expect("a technique");
    let truth = mr_core::Node { meta: &[("is", "reference"), ("projection", "panoramic")], ..lib.node(named).expect("listed") };
    lib.nodes_mut().push(("planted_panoramic", mr_core::node_maker(move || truth.clone())));
    for (name, tested) in [("planted_other", "planted_panoramic"), ("planted_same", named)] {
        let c = mr_core::Node { tested: Some(tested), ..base.clone() };
        lib.nodes_mut().push((name, mr_core::node_maker(move || c.clone())));
    }
    let made = lib.made();
    let ty = made.type_name(made.part(&cam).expect("listed")).expect("typed");
    assert!(made.of_type(ty).any(|p| p.name == "planted_other"), "the planted node is of the camera's type");
    let alt = alternatives(&made, &cam);
    assert!(alt.contains(&"planted_same") && alt.contains(&cam.as_str()), "{alt:?}");
    assert!(!alt.contains(&"planted_other"), "{alt:?}");
}

/// Each pipeline of `tried` (what it is, the pipeline) compiled with `lib` and, where valid, held
/// to itself ([`assert_matches_in`]), at once on all cores; an invalid one may only be refused for
/// reasons
/// `allowed` admits, or for a device not reached here. Whether each was valid.
fn valid_matching(lib: &Library, tried: &[(String, BuiltPipeline)], allowed: fn(&Invalid) -> bool) -> Vec<bool> {
    mr_core::scoring::each_at_once(tried, |(what, g)| match CompiledPipeline::compile(g, lib).map(mr_testing::running) {
        Ok(_) => {
            assert_matches_in(lib, g, what);
            true
        }
        Err(errs) => {
            if !unopened(&errs) {
                for e in errs {
                    assert!(allowed(&e), "{what}: {e}");
                }
            }
            false
        }
    })
}

/// Refused for want of code for a back end, a stored form to cross, or code to rebuild state.
fn lacking(e: &Invalid) -> bool {
    e.why == Why::Unfit
}

/// Each node instance of `g`, its node and where it is: unit, devices and API.
fn placed(g: &BuiltPipeline) -> String {
    let at: Vec<String> = g
        .instances
        .iter()
        .map(|n| format!("{} ({}) in {:?} on {:?} at {:?}", n.id, n.node, n.unit, n.on, n.api))
        .collect();
    format!("{at:?}")
}

/// The spine and the faces pipeline with a unit `gpu` on the device `gpu`; `None` (said as
/// skipped) where that device cannot be opened.
fn with_gpu_unit() -> Option<Vec<(&'static str, BuiltPipeline)>> {
    if !opens(&pipeline("spine walk.place=gpu prim.place=gpu shade.place=gpu"), &mr_parts::library()) {
        return None;
    }
    Some(
        ["spine", "faces.rs"]
            .into_iter()
            .map(|name| {
                let mut g = pipeline(name);
                g.topology.units.push(UnitSpec::on("gpu", &["gpu"]));
                (name, g)
            })
            .collect(),
    )
}

/// [`DRAWN`] placements of each of the spine and the faces pipeline drawn from [`seed`]: its node
/// of the most alternatives ([`most_varied`]) given one of them, each node in the default unit or
/// the unit on `gpu`. Each valid one gives what it gives on the host; an invalid one may only lack code or a
/// stored form. Skipped where `gpu` cannot be opened.
#[test]
fn drawn_placements_give_what_the_host_does() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let Some(pipelines) = with_gpu_unit() else { return };
    let lib = mr_parts::library();
    let made = lib.made();
    let s = seed();
    let mut rng = Rng(s);
    let mut tried = vec![];
    for (name, base) in &pipelines {
        for k in 0..DRAWN {
            let mut g = base.clone();
            let at = most_varied(&made, &g);
            let alt = alternatives(&made, &g.instances[at].node);
            g.instances[at].node = alt[rng.below(alt.len())].to_string();
            for n in &mut g.instances {
                n.unit = rng.heads().then(|| "gpu".into());
            }
            tried.push((format!("{name}, draw {k} of seed {s}: {}", placed(&g)), g));
        }
    }
    let valid = valid_matching(&lib, &tried, lacking).iter().filter(|v| **v).count();
    eprintln!("{} placements drawn from seed {s}, {valid} valid and matching", tried.len());
}

/// Nodes split across both devices of a unit of two (each device running a share of the cells),
/// every other node on one of them: each node split alone, the rest on either device, once; and
/// [`DRAWN`] more drawn from [`seed`] (the storage of its own subtype, each node split or on
/// either device). Each valid pipeline gives what it gives on the host; an invalid one may only be
/// split where its work is not per pixel, lack code or a stored form, or ask for what is not run
/// yet; at least four are valid. Skipped where `gpu` cannot be opened.
#[test]
fn nodes_split_across_devices_give_what_the_host_does() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    if !opens(&pipeline("spine walk.place=gpu prim.place=gpu shade.place=gpu"), &lib) {
        return;
    }
    let mut spine = pipeline("spine");
    spine.topology.units.push(UnitSpec::on("both", &["cpu", "gpu"]));
    let n = spine.instances.len();
    let made = lib.made();
    let store = most_varied(&made, &spine);
    let stores = alternatives(&made, &spine.instances[store].node);
    let split = |base: &BuiltPipeline, split: &[bool], rest: &[&str]| {
        let mut g = base.clone();
        for (i, instance) in g.instances.iter_mut().enumerate() {
            instance.unit = Some("both".into());
            instance.on = if split[i] { vec!["cpu".into(), "gpu".into()] } else { vec![rest[i].into()] };
        }
        let at: Vec<String> = g.instances.iter().map(|n| format!("{} ({}) on {:?}", n.id, n.node, n.on)).collect();
        (at, g)
    };
    let mut tried = vec![];
    for i in 0..n {
        for rest in ["cpu", "gpu"] {
            let (at, g) = split(&spine, &(0..n).map(|j| j == i).collect::<Vec<_>>(), &[rest; 32][..n]);
            tried.push((format!("one split: {at:?}"), g));
        }
    }
    let s = seed();
    let mut rng = Rng(s);
    for k in 0..DRAWN {
        let mut base = spine.clone();
        base.instances[store].node = stores[rng.below(stores.len())].to_string();
        let on: Vec<bool> = (0..n).map(|_| rng.heads()).collect();
        let rest: Vec<&str> = (0..n).map(|_| if rng.heads() { "gpu" } else { "cpu" }).collect();
        let (at, g) = split(&base, &on, &rest);
        tried.push((format!("draw {k} of seed {s}: {at:?}"), g));
    }
    let valid_each = valid_matching(&lib, &tried, lacking);
    let valid = valid_each.iter().filter(|v| **v).count();
    eprintln!("{} split placements tried, {valid} valid and matching", tried.len());
    assert!(valid >= 4, "{valid} of {} split placements valid", tried.len());
}

/// Per node of `g`, whether all its functions have code for API `from`: those placed in either
/// engine of the unit on `gpu`.
fn held_in(lib: &Library, from: &str, g: &BuiltPipeline) -> Vec<bool> {
    g.instances
        .iter()
        .map(|n| lib.node(&n.node).unwrap().functions.iter().all(|f| f.apis.contains(&from)))
        .collect()
}

/// `g` with each node instance `held` admits in the unit on `gpu`, at the API `api` gives it.
fn in_engines(g: &BuiltPipeline, held: &[bool], mut api: impl FnMut(usize) -> &'static str) -> BuiltPipeline {
    let mut g = g.clone();
    for (i, instance) in g.instances.iter_mut().enumerate() {
        if held[i] {
            instance.unit = Some("gpu".into());
            instance.api = Some(api(i).into());
        }
    }
    g
}

/// The spine in a unit on `gpu`, with the library holding its API twice ([`twice`]: two engines
/// on that device; the library, the API's name and the copy's). `None` where `gpu` cannot be
/// opened.
fn two_engines() -> Option<(BuiltPipeline, Library, &'static str, &'static str)> {
    if !opens(&pipeline("spine walk.place=gpu prim.place=gpu shade.place=gpu"), &mr_parts::library()) {
        return None;
    }
    let (lib, from, again) = twice();
    let mut spine = pipeline("spine");
    spine.topology.units.push(UnitSpec::on("gpu", &["gpu"]));
    Some((spine, lib, from, again))
}

/// [`DRAWN`] placements of the spine over two engines of one device ([`two_engines`]) drawn from
/// [`seed`]: the storage of its own subtype, each node having code for the API in either engine.
/// Each valid one gives what it gives on the host; an invalid one may only lack code or a stored
/// form. Skipped where `gpu` cannot be opened.
#[test]
fn drawn_placements_over_two_engines_give_what_the_host_does() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let Some((spine, lib, from, again)) = two_engines() else { return };
    let made = lib.made();
    let store = most_varied(&made, &spine);
    let stores = alternatives(&made, &spine.instances[store].node);
    let s = seed();
    let mut rng = Rng(s);
    let mut tried = vec![];
    for k in 0..DRAWN {
        let mut base = spine.clone();
        base.instances[store].node = stores[rng.below(stores.len())].to_string();
        let held = held_in(&lib, from, &base);
        let g = in_engines(&base, &held, |_| if rng.heads() { again } else { from });
        tried.push((format!("draw {k} of seed {s}: {}", placed(&g)), g));
    }
    let valid_each = valid_matching(&lib, &tried, lacking);
    let valid = valid_each.iter().filter(|v| **v).count();
    eprintln!("{} placements over two engines drawn from seed {s}, {valid} valid and matching", tried.len());
}

/// The world edited every run after the first, the whole spine on `gpu` and the rays in the
/// other of its two engines (so the store's open function, called by the walk they call, runs
/// there): the store's state, changed by each run's edits, reaches them anew each run, every
/// run what the host gives of the same edits. Skipped where `gpu` cannot be opened.
#[test]
fn state_edited_each_run_reaches_its_reader_in_another_engine() {
    if CompiledPipeline::compile(&pipeline("plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"), &mr_parts::library()).map(mr_testing::running).is_err() {
        eprintln!("SKIPPED: `gpu` cannot be opened");
        return;
    }
    let (lib, from, again) = twice();
    let mut g = pipeline("plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu");
    let prim = Spine::of(&g).prim;
    for n in g.instances.iter_mut().filter(|n| n.unit.is_some()) {
        n.api = Some(if n.id == prim { again } else { from }.into());
    }
    let run = |g: &BuiltPipeline, lib: &Library| {
        let mut p = CompiledPipeline::compile_with(&mr_testing::going_on(g, 24.0), lib, mr_core::Options { deterministic: true, ..mr_core::Options::default() })
            .map(mr_testing::Running::going_on).unwrap_or_else(|e| panic!("{e:?}"));
        (0..4)
            .map(|_| run_at(&mut p, SCREEN).unwrap().into_iter().find(|(n, _)| n == "image").unwrap().1)
            .collect::<Vec<_>>()
    };
    let held = run(&plain(&g), &mr_parts::library());
    assert!(held[1].matching(&held[3]) < 0.99, "the edits left the image as it was");
    for (f, (a, b)) in run(&g, &lib).iter().zip(&held).enumerate() {
        assert_eq!(a.matching(b), 1.0, "run {f}");
    }
}

/// A node may choose its API; one no device of its unit supports is refused for that alone.
/// Every API the library has is tried on the walk, in the default unit.
#[test]
fn a_node_chooses_its_api_and_is_refused_only_for_want_of_a_device() {
    let lib = mr_parts::library();
    let spine = pipeline("plain");
    let walk = Spine::of(&spine).walk;
    for (api, _) in lib.apis() {
        let mut g = spine.clone();
        g.instances.iter_mut().find(|n| n.id == walk).unwrap().api = Some(api.to_string());
        match CompiledPipeline::compile(&g, &lib).map(mr_testing::running) {
            Ok(_) => assert_matches(&g, &format!("walk in {api}")),
            Err(e) => {
                assert_eq!(e, [(Why::Placement, walk.as_str())]);
                assert!(e[0].reason.contains(&format!("`{api}`")), "{e:?}");
            }
        }
    }
}

/// The whole spine in a unit on `gpu`: its calls run as one unit driven from the device, so a
/// run where nothing outgrows its room waits for the device at most once, checking the unit's
/// end and reading the image back together (growing costs waits of its own; a run in which
/// nothing changed runs nothing and waits none); the images are those of the host. Skipped where
/// `gpu` cannot be opened.
#[test]
fn a_unit_on_one_device_drives_itself() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let g = all_on_the_gpu();
    if !opens(&g, &lib) {
        return;
    }
    let wait = Options::default();
    let mut p = CompiledPipeline::compile_with(&g, &lib, wait).map(mr_testing::running).unwrap();
    let waits: Vec<usize> = (0..3).map(|_| (run_at(&mut p, SCREEN).unwrap(), p.waits()).1).collect();
    assert!(waits[1..].iter().all(|&w| w <= 1), "waits per run {waits:?}");
    assert_matches(&g, "all in one unit on the GPU");
}

/// A view set while the pipeline's code runs gives what the pipeline compiled with it gives on the
/// host, and a knob its code holds may change; an unknown knob or node is refused.
#[test]
fn knobs_change_live() {
    let lib = mr_parts::library();
    let low = [("x", 30.0), ("y", 2.5), ("z", -6.0), ("ty", 6.0)];
    let held = &runs_with(&views(&plain(&pipeline("plain")))[1], no_fusion())[1];
    let all_gpu = all_on_the_gpu();
    for (what, g) in [
        ("plain", pipeline("plain")),
        ("all on the GPU", all_gpu),
    ] {
        let mut p = match CompiledPipeline::compile(&g, &lib).map(mr_testing::running) {
            Ok(p) => p,
            Err(e) if unopened(&e) => {
                eprintln!("SKIPPED {what}: {e:?}");
                continue;
            }
            Err(e) => panic!("{what}: {e:?}"),
        };
        run_at(&mut p, SCREEN).unwrap();
        for (k, v) in low {
            p.set_input_field("view", k, v).unwrap();
        }
        let image = run_at(&mut p, SCREEN).unwrap()
            .into_iter()
            .find(|(n, _)| n == "image")
            .unwrap()
            .1;
        assert_eq!(image.matching(held), 1.0, "{what}: camera moved live");
        let s = Spine::of(&g);
        assert!(p.set_knob(&s.cam, "nope", 1.0).is_err() && p.set_knob("nobody", "x", 1.0).is_err());
    }
    // A knob whose value the code of the rays into the open holds: rebuilt, and the picture is that
    // of the pipeline compiled with it.
    for place in ["cpu", "gpu"] {
        let of = |reach| pipeline(&format!("spine view.occlusion=1 openness.place={place} openness.reach={reach}"));
        let [mut p, mut want] = match [2, 8].map(|reach| CompiledPipeline::compile(&of(reach), &lib).map(mr_testing::running)) {
            [Ok(p), Ok(want)] => [p, want],
            [Err(e), _] if unopened(&e) => continue,
            [p, _] => panic!("{place}: {:?}", p.err()),
        };
        let was = run_at(&mut p, SCREEN).unwrap();
        p.set_knob("openness", "reach", 8.0).unwrap();
        p.finish_builds();
        let now = run_at(&mut p, SCREEN).unwrap();
        assert!(now != was && now == run_at(&mut want, SCREEN).unwrap(), "{place}");
    }
}

/// Fusion off and on give the same images (those of the host), and on a back end
/// whose API fuses (the CPU's, by a build of its own, and the GPU's), primary rays are computed
/// inside the shading call instead of being stored and read.
#[test]
fn fusion_off_and_on_agree() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    // Beside the library's, its rays with a knob, which its code reads nowhere.
    let mut lib = mr_parts::library();
    let mut rays = lib.node("primary").unwrap();
    rays.knobs.push(mr_core::KnobDecl { name: "planted", default: Some(1.0), doc: "planted", ..Default::default() });
    lib.nodes_mut().push(("knobbed_rays", mr_core::node_maker(move || rays.clone())));
    let mut knobbed = pipeline("plain");
    mr_testing::instance_mut(&mut knobbed, "prim").node = "knobbed_rays".into();
    let s = Spine::of(&pipeline("plain"));
    let all_gpu = all_on_the_gpu();
    // Per pipeline: whether prim.hits fuses, and how many functions the fused code does not run
    // (on the CPU the camera's, the store's and the walk's open functions are compiled into the
    // rays too), those holding a value alone left out.
    let cases = [
        ("plain", pipeline("plain"), true, 4),
        ("plain, its rays with a knob", knobbed, true, 4),
        ("plain walk.place=gpu prim.place=gpu shade.place=gpu", pipeline("plain walk.place=gpu prim.place=gpu shade.place=gpu"), true, 1),
        ("all on the GPU", all_gpu, true, 1),
    ];
    for (what, g, fuses, not_run) in cases {
        let off = Options {
            fuse: false,
            ..Options::default()
        };
        let wait = Options::default();
        let (fused, unfused) = match (
            CompiledPipeline::compile_with(&g, &lib, wait).map(mr_testing::running),
            CompiledPipeline::compile_with(&g, &lib, off).map(mr_testing::running),
        ) {
            (Ok(a), Ok(b)) => (a.calls(), b.calls()),
            (Err(e), _) if unopened(&e) => {
                eprintln!("SKIPPED {what}: {e:?}");
                continue;
            }
            (a, b) => panic!("{what}: {:?} {:?}", a.err(), b.err()),
        };
        eprintln!("{what}: fused {fused:?}, unfused {unfused:?}");
        assert!(unfused.contains(&s.hits_out), "{what}");
        assert_eq!(
            !fused.contains(&s.hits_out),
            fuses,
            "{what}: {fused:?}"
        );
        let working = |calls: &[String]| calls.iter().filter(|c| !g.instances.iter().any(|n| mr_testing::holds(&g, &n.id) && c.split('.').next() == Some(&n.id))).count();
        assert_eq!(working(&fused) + not_run, working(&unfused), "{what}");
        assert!(fused.iter().all(|c| unfused.contains(c)), "{what}");
        for view in &views(&g) {
            let (a, b) = (runs_in(&lib, view, Options::default()), runs_in(&lib, view, off));
            for f in 0..2 {
                assert_eq!(
                    a[f].matching(&b[f]),
                    1.0,
                    "{what}, run {f}: fused against unfused"
                );
            }
        }
    }
}

/// The pipeline decides fusion per edge: `apart` keeps an edge stored where the rule would fuse
/// it, `fuse` is refused with the rule's reason where it cannot be, and on an edge carrying an
/// open function; fusion off ignores the marks. Every edge's outcome is shown.
#[test]
fn the_pipeline_marks_fusion_per_edge() {
    use mr_core::EdgeHow;
    let lib = mr_parts::library();
    let s = Spine::of(&pipeline("plain"));
    let marked = |name: &str, edge_to: &str, mark: bool| {
        let mut g = pipeline(name);
        g.edges
            .iter_mut()
            .find(|e| e.to.to_string() == edge_to)
            .unwrap()
            .timing = mr_core::pipeline::Timing::InRun { fuse: Some(mark), said: false };
        g
    };
    let how = |p: &CompiledPipeline, edge_to: &str| {
        p.edges()
            .iter()
            .find(|e| e.edge.ends_with(edge_to))
            .unwrap()
            .how
            .clone()
    };
    // On the CPU the rule fuses (built together); `apart` keeps it stored.
    let p = CompiledPipeline::compile(&pipeline("plain"), &lib).map(mr_testing::running).unwrap();
    assert_eq!(how(&p, &s.hits_in), EdgeHow::Fused);
    let p = CompiledPipeline::compile(&marked("plain", &s.hits_in, false), &lib).map(mr_testing::running).unwrap();
    assert_eq!(
        how(&p, &s.hits_in),
        EdgeHow::Stored("marked `apart`".into())
    );
    let refused = CompiledPipeline::compile(&marked("plain", &s.camera_in, false), &lib).map(mr_testing::running)
        .err()
        .unwrap();
    assert!(refused.iter().any(|e| e.why == Why::Conflict && e.at.ends_with(&format!(" -> {}", s.camera_in))), "{refused:?}");
    // On the CPU an open function is compiled into its caller where the build can hold both;
    // with fusion off it is called through its value.
    let p = CompiledPipeline::compile(&pipeline("plain"), &lib).map(mr_testing::running).unwrap();
    assert_eq!(how(&p, &s.camera_in), EdgeHow::CompiledIn);
    let off = Options {
        fuse: false,
        ..Options::default()
    };
    let p = CompiledPipeline::compile_with(&pipeline("plain"), &lib, off).map(mr_testing::running).unwrap();
    assert_eq!(how(&p, &s.camera_in), EdgeHow::Called(Some("fusion is off".into())));
    let p = CompiledPipeline::compile_with(&marked("plain", &s.hits_in, true), &lib, off).map(mr_testing::running).unwrap();
    assert_eq!(
        how(&p, &s.hits_in),
        EdgeHow::Stored("fusion is off".into())
    );
    // On the GPU the rule fuses; `apart` keeps it stored, `fuse` agrees.
    let p = match CompiledPipeline::compile(&pipeline("plain walk.place=gpu prim.place=gpu shade.place=gpu"), &lib).map(mr_testing::running) {
        Ok(p) => p,
        Err(e) if unopened(&e) => {
            return eprintln!("SKIPPED: {e:?}");
        }
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        (how(&p, &s.hits_in), how(&p, &s.camera_in)),
        (EdgeHow::Fused, EdgeHow::CompiledIn)
    );
    let p = CompiledPipeline::compile(&marked("plain walk.place=gpu prim.place=gpu shade.place=gpu", &s.hits_in, true), &lib).map(mr_testing::running).unwrap();
    assert_eq!(how(&p, &s.hits_in), EdgeHow::Fused);
    let p = CompiledPipeline::compile(&marked("plain walk.place=gpu prim.place=gpu shade.place=gpu", &s.hits_in, false), &lib).map(mr_testing::running).unwrap();
    assert_eq!(
        how(&p, &s.hits_in),
        EdgeHow::Stored("marked `apart`".into())
    );
    assert!(
        p.calls().contains(&s.hits_out),
        "{:?}",
        p.calls()
    );
    // Reader and writer on different back ends: `fuse` is refused with the rule's reason.
    let mut split = marked("plain walk.place=gpu prim.place=gpu shade.place=gpu", &s.hits_in, true);
    split
        .instances
        .iter_mut()
        .find(|n| n.id == s.shade)
        .unwrap()
        .unit = None;
    let refused = CompiledPipeline::compile(&split, &lib).map(mr_testing::running).err().unwrap();
    assert!(
        refused
            .iter()
            .any(|e| e.why == Why::Conflict && e.at.ends_with(&format!(" -> {}", s.hits_in)) && e.reason.contains("same one back end")),
        "{refused:?}"
    );
}

