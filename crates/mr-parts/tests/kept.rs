//! Pipelines derived from the world are kept while nothing they are made from changes, and
//! patched by what changed: the spine on the CPU (spine), with a storage taking all its changes
//! in one call (brick_map), with its walk on the GPU
//! reading the storage kept on the CPU and all on the GPU (settings placing its node instances).
//! The world reaches the storage as a list of changes, which the storage applies cell by cell.
//! Counted by `CompiledPipeline::ran` (the functions a run called) and
//! `CompiledPipeline::uploaded` (bytes written from the host in a run): a run in which no input
//! changed runs neither the inputs nor the storage, uploads nothing, and its image is the one
//! before (the camera, writing its state, runs in every run, and what reads it); a run
//! changing a few cells runs the storage's update over those changes and what reads the
//! storage, and uploads no more than the changes or the words they changed; its image is the
//! one a pipeline made anew from the patched world gives. Before, every function of the
//! schedule ran in every run (`CompiledPipeline::calls`), the storage's update over an empty list
//! of changes included. With the view's knob `skip_unchanged` off the steady
//! run calls the inputs and the storage again; with writing whole (`Options::write_changed` off)
//! the edit's run uploads more; the images are the same either way. What is kept is of the cells
//! now held: a storage lets go of those that left. A node keeping what it makes on disk
//! answers, given that back, as when it makes it anew.
use mr_testing::unopened;
use std::{hash::{DefaultHasher, Hash, Hasher}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}}};

use mr_core::{Node, Domain, DynInstance, FnDecl, BuiltPipeline, InputElement, Io, Library, Need, Options, Port, CompiledPipeline, Read, Write, scoring};
use mr_parts::image::Image;
use mr_parts::parts::ChangesFaces;

#[path = "sources/changes.rs"]
mod changes;
use changes::{Says, World};

mr_core::roles! { in { view } out { faces } }

const SCREEN: [u32; 2] = [160, 100];

/// A pipeline's code of a pipeline, its inputs given their first values but `world`, set per run.
struct Run {
    p: CompiledPipeline,
    element: InputElement,
}

impl Run {
    /// `None` where a device of the pipeline cannot be opened.
    fn new(pipeline: &str) -> Option<Run> {
        Run::with(pipeline, Options::default(), true)
    }

    /// [`Run::new`] compiled with `options`, skipping what did not change on or off.
    fn with(pipeline: &str, options: Options, skips: bool) -> Option<Run> {
        let g = asking(&mr_testing::pipeline_fed(pipeline), &mr_testing::library(), skips);
        // Built code in place from the first run: no build swapped in between runs.
        let wait = Options { ..options };
        let mut p = match CompiledPipeline::compile_with(&g, &mr_testing::library(), wait) {
            Ok(p) => p,
            Err(e) if unopened(&e) => {
                eprintln!("SKIPPED {pipeline}: {e:?}");
                return None;
            }
            Err(e) => panic!("{pipeline}: {e:?}"),
        };
        let mut element = None;
        for (name, el, w) in mr_testing::feeder(&p.inputs()).values(&[]) {
            if name == "world.volume" {
                element = Some(el);
            } else {
                p.set_input(&name, &el, w).unwrap();
            }
        }
        mr_parts::set_size(&mut p, SCREEN).unwrap();
        Some(Run { p, element: element.expect("a world input") })
    }

    /// One run with `changes`: its image, the functions it ran, the bytes it uploaded.
    fn run_once(&mut self, changes: &World) -> (Image, Vec<String>, usize) {
        let words = changes.iter().flat_map(|(c, &m)| [c[0] as u32, c[1] as u32, c[2] as u32, m]).collect();
        self.p.set_input("world.volume", &self.element, words).unwrap();
        let out = self.p.next_values().unwrap();
        let image = mr_parts::images(&out, Some(SCREEN)).into_iter().find(|(n, _)| n == "image").unwrap().1;
        (image, self.p.ran(), self.p.uploaded())
    }
}

/// `g`, skipping what did not change on or off at its views.
fn asking(g: &BuiltPipeline, lib: &Library, skips: bool) -> BuiltPipeline {
    if skips { g.clone() } else { mr_testing::without(g, lib, SKIP) }
}

/// The knob's name.
const SKIP: &str = mr_core::compile::SKIP_UNCHANGED.name;

/// The first world's volume the pipeline's world source gives (all of it, as changes).
fn first_world(pipeline: &str) -> World {
    let g = mr_testing::pipeline_fed(pipeline);
    let inputs = mr_parts::inputs_of(&g);
    let (_, _, w) = mr_testing::feeder(&inputs).values(&[]).into_iter().find(|v| v.0 == "world.volume").unwrap();
    w.as_chunks::<4>().0.iter().map(|c| ([c[0] as i32, c[1] as i32, c[2] as i32], c[3])).collect()
}

/// Three solid cells of `world` given another material.
fn few(world: &World) -> World {
    let solid: Vec<[i32; 3]> = world.iter().filter(|(_, m)| **m != 0).map(|(c, _)| *c).collect();
    let other = |c: &[i32; 3]| if world[c] == 1 { 2 } else { 1 };
    [solid[0], solid[solid.len() / 2], solid[solid.len() - 1]].iter().map(|c| (*c, other(c))).collect()
}

/// Whether no input and nothing of the storage ran.
fn kept(ran: &[String]) -> bool {
    !ran.iter().any(|c| c.ends_with(".give") || c.starts_with("store."))
}

