//! A hit's orientation, a part of hits given on demand, through the real pipelines: a camera, a
//! mesh asked by the triangle query, primary rays and face shading (which reads the orientation
//! only with lighting). Unlit, nothing holds or computes it: no edge holds it, the built code
//! (the scalar build's Rust, the WGSL) names only the narrow hit. Lit, it is held exactly on the edges leading to the shading that reads
//! it, and a gate carries three words a pixel more. A sloped triangle's hits give its real unit
//! normal, turned towards the eye, on every API (the node object, WGSL, the reference); voxel
//! hits give the axis of the face entered. Names no part: the pipelines do.
use mr_testing::{recorded, unopened};

use mr_core::{BuiltPipeline, Options, CompiledPipeline};
use mr_testing::Running;
use mr_core::pipeline::{Edge, Gate, Input, Unit, NodeInstance, Pipeline};
use mr_testing::{built, placed, show};
use mr_parts::parts::{QueryHits, Shading, TrianglesQuery, ViewCamera};

mr_core::roles! { in { hits } out { camera, hits } }

const SIZE: [u32; 2] = [16, 12];
const PIXELS: u64 = (SIZE[0] * SIZE[1]) as u64;


// ---- The pipelines.

/// Where the pipeline's nodes run and how the hits reach the shading.
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    CpuApart,
    CpuFused,
    GpuApart,
    GpuFused,
}

const HOWS: [How; 4] = [How::CpuApart, How::CpuFused, How::GpuApart, How::GpuFused];

/// The eye 12 in front of a sloped triangle, looking at it along +z. The triangle a (-8,-8,-2),
/// b (8,-8,2), c (0,8,3): n = (b - a) x (c - a) = (16,0,4) x (8,16,5) = (-64, -48, 256); the
/// eye's rays go along about +z, n . d > 0: they meet it from behind n, so its hits' orientation
/// is -n / |n| = (64, 48, -256) / sqrt 71936, about (0.2386, 0.1790, -0.9545).
/// The camera's pose, of `view` and of `plain` alike.
const POSE: [(&str, i32); 8] =
    [("w", 16), ("h", 12), ("x", 0), ("y", 0), ("z", -12), ("tx", 0), ("ty", 0), ("tz", 0)];

/// The triangle's corners and material.
const TRIANGLE: [(&str, i32); 10] = [
    ("ax", -8),
    ("ay", -8),
    ("az", -2),
    ("bx", 8),
    ("by", -8),
    ("bz", 2),
    ("cx", 0),
    ("cy", 8),
    ("cz", 3),
    ("material", 6),
];

/// The scene's inputs and its camera, the unit the rays and the shading run in, and how.
#[derive(Clone, Copy)]
struct Scene<'s> {
    view: Input<'s>,
    mesh: Input<'s>,
    world: Input<'s>,
    cam: NodeInstance<'s>,
    unit: Option<Unit<'s>>,
    how: How,
}

impl<'s> Scene<'s> {
    /// Marks `e` `fuse` or `apart`, as `how` says.
    fn mark(self, e: Edge<'s>) {
        match self.how {
            How::CpuFused | How::GpuFused => e.fuse(),
            How::CpuApart | How::GpuApart => e.apart(),
        };
    }
}

/// The input node `name` of views at the camera's pose.
fn view_at<'s>(s: &'s Pipeline, name: &str) -> Input<'s> {
    let view = s.input("camera data").named(name);
    POSE.iter().fold(view, |view, &(field, v)| view.field(field, v))
}

/// The pipeline `body` adds to the scene, as `how` says: on the GPU its unit `gpu` for the rays
/// and the shading (the triangle query's open function compiled into the rays with its state);
/// `lit`: the view requests lighting.
fn scened(how: How, lit: bool, body: impl for<'s> FnOnce(&'s Pipeline, Scene<'s>)) -> BuiltPipeline {
    built(|s| {
        let unit = matches!(how, How::GpuApart | How::GpuFused).then(|| s.unit(&["gpu"]));
        let view = view_at(s, "view");
        if lit {
            view.field("lighting", 1);
        }
        let mesh = s.input("triangles").named("mesh");
        TRIANGLE.iter().fold(mesh, |mesh, &(field, v)| mesh.field(field, v));
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let world = s.input("world").named("world");
        body(s, Scene { view, mesh, world, cam: cam.instance(), unit, how });
    })
}

