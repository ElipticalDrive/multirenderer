//! The ray's direction, a part of hits given on demand by whoever casts the rays, through real
//! pipelines: a camera, a triangle asked by the triangle query, primary rays and face shading.
//! Without a reader no edge holds the direction and no built source names it; with one (the
//! reference shading asked for mip levels, which reads it with that feature alone) the hits out
//! of the rays hold it, and no other edge: the rays give it themselves, their query does not.
use mr_testing::recorded;

use mr_core::{BuiltPipeline, CompiledPipeline};
use mr_core::pipeline::{Input, Unit, NodeInstance, Pipeline};
use mr_testing::{built, placed};
use mr_parts::parts::{PicturesLevels, QueryHits, Shading, TrianglesQuery, ViewCamera};

mr_core::roles! { out { camera, colour } }

/// The part's name, as the parts of hits state it.
const DIRECTION: &str = "direction";

/// The scene's inputs and its camera, and the unit the rays and what follows run in.
#[derive(Clone, Copy)]
struct Scene<'s> {
    view: Input<'s>,
    mesh: Input<'s>,
    world: Input<'s>,
    cam: NodeInstance<'s>,
    unit: Option<Unit<'s>>,
}

/// The scene: the eye at the origin looking at `at`, one triangle facing it across the plane
/// z = `z` (wide enough to fill the image).
fn scene(s: &Pipeline, at: [f32; 3], z: f32, gpu: bool) -> Scene<'_> {
    let [tx, ty, tz] = at.map(f64::from);
    let unit = gpu.then(|| s.unit(&["gpu"]));
    let view = [("w", 16.0), ("h", 12.0), ("x", 0.0), ("y", 0.0), ("z", 0.0)]
        .into_iter()
        .chain([("tx", tx), ("ty", ty), ("tz", tz), ("lighting", 1.0)])
        .fold(s.input("camera data").named("view"), |view, (name, v)| view.field(name, v));
    let z = f64::from(z);
    let corners = [("ax", -400.0), ("ay", -400.0), ("az", z), ("bx", 400.0), ("by", -400.0)];
    let mesh = corners
        .into_iter()
        .chain([("bz", z), ("cx", 0.0), ("cy", 400.0), ("cz", z), ("material", 2.0)])
        .fold(s.input("triangles").named("mesh"), |mesh, (name, v)| mesh.field(name, v));
    let world = s.input("world").named("world");
    let cam = s.add(ViewCamera::PinholeCamera).named("cam");
    cam.view(view);
    Scene { view, mesh, world, cam: cam.instance(), unit }
}

/// The rays and their shading: `prim` and `shade`.
fn chain<'s>(s: &'s Pipeline, scene: Scene<'s>) -> (NodeInstance<'s>, NodeInstance<'s>) {
    let tris = s.add(TrianglesQuery::TriangleQuery).named("tris");
    let prim = placed(s.add(QueryHits::Primary).named("prim"), scene.unit);
    let shade = placed(s.add(Shading::FaceShade).named("shade"), scene.unit);
    tris.triangles(scene.mesh);
    prim.camera(scene.cam.out(Out::camera));
    prim.query(tris.query);
    shade.hits(prim.hits);
    shade.materials(scene.world);
    shade.lights(scene.world);
    shade.sky(scene.world);
    prim.view(scene.view);
    shade.view(scene.view);
    (prim.instance(), shade.instance())
}

/// The rays' shading the output `image`.
fn shaded(at: [f32; 3], z: f32, gpu: bool) -> BuiltPipeline {
    built(|s| {
        let (_, shade) = chain(s, scene(s, at, z, gpu));
        s.output(shade.out(Out::colour)).named("image");
    })
}

/// The rays shaded by the reference shading from pictures and their levels, the view asking for
/// mip levels when `asked`.
fn pictured(asked: bool) -> BuiltPipeline {
    built(|s| {
        let scene = scene(s, AT, 10.0, false);
        let view = scene.view.field("textures", 1);
        let view = if asked { view.field("mip_levels", 1) } else { view };
        let tris = s.add(TrianglesQuery::TriangleQuery).named("tris");
        let prim = s.add(QueryHits::Primary).named("prim");
        let levels = s.add(PicturesLevels::PictureLevels).named("levels");
        let shade = s.add(Shading::MaterialShade).named("shade");
        tris.triangles(scene.mesh);
        prim.camera(scene.cam.out(Out::camera));
        prim.query(tris.query);
        prim.view(view);
        levels.pictures(scene.world);
        shade.hits(prim.hits);
        shade.materials(scene.world);
        shade.lights(scene.world);
        shade.sky(scene.world);
        shade.pictures(scene.world);
        shade.levels(levels.levels);
        shade.view(view);
        s.output(shade.colour).named("image");
    })
}

/// The image (r, g, b) of `g`, the parts of each edge holding any and the sources built;
/// `None` where the device does not open here.
fn shown(g: &BuiltPipeline) -> Option<recorded::Shown> {
    recorded::image(g, [16, 12], mr_testing::world_of(mr_testing::tests_world(), None), |_| ())
}

/// Ahead, aslant: the eye looking along +z and up the slope 1/2.
const AT: [f32; 3] = [0.0, 5.0, 10.0];

#[test]
fn without_a_reader_nothing_holds_or_names_the_direction() {
    for gpu in [false, true] {
        let Some((_, edges, built)) = shown(&shaded(AT, 10.0, gpu)) else {
            eprintln!("gpu {gpu}: no device, skipped");
            continue;
        };
        assert!(!built.is_empty(), "gpu {gpu}: nothing built");
        assert!(edges.iter().all(|(_, p)| !p.contains(&DIRECTION)), "gpu {gpu}: {edges:?}");
        let all = built.join("\n");
        for trace in [DIRECTION, "Direction", "h.dx", "out.dx"] {
            assert!(!all.contains(trace), "gpu {gpu}: `{trace}` in a built source:\n{all}");
        }
    }
}

#[test]
fn a_reader_has_it_held_from_the_rays_alone() {
    for asked in [false, true] {
        let g = pictured(asked);
        let p = CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}\n{g}"));
        let held: Vec<_> = p.edges().iter().filter(|e| e.parts.contains(&DIRECTION)).map(|e| e.edge.as_str()).collect();
        let want: &[&str] = if asked { &["prim.hits -> shade.hits"] } else { &[] };
        assert_eq!(held, want, "mip levels asked: {asked}");
    }
}