#[test]
fn a_pipeline_is_kept_while_nothing_changes_and_patched_by_what_changed() {
    let _keep = mr_core::Keep::new();
    let mut shown = 0;
    for pipeline in ["spine", "spine store=brick_map", "spine walk.place=gpu prim.place=gpu shade.place=gpu", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"] {
        let mut world = first_world(pipeline);
        let Some(mut run) = Run::new(pipeline) else { continue };
        let calls = run.p.calls();
        let (_, first, _) = run.run_once(&world);
        eprintln!("{pipeline}: the first run called {first:?}");
        let (before, _, _) = run.run_once(&World::new());
        // Steady: the world's changes, the view, colours and lighting as they were.
        let (steady, ran, bytes) = run.run_once(&World::new());
        eprintln!("{pipeline}: steady run called {ran:?} of {calls:?}, uploaded {bytes} bytes");
        assert!(kept(&ran), "{pipeline}: a run in which nothing changed runs an input or the storage: {ran:?}");
        assert_eq!(bytes, 0, "{pipeline}: a run in which nothing changed uploads nothing");
        assert_eq!(steady.matching(&before), 1.0, "{pipeline}: the steady run's image changed");

        let patch = few(&world);
        let (image, ran, bytes) = run.run_once(&patch);
        world.extend(patch.clone());
        eprintln!("{pipeline}: a run of {} changes ran {ran:?}, uploaded {bytes} bytes", patch.len());
        let update = calls.iter().find(|c| c.ends_with(".update")).expect("a storage's update");
        assert!(ran.contains(update), "{pipeline}: the edit's run calls {update}: {ran:?}");
        // The changes cross (16 bytes each), or the words they change of the state kept on
        // the CPU (a cell's material, a brick's count where one empties or fills).
        assert!(bytes <= 16 * patch.len(), "{pipeline}: {bytes} bytes uploaded for {} changes", patch.len());
        let Some(mut fresh) = Run::new(pipeline) else { return };
        let (expected, _, _) = fresh.run_once(&world);
        assert_eq!(image.matching(&expected), 1.0, "{pipeline}: the patched image differs from a pipeline made anew");

        // The world's changes emptied: the storage's update runs over none.
        let (after, ran, bytes) = run.run_once(&World::new());
        eprintln!("{pipeline}: the changes emptied ran {ran:?}, uploaded {bytes} bytes");
        assert!(!ran.contains(update), "{pipeline}: {update} runs over no changes: {ran:?}");
        let (again, ran, bytes2) = run.run_once(&World::new());
        assert!(kept(&ran) && bytes2 == 0, "{pipeline}: not steady again after the edit: {ran:?}, {bytes2} bytes");
        assert_eq!(again.matching(&after), 1.0, "{pipeline}: the image changed with nothing changed");
        assert_eq!(again.matching(&expected), 1.0, "{pipeline}: the kept image differs from a pipeline made anew");
        shown += 1;
    }
    assert!(shown > 0, "no pipeline ran");
}

/// The steady run's and the edit's run's image, functions run and bytes uploaded.
type Runs = [(Image, Vec<String>, usize); 2];

/// A first run, then a steady one and one editing a few cells, with `options`, skipping what
/// did not change on or off.
fn steady_and_edit(pipeline: &str, options: Options, skips: bool) -> Option<Runs> {
    let world = first_world(pipeline);
    let mut run = Run::with(pipeline, options, skips)?;
    run.run_once(&world);
    run.run_once(&World::new());
    let steady = run.run_once(&World::new());
    Some([steady, run.run_once(&few(&world))])
}

#[test]
fn the_knob_off_and_writing_whole_give_the_same_images_and_counts_its_difference() {
    let _keep = mr_core::Keep::new();
    let (mut shown, mut more) = (0, 0);
    for pipeline in ["spine", "spine walk.place=gpu prim.place=gpu shade.place=gpu", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"] {
        let Some(on) = steady_and_edit(pipeline, Options::default(), true) else { continue };
        let whole = Options { write_changed: false, ..Options::default() };
        let (Some(all), Some(whole)) = (steady_and_edit(pipeline, Options::default(), false), steady_and_edit(pipeline, whole, true)) else { continue };
        for (k, one_run) in ["steady", "edit"].iter().enumerate() {
            assert_eq!(all[k].0.matching(&on[k].0), 1.0, "{pipeline}: the {one_run} run's image with skipping off");
            assert_eq!(whole[k].0.matching(&on[k].0), 1.0, "{pipeline}: the {one_run} run's image writing whole");
        }
        let (ran, ran_all) = (on[0].1.len(), all[0].1.len());
        eprintln!("{pipeline}: steady run called {ran} functions skipping, {ran_all} not");
        assert!(kept(&on[0].1) && !kept(&all[0].1), "{pipeline}: skipping off runs the input and the storage: {:?}", all[0].1);
        assert!(ran_all > ran, "{pipeline}: skipping off runs more: {ran_all} against {ran}");
        let (bytes, bytes_whole) = (on[1].2, whole[1].2);
        eprintln!("{pipeline}: the edit's run uploaded {bytes} bytes writing changed words, {bytes_whole} whole");
        assert!(bytes_whole >= bytes, "{pipeline}: writing whole uploads less: {bytes_whole} against {bytes}");
        more += (bytes_whole > bytes) as usize;
        shown += 1;
    }
    assert!(shown > 0, "no pipeline ran");
    // A pipeline whose world crosses to a device writes more whole (none does on the CPU only).
    assert!(more > 0 || shown == 1, "writing whole uploaded no more on any pipeline");
}