/// The orientation the scene's hits give, each coordinate rounded once to f32.
fn sloped() -> [f32; 3] {
    [64.0, 48.0, -256.0].map(|c: f64| (c / 71936f64.sqrt()) as f32)
}



/// One chain: the triangle query, primary rays, face shading, the hits' edge given to `hits`;
/// the output `image`. Returns the rays.
fn chain<'s>(s: &'s Pipeline, scene: Scene<'s>, hits: impl FnOnce(Edge<'s>)) -> NodeInstance<'s> {
    let tris = s.add(TrianglesQuery::TriangleQuery).named("tris");
    let prim = placed(s.add(QueryHits::Primary).named("prim"), scene.unit);
    let shade = placed(s.add(Shading::FaceShade).named("shade"), scene.unit);
    tris.triangles(scene.mesh);
    prim.camera(scene.cam.out(Out::camera));
    prim.query(tris.query);
    hits(shade.instance().read(In::hits, prim.hits));
    shade.materials(scene.world);
    shade.lights(scene.world);
    shade.sky(scene.world);
    prim.view(scene.view);
    shade.view(scene.view);
    s.output(shade.colour).named("image");
    prim.instance()
}

/// [`chain`] in the scene, as `how` says; `lit`: the shading's view requesting the feature
/// lighting (the shading reads the orientation), else not.
fn one_chain(how: How, lit: bool) -> BuiltPipeline {
    scened(how, lit, |s, scene| {
        chain(s, scene, |e| scene.mark(e));
    })
}

/// `g` compiled (builds waited for), its world inputs fed, the sources built for it; `None`
/// where a device does not open here.
fn compiled(g: &BuiltPipeline) -> Option<(Running, Vec<String>)> {
    let sources = recorded::Sources::default();
    let p = {
        let lib = recorded::library(&sources);
        mr_testing::made(&mr_testing::holding(g, &lib, mr_testing::tests_world()), &lib, Options::default())?
    };
    Some((mr_testing::running(p), std::mem::take(&mut *sources.lock().unwrap())))
}

/// Each output's words of one run, by name.
fn run(p: &mut Running) -> Vec<(String, Vec<u32>)> {
    mr_parts::set_size(p, SIZE).unwrap();
    let mut out: Vec<_> = p.run_once().unwrap_or_else(|e| panic!("{e}")).into_iter().map(|o| (o.name, o.words.to_vec())).collect();
    out.sort();
    out
}

fn output(f: &[(String, Vec<u32>)], name: &str) -> Vec<u32> {
    f.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no output {name}")).1.clone()
}

/// The parts each edge of `p` holds, by the edge as shown (`A.x -> B.y`).
fn holds(p: &CompiledPipeline, edge: &str) -> Vec<&'static str> {
    let all: Vec<_> = p.edges().iter().map(|e| (e.edge.clone(), e.parts.clone())).collect();
    all.iter().find(|(e, _)| e == edge).unwrap_or_else(|| panic!("no edge `{edge}`: {all:?}")).1.clone()
}

/// What only code holding the orientation names: the wide hit (WGSL `Hit_orientation` and its
/// fields; the scalar build's element functions of that holding, naming it).
const WIDE: &[&str] = &["Hit_orientation", "nx", "Orientation"];

// ---- The tests.

#[test]
fn unlit_nothing_holds_or_computes_the_orientation() {
    let mut images = vec![];
    for how in HOWS {
        let Some((mut prog, sources)) = compiled(&one_chain(how, false)) else {
            eprintln!("{how:?}: no GPU, skipped");
            continue;
        };
        let f = run(&mut prog);
        assert!(prog.edges().iter().all(|e| e.parts.is_empty()), "{how:?}: {:?}", prog.edges().iter().map(|e| e.to_string()).collect::<Vec<_>>());
        let all = sources.join("\n");
        for trace in WIDE {
            assert!(!all.contains(trace), "{how:?}: `{trace}` in a built source:\n{all}");
        }
        match how {
            How::CpuApart => {}
            How::CpuFused => assert!(all.contains("::hits(") && all.contains("::colour("), "{how:?}: no scalar build:\n{all}"),
            How::GpuApart | How::GpuFused => assert!(all.contains("struct Hit "), "{how:?}:\n{all}"),
        }
        images.push((how, output(&f, "image")));
    }
    for (how, image) in &images[1..] {
        assert!(*image == images[0].1, "{how:?}: unlit run differs from {:?}", images[0].0);
    }
}