/// The knob set while the pipeline runs, off, on and off again, over steady runs and edits:
/// each run's image is that of the pipeline never switched, off runs every function in every
/// run, and on, its first run runs everything (over no changes, all but what runs once per
/// change) and those after what they would.
#[test]
fn the_knob_switched_while_running_changes_no_run() {
    let _keep = mr_core::Keep::new();
    let mut shown = 0;
    for pipeline in ["spine", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"] {
        let world = first_world(pipeline);
        let (Some(mut still), Some(mut switched)) = (Run::new(pipeline), Run::new(pipeline)) else { continue };
        let g = mr_testing::pipeline_fed(pipeline);
        let view = mr_testing::input_of(&g, "camera data");
        // A pipeline's first run calls everything (an open function compiled into its callers is
        // no call of its own).
        let (_, calls, _) = still.run_once(&world);
        switched.run_once(&world);
        // Per run, whether the knob is on and whether cells change.
        let all_runs = [(true, false), (true, true), (false, false), (false, false), (false, true), (true, false), (true, false), (true, true), (false, true), (false, false), (true, true), (true, false), (true, false)];
        let (mut edit, mut before) = (few(&world), true);
        for (k, (on, edits)) in all_runs.into_iter().enumerate() {
            if on != before {
                switched.p.set_knob(view, SKIP, f64::from(u8::from(on))).unwrap();
            }
            let changes = if edits { edit.clone() } else { World::new() };
            if edits {
                edit.values_mut().for_each(|m| *m = if *m == 1 { 2 } else { 1 });
            }
            let (a, b) = (still.run_once(&changes), switched.run_once(&changes));
            assert_eq!(a.0.matching(&b.0), 1.0, "{pipeline}: run {k}'s image");
            match on && before {
                true => assert_eq!(a.1, b.1, "{pipeline}: run {k} runs what the one never switched does"),
                false => {
                    // On, the storage's update, once per change, has nothing to run over none.
                    let idle = |c: &String| on && !edits && c.ends_with(".update");
                    let all: Vec<_> = calls.iter().filter(|c| !idle(c)).cloned().collect();
                    assert_eq!(b.1, all, "{pipeline}: run {k} runs everything");
                }
            }
            before = on;
        }
        shown += 1;
    }
    assert!(shown > 0, "no pipeline ran");
}

/// A node reading its view for the features it requests alone is made with them and not run
/// again when the view changes: of the world's faces, their node given the view, once nothing runs
/// again, a run whose view moved (the world unchanged) runs nothing of the faces, and they are
/// the run's before.
#[test]
fn a_view_read_for_its_features_alone_runs_nothing_again_when_it_moves() {
    assert_eq!(runs_when_the_view_moves(false), 0, "read for its features alone");
    assert_eq!(runs_when_the_view_moves(true), 2, "a planted copy whose function reads the view runs at each move");
}

/// The runs of the faces' function over two runs moving the view, once nothing ran again, of
/// `exposed_faces` planted with an input of the view (`reading`: its function reads it); the faces
/// of each such run are the run's before where none ran.
fn runs_when_the_view_moves(reading: bool) -> usize {
    let g = mr_testing::built(|s| {
        let view = s.input("camera data").named("view").field("w", 16).field("h", 16);
        let faces = s.add(ChangesFaces::ExposedFaces).named("faces");
        faces.changes(s.input("world").named("world"));
        faces.instance().read(In::view, view);
        s.output(faces.faces).named("faces");
    });
    let mut lib = mr_testing::library();
    let mut c = lib.node("exposed_faces").unwrap();
    c.inputs.extend(lib.node("pinhole_camera").unwrap().inputs.into_iter().filter(|p| p.name == "view"));
    if reading {
        c.functions[0].reads.push(mr_core::Read::Input { input: c.inputs.len() - 1, how: mr_core::Access::AtAny });
    }
    mr_testing::remade(&mut lib, "exposed_faces", mr_core::node_maker(move || Node { is: None, ..c.clone() }));
    let mut p = CompiledPipeline::compile_with(&g, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    for (name, el, w) in mr_testing::feeder(&p.inputs()).values(&[]) {
        p.set_input(&name, &el, w).unwrap();
    }
    let runs = |p: &CompiledPipeline| p.ran().iter().filter(|f| f.starts_with("faces.")).count();
    // The runs until nothing runs again (a run of the inputs as given).
    let mut first = p.next_values().unwrap();
    let made = runs(&p);
    let mut steady = false;
    for _ in 0..8 {
        first = p.next_values().unwrap();
        if runs(&p) == 0 {
            steady = true;
            break;
        }
    }
    assert!(made > 0 && steady, "the faces made, then nothing run again (reading: {reading})");
    let mut ran = 0;
    for x in [3.0, -7.5] {
        p.set_input_field("view", "x", x).unwrap();
        let moved = p.next_values().unwrap();
        let now = runs(&p);
        if now == 0 {
            assert_eq!(format!("{moved:?}"), format!("{first:?}"), "the faces as before");
        }
        ran += now;
    }
    ran
}

/// `port` as the member it stands as, where it does.
fn stood(port: &Port) -> Port {
    port.standing().unwrap_or_else(|| port.clone())
}

/// Whether `port` is read as a value given whole: stored, and no list of changes.
fn whole(port: &Port) -> bool {
    let port = stood(port);
    port.stored.is_some() && port.changes.is_none()
}

/// The functions of `c` making its state of values given whole: once a run, pure, writing the
/// state alone, reading such a value and no changes. Whether one reads the state it replaces
/// is not asked, so one that stops reading it stays found.
fn builds(c: &Node) -> Vec<usize> {
    let once = |f: &FnDecl| f.domain == Domain::Once && f.pure && f.writes == [Write::State];
    let reads = |f: &FnDecl| (0..c.inputs.len()).filter(|&i| f.reads_input(&c.outputs, i)).collect::<Vec<_>>();
    let fits = |f: &FnDecl| {
        let read = reads(f);
        once(f) && read.iter().any(|&i| whole(&c.inputs[i])) && read.iter().all(|&i| stood(&c.inputs[i]).changes.is_none())
    };
    (0..c.functions.len()).filter(|&f| fits(&c.functions[f])).collect()
}

/// Whether `c` gives other values from run to run while its inputs stand still, as it declares: a
/// function not pure, or one changing its state by what it was (it reads the state it writes) and
/// reading no changes, as one drawing a jitter anew each run does.
fn moves(c: &Node) -> bool {
    let changes = |f: &FnDecl| (0..c.inputs.len()).any(|i| f.reads_input(&c.outputs, i) && stood(&c.inputs[i]).changes.is_some());
    c.functions.iter().any(|f| !f.pure || f.writes_state() && f.reads.contains(&Read::State) && !changes(f))
}

/// Adds node instance `id` of node `name` to `g`, each of its inputs (but one `given` an output)
/// read from what stands still: a stored value from an input node, open functions from the
/// first node giving them that stands still itself ([`moves`]) and can be fed so. Refused,
/// naming the type, where an input it needs has no such maker that is not fed by changes; with
/// `changing`, an input of changes is read from an input node too.
fn fed_still(lib: &Library, g: &mut BuiltPipeline, id: &str, name: &str, given: Option<(usize, &str)>, path: &[&str], changing: bool) -> Result<(), String> {
    let c = lib.node(name).expect("a node of the library");
    g.instances.push(mr_testing::instance_of(id, name));
    for (i, input) in c.inputs.iter().enumerate() {
        let port = stood(input);
        let own = format!("{id}_{}", input.name);
        let from = match given {
            Some((at, from)) if at == i => from.to_string(),
            _ if whole(input) || changing && port.changes.is_some() => {
                let ty = input.category_name();
                // The one there is, of a type of which a pipeline has one.
                match g.inputs.iter().find(|i| input.one_input && i.ty == ty) {
                    Some(there) => there.name.clone(),
                    None => {
                        g.inputs.push(mr_testing::input_instance(&own, &ty, &[]));
                        own
                    }
                }
            }
            _ => {
                let gives = |c: &Node| c.outputs.iter().find(|o| o.typed() == port.typed()).map(|o| o.name);
                let made = lib.nodes().iter().filter(|(n, _)| port.stored.is_none() && *n != name && !path.contains(n)).find_map(|(maker, make)| {
                    let make = make();
                    let out = gives(&make).filter(|_| !moves(&make))?;
                    let mut tried = g.clone();
                    fed_still(lib, &mut tried, &own, maker, None, &[path, &[name]].concat(), changing).ok()?;
                    *g = tried;
                    Some(format!("{own}.{out}"))
                });
                match made {
                    Some(from) => from,
                    None if input.need == Need::Optional => continue,
                    None => return Err(format!("its input `{}` ({}) has no maker fed by no changes", input.name, port.category_name())),
                }
            }
        };
        g.edges.push(mr_testing::link(&from, &format!("{id}.{}", input.name)));
    }
    Ok(())
}

/// The pipeline of node instance `c` of node `name` fed by what stands still, and with `changing`
/// by changes ([`fed_still`]), each output shown, an open one through the probe of its type, on the
/// device its code is for.
fn still_pipeline(lib: &Library, name: &str, changing: bool) -> Result<BuiltPipeline, String> {
    let mut g = BuiltPipeline::default();
    fed_still(lib, &mut g, "c", name, None, &[], changing)?;
    let c = lib.node(name).expect("a node of the library");
    let native: Vec<&str> = lib.native_apis();
    let mut on_device = vec![];
    for (p, port) in c.outputs.iter().enumerate() {
        let from = format!("c.{}", port.name);
        if port.stored_form().is_some() {
            mr_testing::show(&mut g, port.name, &from);
            continue;
        }
        let made = lib.made();
        let (probe, at) = scoring::probe_of(&made, port.typed()).ok_or_else(|| format!("its output `{}` has no probe", port.name))?;
        let id = format!("probe{p}");
        fed_still(lib, &mut g, &id, probe.name, Some((at, &from)), &[], changing)?;
        mr_testing::show(&mut g, port.name, &format!("{id}.{}", probe.node.outputs[0].name));
        if !c.functions.iter().any(|f| f.writes_output(p) && f.apis.iter().any(|a| native.contains(a))) {
            on_device.push(id);
        }
    }
    if !on_device.is_empty() {
        mr_testing::on_gpu(&mut g, |n| on_device.contains(&n.id));
    }
    Ok(g)
}

/// The functions [`builds`] finds that need the state they replace, and so run in every run:
/// `NODE.FUNCTION` and why.
const NEED_THEIR_STATE: &[(&str, &str)] = &[
    ("history_reference.follow", "whether the view jumped is said against the view read before, so a view that stands goes on from itself"),
    ("temporal_accumulate.follow", "whether the view jumped is said against the view read before, so a view that stands goes on from itself"),
];

/// Every node of the library making its state of a value given whole makes it once: with
/// the same inputs in three runs, the first makes it and the third does not, unless it is
/// listed with the reason it needs the state it replaces. One pipeline per node.
#[test]
fn a_state_made_of_a_value_given_whole_is_not_made_again_while_it_stands() {
    let _keep = mr_core::Keep::new();
    // What feeds a node may be a generator, which stands in a pipeline as a technique.
    let shipped = mr_testing::library().into_library();
    let lib = shipped.nodes().iter().fold(shipped.clone(), |lib, (name, make)| with(&lib, name, make()));
    let (mut shown, mut again, mut left) = (0, vec![], vec![]);
    for (name, make) in lib.nodes() {
        let c = make();
        let found = builds(&c);
        if found.is_empty() {
            continue;
        }
        let g = match still_pipeline(&lib, name, false) {
            Ok(g) => g,
            Err(why) => {
                // Only what cannot be fed without changes is left out: it reads open functions.
                assert!(c.inputs.iter().any(|i| i.stored_form().is_none()), "{name}: {why}");
                eprintln!("LEFT OUT {name}: {why}");
                continue;
            }
        };
        let options = Options::default();
        let Some(mut p) = mr_testing::made(&g, &lib, options) else {
            eprintln!("SKIPPED {name}: a device it needs cannot be opened");
            continue;
        };
        mr_parts::set_size(&mut p, [16, 16]).unwrap();
        let mut runs = (0..3).map(|_| {
            p.next_values().unwrap_or_else(|e| panic!("{name}: {e}"));
            p.ran()
        });
        let (first, _, third) = (runs.next().unwrap(), runs.next().unwrap(), runs.next().unwrap());
        for f in found {
            let (function, said) = (format!("c.{}", c.functions[f].name), format!("{name}.{}", c.functions[f].name));
            assert!(first.contains(&function), "{said} did not run in the first run: {first:?}");
            let ran = third.contains(&function);
            match NEED_THEIR_STATE.iter().any(|(l, _)| *l == said) {
                true => left.push((said, ran)),
                false if ran => again.push(said),
                false => shown += 1,
            }
        }
    }
    eprintln!("{shown} made once, {} made again: {again:?}", again.len());
    assert!(again.is_empty(), "made again of the same values: {again:?}");
    let stale: Vec<_> = NEED_THEIR_STATE.iter().filter(|(l, _)| !left.iter().any(|(s, ran)| s == l && *ran)).collect();
    assert!(stale.is_empty(), "listed, but not made again: {stale:?}");
    assert!(shown > 0, "no node makes its state of a value given whole");
}

/// `lib` with `c` in the place of its node `name`.
fn with(lib: &Library, name: &str, c: Node) -> Library {
    let mut lib = lib.clone();
    mr_testing::remade(&mut lib, name, mr_core::node_maker(move || c.clone()));
    lib
}

/// The functions of `c` folding changes into its state: pure, reading changes and the state it
/// writes, and giving no changes.
fn folds(c: &Node) -> Vec<usize> {
    let of_changes = |p: &Port| stood(p).changes.is_some();
    let fits = |f: &FnDecl| {
        f.pure
            && f.reads.contains(&Read::State)
            && f.writes.contains(&Write::State)
            && (0..c.inputs.len()).any(|i| f.reads_input(&c.outputs, i) && of_changes(&c.inputs[i]))
            && !(0..c.outputs.len()).any(|o| f.writes_output(o) && of_changes(&c.outputs[o]))
    };
    (0..c.functions.len()).filter(|&f| fits(&c.functions[f])).collect()
}

/// `c`, its state kept on the host, with a function more that writes its state in every run, as it was.
fn written_every_run(c: &Node) -> Node {
    let (mut c, last) = (c.clone(), c.functions.len());
    c.functions.push(FnDecl {
        reads: vec![Read::State],
        writes: vec![Write::State],
        apis: c.functions[0].apis.clone(),
        pure: false,
        ..FnDecl::new("rewrite", Domain::Once)
    });
    let new = c.new.clone();
    c.new = mr_core::instance_maker(move |k| {
        mr_testing::planted::around(new(k), move |inner, f, io| if f != last { inner.call(f, io) })
    });
    c
}

/// Per run, every output's name and words, and the functions run.
type Given = Vec<(Vec<(String, Vec<u32>)>, Vec<String>)>;

/// An input of a world's changes: its name, its element and how a world's cells are said in it.
type Changing = (String, InputElement, Says);

/// `g` as a pipeline over 16 x 16, skipping what need not run or not, its other inputs given their
/// first values, and its inputs of a world's changes, whichever type of them. `None` where a device
/// it needs cannot be opened.
fn changing(lib: &Library, g: &BuiltPipeline, skips: bool) -> Option<(CompiledPipeline, Vec<Changing>)> {
    // Nothing built: no build swapped in between runs.
    let options = Options { fuse: false, ..Options::default() };
    let mut p = mr_testing::made(&asking(g, lib, skips), lib, options)?;
    mr_parts::set_size(&mut p, [16, 16]).unwrap();
    let inputs = p.inputs();
    let changing = inputs.iter().filter_map(|(name, ty)| {
        let says = changes::said_as(&mr_core::input::stored_type(lib, ty).unwrap())?;
        Some((name.clone(), InputElement::of(ty, &[]), says))
    });
    let changing: Vec<Changing> = changing.collect();
    for (name, element, words) in mr_testing::feeder(&inputs).values(&[]) {
        if changing.iter().all(|c| c.0 != name) {
            p.set_input(&name, &element, words).unwrap();
        }
    }
    assert!(!changing.is_empty(), "no input of changes: {inputs:?}");
    Some((p, changing))
}

/// The runs of [`over_changes`]: the whole world, three empty changes, an edit and an empty change.
const RUNS: [&str; 6] = ["world", "none", "none", "none", "edit", "none"];

/// The runs of [`RUNS`] in which function `f` of node instance `c`, folding changes into its state,
/// is to run, as `ran` lists what each ran, in order: those a change came in, and those before
/// whose turn of it another function writing the node's state ran since it last did. The first run,
/// which runs all, says the order of the turns.
fn to_run(c: &Node, f: usize, ran: &[&[String]]) -> Vec<bool> {
    let name = |k: usize| format!("c.{}", c.functions[k].name);
    let others: Vec<String> = (0..c.functions.len()).filter(|&k| k != f && c.functions[k].writes_state()).map(name).collect();
    let turns = ran[0];
    let late = ran.iter().flat_map(|r| r.iter()).find(|n| others.contains(n) && !turns.contains(n));
    assert!(late.is_none(), "{late:?} runs, and not in the first run: its turn is not known");
    let mut moved = false;
    let all_runs = RUNS.iter().zip(ran).map(|(one_run, ran)| {
        let mut runs = false;
        for turn in turns {
            if *turn == name(f) {
                runs = *one_run != "none" || moved;
                moved &= !runs;
            } else if others.contains(turn) && ran.contains(turn) {
                moved = true;
            }
        }
        runs
    });
    all_runs.collect()
}

/// An edit of `world`: three cells changed, one taken away and one set where none was.
fn edit(world: &World) -> World {
    let mut edit = few(world);
    let gone = world.iter().find(|(c, m)| **m != 0 && !edit.contains_key(*c)).expect("a fourth solid cell");
    let top = world.keys().max_by_key(|c| c[1]).expect("cells");
    edit.extend([(*gone.0, 0), ([top[0], top[1] + 1, top[2]], 1)]);
    edit
}

/// What `g` gives over the whole world, three empty changes, an edit of a few cells and an empty
/// change ([`RUNS`]), its other inputs still, skipping what need not run or not. `None` where a
/// device it needs cannot be opened.
fn over_changes(lib: &Library, g: &BuiltPipeline, skips: bool) -> Option<Given> {
    let (mut p, changing) = changing(lib, g, skips)?;
    let fed = mr_testing::feeder(&[("world".into(), changes::cells_type())]).values(&[]);
    let (_, _, words) = fed.into_iter().find(|v| v.0 == "world").expect("the tests' world has cells");
    let world: World = words.as_chunks::<4>().0.iter().map(|c| ([c[0] as i32, c[1] as i32, c[2] as i32], c[3])).collect();
    let all_runs = RUNS.map(|one_run| {
        let value = match one_run {
            "world" => world.clone(),
            "edit" => edit(&world),
            _ => World::new(),
        };
        for (name, element, says) in &changing {
            p.set_input(name, element, says(&value)).unwrap();
        }
        let out = p.next_values().unwrap_or_else(|e| panic!("{e}"));
        (out.into_iter().map(|o| (o.name, o.words.to_vec())).collect(), p.ran())
    });
    Some(all_runs.into())
}

/// The first run in which skipping gives other outputs than running every function does.
fn differs(skipping: &Given, all: &Given) -> Option<usize> {
    skipping.iter().zip(all).position(|(a, b)| a.0 != b.0)
}

/// Every pure function of the library folding changes into its state gives over empty changes
/// what it gave before them, so none that counts its runs or learns from its own last output
/// states itself pure: skipped in the runs of no change and run in the others, its pipeline
/// gives what it gives with every function run in every run. It runs in exactly the runs in
/// which a change came or something else it reads moved: here its node's state, where another
/// function wrote it since its last run ([`to_run`]). One whose node has no other function writing
/// the state runs in the runs of a change alone; beside one that writes it in every run, planted,
/// in every run.
#[test]
fn a_function_folding_changes_gives_the_same_not_run_over_an_empty_one() {
    let _keep = mr_core::Keep::new();
    let lib = mr_testing::library();
    let (mut shown, mut alone, mut wrong) = (0, 0, vec![]);
    let folding: Vec<(&str, Node)> = lib.nodes().iter().map(|(name, make)| (*name, make())).filter(|c| !folds(&c.1).is_empty()).collect();
    let on_host = folding.iter().find(|(_, c)| c.functions.iter().all(|f| f.apis == ["scalar"])).expect("one whose state is on the host");
    let beside = (on_host.0, written_every_run(&on_host.1));
    for (name, c) in folding.iter().chain([&beside]) {
        let found = folds(c);
        let lib = with(&lib, name, c.clone());
        let g = still_pipeline(&lib, name, true).unwrap_or_else(|why| panic!("{name}: {why}"));
        let (Some(skipping), Some(all)) = (over_changes(&lib, &g, true), over_changes(&lib, &g, false)) else {
            eprintln!("SKIPPED {name}: a device it needs cannot be opened");
            continue;
        };
        if let Some(one_run) = differs(&skipping, &all) {
            wrong.push(format!("{name}: other outputs in run {one_run}"));
        }
        for f in found {
            let function = format!("c.{}", c.functions[f].name);
            let ran: Vec<bool> = skipping.iter().map(|(_, ran)| ran.contains(&function)).collect();
            let expected = to_run(c, f, &skipping.iter().map(|(_, ran)| &ran[..]).collect::<Vec<_>>());
            if c.functions.iter().filter(|d| d.writes_state()).count() == 1 {
                assert_eq!(expected, [true, false, false, false, true, false], "{name}: `{function}` alone writes the state");
                alone += 1;
            }
            if ran != expected {
                wrong.push(format!("{name}: `{function}` ran in the runs {ran:?}, not {expected:?}"));
            }
            shown += 1;
        }
    }
    eprintln!("{shown} functions folding changes, {alone} of them alone writing their node instance's state");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(alone > 0 && shown > alone, "no function folds changes alone, or none beside another writing the state");
}

/// Gives one element of the stored form held, its first number how often it ran.
struct Counting(u32, mr_core::Stored);

impl DynInstance for Counting {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        let mut words = vec![0; self.1.words];
        words[0] = self.0;
        io.write_value(Out::faces, (self.1.download)(&words, None, self.1.held));
    }
}