/// How many of the inputs a node may go without the one call of `function` in `built` is given.
fn given(built: &str, function: &str) -> usize {
    let [_, call] = built.split(function).collect::<Vec<_>>()[..] else { panic!("one call of {function}:\n{built}") };
    call.lines().next().map_or(0, |line| line.matches("Some(").count())
}

/// Lit, the shading is given the lights and the sky.
#[test]
fn lit_it_is_held_and_built_only_where_read() {
    let mut images = vec![];
    for how in HOWS {
        let Some((mut prog, sources)) = compiled(&one_chain(how, true)) else {
            eprintln!("{how:?}: no GPU, skipped");
            continue;
        };
        let f = run(&mut prog);
        assert_eq!(holds(&prog, "tris.query -> prim.query"), ["orientation"], "{how:?}");
        assert_eq!(holds(&prog, "prim.hits -> shade.hits"), ["orientation"], "{how:?}");
        let all = sources.join("\n");
        match how {
            How::CpuApart => {}
            How::CpuFused => assert!(all.contains("parts::Orientation") && given(&all, "::colour(") >= 2, "{how:?}:\n{all}"),
            How::GpuApart | How::GpuFused => assert!(all.contains("Hit_orientation"), "{how:?}:\n{all}"),
        }
        images.push((how, output(&f, "image")));
    }
    for (how, image) in &images[1..] {
        assert!(*image == images[0].1, "{how:?}: lit run differs from {:?}", images[0].0);
    }
}

/// Two chains from one mesh: `tris` to `shade`, which reads the orientation (lit, the scene's
/// view requesting lighting), and `lens` to `flat`, which does not (unlit: its rays and shading
/// over a view of the same pose requesting nothing).
fn branches(how: How) -> BuiltPipeline {
    scened(how, true, |s, scene| {
        let plain = view_at(s, "plain");
        let tris = s.add(TrianglesQuery::TriangleQuery).named("tris");
        let prim = placed(s.add(QueryHits::Primary).named("prim"), scene.unit);
        let shade = placed(s.add(Shading::FaceShade).named("shade"), scene.unit);
        let lens = s.add(TrianglesQuery::TriangleQuery).named("lens");
        let rays = placed(s.add(QueryHits::Primary).named("rays"), scene.unit);
        let flat = placed(s.add(Shading::FaceShade).named("flat"), scene.unit);
        tris.triangles(scene.mesh);
        lens.triangles(scene.mesh);
        prim.camera(scene.cam.out(Out::camera));
        rays.camera(scene.cam.out(Out::camera));
        prim.query(tris.query);
        rays.query(lens.query);
        scene.mark(shade.instance().read(In::hits, prim.hits));
        scene.mark(flat.instance().read(In::hits, rays.hits));
        shade.materials(scene.world);
        flat.materials(scene.world);
        for shade in [shade, flat] {
            shade.lights(scene.world);
            shade.sky(scene.world);
        }
        prim.view(scene.view);
        rays.view(plain);
        shade.view(scene.view);
        flat.view(plain);
        s.output(shade.colour).named("image");
        s.output(flat.colour).named("flat");
    })
}

#[test]
fn read_on_one_branch_it_is_held_on_the_edges_leading_there_only() {
    let mut seen = vec![];
    for how in HOWS {
        let Some((mut prog, _)) = compiled(&branches(how)) else { continue };
        let f = run(&mut prog);
        assert_eq!(holds(&prog, "tris.query -> prim.query"), ["orientation"], "{how:?}");
        assert_eq!(holds(&prog, "prim.hits -> shade.hits"), ["orientation"], "{how:?}");
        assert!(holds(&prog, "lens.query -> rays.query").is_empty(), "{how:?}");
        assert!(holds(&prog, "rays.hits -> flat.hits").is_empty(), "{how:?}");
        seen.push((how, f));
    }
    for (how, f) in &seen[1..] {
        assert!(*f == seen[0].1, "{how:?}: runs differ from {:?}", seen[0].0);
    }
}