/// A technique giving a face told by a count of its runs, planted as pure: it stands still over
/// empty changes, and its pipeline gives other faces than running it does.
#[test]
fn a_function_counting_its_runs_planted_as_pure_is_found() {
    let _keep = mr_core::Keep::new();
    let mut lib = mr_testing::library();
    let mut c = lib.node("exposed_faces").unwrap();
    let faces = c.outputs[0].stored.unwrap();
    c.new = mr_core::instance_maker(move |_| Box::new(Counting(0, faces)));
    c.functions[0].pure = false;
    assert!(folds(&c).is_empty(), "it states that it runs regardless");
    c.functions[0].pure = true;
    assert_eq!(folds(&c), [0]);
    mr_testing::remade(&mut lib, "exposed_faces", mr_core::node_maker(move || c.clone()));
    let g = still_pipeline(&lib, "exposed_faces", true).unwrap();
    let [skipping, all] = [true, false].map(|skip| over_changes(&lib, &g, skip).expect("on the host"));
    assert!(differs(&skipping, &all).is_some(), "the same faces, not run: {:?}", skipping[2].1);
}

/// The bytes this process's threads freed, each its own. What a node instance holds is what
/// dropping it frees, whatever it holds it in: counted where memory is given back, so no node says
/// it. The libraries are Rust dylibs, whose allocator is the standard library's own; it frees by
/// the C library's `free`, and that of an executable stands before the C library's.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod freed {
    use std::{cell::Cell, ffi::c_void};

    thread_local! {
        // Constant and without a destructor: reading it allocates nothing.
        static BYTES: Cell<usize> = const { Cell::new(0) };
    }

    unsafe extern "C" {
        fn __libc_free(p: *mut c_void);
        fn malloc_usable_size(p: *mut c_void) -> usize;
    }

    /// The C library's `free`, counting what it gives back.
    ///
    /// # Safety
    /// As the C library's.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn free(p: *mut c_void) {
        // SAFETY: `p` is what the caller may free: null or allocated by the C library, whose
        // other functions are its own here.
        unsafe {
            BYTES.set(BYTES.get().wrapping_add(malloc_usable_size(p)));
            __libc_free(p);
        }
    }

    /// The bytes dropping `v` frees on this thread.
    pub fn by_dropping<T>(v: T) -> usize {
        let before = BYTES.get();
        drop(v);
        BYTES.get().wrapping_sub(before)
    }
}

/// Elsewhere no memory is counted.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod freed {
    pub fn by_dropping<T>(_: T) -> usize {
        0
    }
}

/// What a [`Weighed`] node says of itself: the words of its bindings after its last call, and,
/// once its pipeline let go of it, the node.
#[derive(Default)]
struct Scale {
    words: usize,
    instance: Option<Box<dyn DynInstance>>,
}

/// A node that says after each of its calls how many words its bindings hold, and leaves its
/// node to be weighed where its pipeline drops it: that of the instance called, not of another
/// its pipeline made and never ran, which holds nothing.
struct Weighed {
    inner: Option<Box<dyn DynInstance>>,
    called: bool,
    scale: Arc<Mutex<Scale>>,
}

impl Weighed {
    fn inner(&self) -> &dyn DynInstance {
        &**self.inner.as_ref().expect("held until dropped")
    }
}

impl DynInstance for Weighed {
    fn call(&mut self, function: usize, io: &mut Io) {
        self.called = true;
        self.inner.as_mut().expect("held until dropped").call(function, io);
        self.scale.lock().unwrap().words = self.inner().words().iter().map(Vec::len).sum();
    }
    fn words_version(&self) -> u64 {
        self.inner().words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.inner().words()
    }
}

impl Drop for Weighed {
    fn drop(&mut self) {
        // Not where a call failed: the test fails by that.
        if self.called && let Ok(mut scale) = self.scale.lock() {
            let other = scale.instance.replace(self.inner.take().expect("held until dropped"));
            assert!(other.is_none() || std::thread::panicking(), "two instances of one node instance ran");
        }
    }
}