#[test]
fn a_gate_on_the_hits_carries_the_orientation_only_where_read() {
    let relayed = |lit: bool| {
        let gated = scened(How::CpuApart, lit, |s, scene| {
            chain(s, scene, |e| {
                e.gate(Gate::default().knob("piece", 100_000_000));
            });
        });
        let (mut prog, _) = compiled(&gated).unwrap();
        let before = prog.traffic().relayed();
        for _ in 0..3 {
            run(&mut prog);
        }
        prog.traffic().relayed() - before
    };
    let (narrow, wide) = (relayed(false), relayed(true));
    assert_eq!(wide - narrow, 3 * 3 * PIXELS * 4, "three words a hit more read: {narrow} against {wide}");
}

/// The hits of `body` with `output hits = prim.hits` as `how` says: the output asks every part,
/// so each holds t, cell, the orientation, any part declared after it, and the material last.
fn hits(
    how: How,
    body: impl for<'s> FnOnce(&'s Pipeline, Scene<'s>) -> NodeInstance<'s>,
) -> Option<Vec<Vec<u32>>> {
    let asked = scened(how, false, |s, scene| {
        let prim = body(s, scene);
        s.output(prim.out(Out::hits)).named("hits");
    });
    let (mut prog, _) = compiled(&asked)?;
    let f = run(&mut prog);
    let words = output(&f, "hits");
    Some(words.chunks(words.len() / PIXELS as usize).map(<[u32]>::to_vec).collect())
}

/// A hit's material: its last word.
fn material(h: &[u32]) -> u32 {
    h[h.len() - 1]
}

fn orientation(h: &[u32]) -> [f32; 3] {
    [h[4], h[5], h[6]].map(f32::from_bits)
}

#[test]
fn a_sloped_triangle_gives_its_real_orientation_on_every_api() {
    let want = sloped();
    let reference = hits(How::CpuApart, |s, scene| {
        let tris = s.add(TrianglesQuery::TriangleWalk).named("tris");
        let prim = s.add(QueryHits::PixelRays).named("prim");
        tris.triangles(scene.mesh);
        prim.camera(scene.cam.out(Out::camera));
        prim.query(tris.query);
        prim.view(scene.view);
        prim.instance()
    });
    let mut cases: Vec<(String, Vec<Vec<u32>>)> = vec![("reference".into(), reference.unwrap())];
    for how in [How::CpuApart, How::GpuApart] {
        if let Some(h) = hits(how, |s, scene| chain(s, scene, |e| scene.mark(e))) {
            cases.push((format!("{how:?}"), h));
        }
    }
    for (name, hits) in &cases {
        let met: Vec<_> = hits.iter().filter(|h| material(h) == 6).collect();
        assert!(met.len() as u64 > PIXELS / 3, "{name}: the triangle met by {} pixels", met.len());
        for h in met {
            let got = orientation(h);
            let steps = (0..3).map(|k| mr_core::math::rounding_steps(got[k], want[k])).max().unwrap();
            // The reference in f64, rounded once: exact; f32 code within rounding steps.
            let most = if name == "reference" { 0 } else { 4 };
            assert!(steps <= most, "{name}: {got:?}, expected {want:?} ({steps} steps)");
        }
        // Misses hold no orientation.
        assert!(hits.iter().filter(|h| material(h) == 0).all(|h| orientation(h) == [0.0; 3]), "{name}");
    }
}

#[test]
fn voxel_hits_give_the_axis_of_the_face_entered() {
    for name in ["plain", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"] {
        let mut g = mr_testing::pipeline(name);
        show(&mut g, "hits", "prim.hits");
        let mut prog = match CompiledPipeline::compile(&g, &mr_parts::library()) {
            Ok(p) => mr_testing::running(p),
            Err(e) if unopened(&e) => continue,
            Err(e) => panic!("{name}: {e:?}"),
        };
        let f = run(&mut prog);
        let hits = output(&f, "hits");
        let hits: Vec<&[u32]> = hits.chunks(hits.len() / PIXELS as usize).collect();
        assert!(hits.iter().any(|h| material(h) != 0), "{name}: nothing hit");
        for h in hits.iter().filter(|h| material(h) != 0) {
            let n = orientation(h);
            let axes = n.iter().filter(|c| **c != 0.0).count();
            assert!(axes <= 1 && n.iter().all(|c| [0.0, 1.0, -1.0].contains(c)), "{name}: {n:?}");
        }
    }
}