/// What the node instance of `c`, node `name`, holds over `values` of the world's changes: the
/// words of its bindings after each, and its bytes after the last, what its pipeline held with it
/// dropped before it. `None` where a device it needs cannot be opened.
fn weighed(lib: &Library, name: &str, c: &Node, values: &[World]) -> Option<(Vec<usize>, usize)> {
    let scale = Arc::new(Mutex::new(Scale::default()));
    let (new, said) = (c.new.clone(), scale.clone());
    let new = mr_core::instance_maker(move |k| Box::new(Weighed { inner: Some(new(k)), called: false, scale: said.clone() }));
    let lib = with(lib, name, Node { new, ..c.clone() });
    let g = still_pipeline(&lib, name, true).unwrap_or_else(|why| panic!("{name}: {why}"));
    let (mut p, changing) = changing(&lib, &g, true)?;
    let words = values.iter().map(|value| {
        for (input, element, says) in &changing {
            p.set_input(input, element, says(value)).unwrap();
        }
        p.next_values().unwrap_or_else(|e| panic!("{name}: {e}"));
        scale.lock().unwrap().words
    });
    let words = words.collect();
    drop(p);
    let instance = scale.lock().unwrap().instance.take().unwrap_or_else(|| panic!("{name}: its node instance outlives its pipeline"));
    Some((words, freed::by_dropping(instance)))
}

/// How many times what a node made afresh from the cells now held holds a kept one may, in words
/// of its bindings as in bytes of its own.
const LOOSE: usize = 4;

/// The cells of a window of the world moving on, one cell of it staying, and at last jumping far
/// away, and the changes between: each value the cells arriving and those departing.
fn moving_on() -> (Vec<World>, Vec<World>) {
    const SIDE: i32 = 8;
    const STEP: i32 = 7;
    // As if at random: a regular world shares its parts at one place of a storage's cubes and
    // not at another, and what it takes would say where it lies.
    let material = |c: [i32; 3]| {
        let mut hasher = DefaultHasher::new();
        c.hash(&mut hasher);
        1 + (hasher.finish() % 4) as u32
    };
    let window = |at: i32| -> World {
        let cells = (0..SIDE * SIDE * SIDE).map(|k| [k % SIDE, k / SIDE % SIDE, k / SIDE / SIDE].map(|v| at + v));
        cells.map(|c| (c, material(c))).collect()
    };
    let mut windows: Vec<World> = (-8..8).map(|k| window(k * STEP)).collect();
    windows.push(window(1000));
    let mut values = vec![windows[0].clone()];
    values.extend(windows.windows(2).map(|w| {
        let gone = w[0].keys().filter(|c| !w[1].contains_key(*c)).map(|&c| (c, 0));
        let come = w[1].iter().filter(|c| !w[0].contains_key(c.0)).map(|(&c, &m)| (c, m));
        gone.chain(come).collect()
    }));
    (windows, values)
}

/// Whether node `c`, `name`, keeps state changes reach: a function of it writes its state,
/// and it reads changes of a world itself or, through open functions, what does
/// ([`still_pipeline`]).
fn keeps_changes(lib: &Library, name: &str, c: &Node) -> bool {
    // A wish for a part of a world is of changes too, and holds no cell.
    let reads = |c: &Node| c.inputs.iter().any(|i| changes::said_as(&stood(i)).is_some());
    c.functions.iter().any(FnDecl::writes_state) && {
        let g = still_pipeline(lib, name, true).unwrap_or_else(|why| panic!("{name}: {why}"));
        g.instances.iter().any(|n| reads(&lib.node(&n.node).expect("a node of the library")))
    }
}

/// What node `c`, `name`, holds over the moving window ([`moving_on`]) that departed cells
/// alone ask for: each value after which its words, and each end of the walk (before the jump
/// and after it) where its bytes, are over [`LOOSE`] times those of a node instance given only the
/// cells now held. With the most times it held of each. `None` where a device it needs cannot be
/// opened.
fn departed_held(lib: &Library, name: &str, c: &Node) -> Option<(Vec<String>, [f64; 2])> {
    let (windows, values) = moving_on();
    let (mut wrong, mut most) = (vec![], [0.0f64; 2]);
    let mut hold = |k: usize, unit: usize, kept: usize, afresh: usize| {
        most[unit] = most[unit].max(kept as f64 / afresh.max(1) as f64);
        if kept > LOOSE * afresh {
            wrong.push(format!("{name}, value {k}: {kept} {}, afresh {afresh}", ["words", "bytes"][unit]));
        }
    };
    let (words, jumped) = weighed(lib, name, c, &values)?;
    let (_, walked) = weighed(lib, name, c, &values[..values.len() - 1])?;
    for (k, (&words, cells)) in words.iter().zip(&windows).enumerate() {
        let (afresh, bytes) = weighed(lib, name, c, std::slice::from_ref(cells))?;
        hold(k, 0, words, afresh[0]);
        match windows.len() - k {
            1 => hold(k, 1, jumped, bytes),
            2 => hold(k, 1, walked, bytes),
            _ => {}
        }
    }
    Some((wrong, most))
}

/// Every node keeping state changes reach ([`keeps_changes`]) holds what the cells now held
/// ask for, not what every cell it ever held did ([`departed_held`]).
#[test]
fn a_storage_lets_go_of_the_cells_that_left() {
    // The nodes side by side: each is weighed on the thread its pipelines run on.
    const THREADS: usize = 8;
    let _keep = mr_core::Keep::new();
    // What feeds a node may be a generator, which stands in a pipeline as a technique.
    let shipped = mr_testing::library().into_library();
    let lib = shipped.nodes().iter().fold(shipped.clone(), |lib, (name, make)| with(&lib, name, make()));
    let judged = |(name, make): &(&'static str, mr_core::MakeNode)| {
        let c = make();
        if !keeps_changes(&lib, name, &c) {
            return None;
        }
        let Some((held, [words, bytes])) = departed_held(&lib, name, &c) else {
            eprintln!("SKIPPED {name}: a device it needs cannot be opened");
            return None;
        };
        eprintln!("{name}: at most {words:.2} times the words, {bytes:.2} times the bytes");
        Some(held)
    };
    let next = AtomicUsize::new(0);
    let held: Vec<Vec<String>> = std::thread::scope(|s| {
        let work = || {
            let _keep = mr_core::Keep::new();
            std::iter::from_fn(|| lib.nodes().get(next.fetch_add(1, Ordering::Relaxed))).filter_map(judged).collect::<Vec<_>>()
        };
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("the nodes of a thread")).collect()
    });
    eprintln!("{} nodes compared", held.len());
    let wrong = held.concat();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(!held.is_empty(), "no node keeps state of changes");
}

/// A node giving no words, planted to hold more with every change, is found by its bytes.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn a_node_holding_more_with_every_change_is_found() {
    let _keep = mr_core::Keep::new();
    let lib = mr_testing::library();
    let c = lib.node("exposed_faces").unwrap();
    assert!(keeps_changes(&lib, "exposed_faces", &c));
    let of = c.new.clone();
    let new = mr_core::instance_maker(move |k| {
        // Letting go of nothing: each call it holds eight times the room of one window's cells
        // more.
        let mut ever: Vec<Vec<[u32; 4]>> = vec![];
        mr_testing::around::around(of(k), move |inner, function, io| {
            ever.push(vec![[0; 4]; 8 * 512]);
            inner.call(function, io);
        })
    });
    let (wrong, [words, bytes]) = departed_held(&lib, "exposed_faces", &Node { new, ..c }).expect("on the host");
    assert_eq!(words, 0.0, "it gives no words");
    assert_eq!(wrong.len(), 2, "after the walk and after the jump, {bytes} times the bytes: {wrong:#?}");
}

/// Every node given back what it kept on disk answers as when it makes that anew.
#[test]
fn a_node_given_back_what_it_kept_answers_as_made_anew() {
    let lib = mr_testing::library();
    let wrong: Vec<String> = lib.made().parts.iter().filter_map(|p| scoring::given_back(&lib, p.name, &p.node).err()).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
