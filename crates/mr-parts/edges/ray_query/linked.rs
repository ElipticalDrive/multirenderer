//! The planted plane and mark reader (`mr_testing::edges::ray_query::planted`) in pipelines: a hit
//! holds both parts, either or none, on the CPU and the GPU, apart and fused. Here rather than
//! in the module's unit tests, which may not reach mr-testing (`tests/one_library.rs`); linked
//! against the library as other crates link it (`tests/linked.rs`).
use mr_testing::edges::ray_query::planted::*;
use mr_parts::Fed;
use mr_core::pipeline::{NodeInstance, Part as _, Pipeline};
use mr_testing::{built_in, placed};
use mr_core::{BuiltPipeline, Library, Options, CompiledPipeline};
use std::sync::atomic::Ordering;
use mr_core::pipeline::generic::{Join, Split};
use mr_parts::parts::{
    ChangesVolume, QueryHits, QueryPair, Shading, TrianglesQuery, ViewCamera, VolumeQuery,
};

mr_core::roles! { in { hits, marked, query, rays } out { met, query, rays } }

mr_core::parts! {
    Planted {
        Plane = "planted_plane", Marks = "planted_marks",
        Batch = "planted_batch", Cast = "planted_cast",
        CastAny = "planted_cast_any",
    }
}

const SIZE: [u32; 2] = [16, 12];

fn library() -> Library {
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([(Planted::Plane.name(), mr_core::node_maker(plane)), (Planted::Marks.name(), mr_core::node_maker(reader))]);
    lib
}

/// Where the pipeline's nodes run and how the hits reach the shading. (Code the scalar API
/// builds takes the library's own types, not this test binary's: no fused scalar case.)
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    CpuApart,
    GpuApart,
    GpuFused,
}

const HOWS: [How; 3] = [How::CpuApart, How::GpuApart, How::GpuFused];

/// A query's nodes: the last, which gives it.
type Query = for<'s> fn(&'s Pipeline) -> NodeInstance<'s>;

const PLANE: Query = |s| s.add(Planted::Plane).named("q");
const TRIANGLES: Query = |s| {
    let mesh = s.input("triangles").named("mesh");
    let q = s.add(TrianglesQuery::TriangleQuery).named("q");
    q.triangles(mesh);
    q.instance()
};
/// The plane joined to the triangle query.
const JOINED: Query = |s| {
    let p = PLANE(s).named("p");
    let mesh = s.input("triangles").named("mesh");
    let t = s.add(TrianglesQuery::TriangleQuery).named("t");
    t.triangles(mesh);
    let q = s.add(QueryPair::QueryJoin).named("q");
    q.instance().read_each(In::query, [p.out(Out::query), t.query.into()]);
    q.instance()
};

/// The query `query` feeding the primary rays, through the reader where `marked`; the shading
/// `lit` (reading the orientation) or not; as `how` says. The eye above the plane looks down
/// at it: the lower rows meet it, the upper miss.
fn pipeline(query: Query, lit: bool, marked: bool, how: How) -> BuiltPipeline {
    built_in(&library(), |s| {
        let gpu = matches!(how, How::GpuApart | How::GpuFused).then(|| s.unit(&["gpu"]).named("gpu"));
        let mut view = s.input("camera data").named("view").field("w", 16).field("h", 12);
        view = view.field("x", 0).field("y", 4).field("z", -12).field("tx", 0).field("ty", 0).field("tz", 0);
        if lit {
            view = view.field("lighting", 1);
        }
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let mut world = s.input("world").named("world");
        for (field, value) in WORLD {
            world = world.field(field, value);
        }
        let prim = placed(s.add(QueryHits::Primary).named("prim"), gpu);
        prim.camera(cam.camera);
        prim.view(view);
        let shade = placed(s.add(Shading::FaceShade).named("shade"), gpu);
        let hits = shade.instance().read(In::hits, prim.hits);
        if how == How::GpuFused { hits.fuse() } else { hits.apart() };
        shade.materials(world);
        shade.lights(world);
        shade.sky(world);
        shade.view(view);
        let mut q = query(s);
        if marked {
            let read = s.add(Planted::Marks).named("read");
            read.read(In::marked, q.out(Out::query));
            q = read;
        }
        prim.query(q.out(Out::query));
        s.output(shade.colour).named("image");
    })
}

/// The settings of the world's fields.
const WORLD: [(&str, f64); 12] = [
    ("materials.colours.r", 0.5), ("materials.colours.g", 0.25), ("materials.colours.b", 1.0),
    ("lighting.sky.r", 0.1), ("lighting.sky.g", 0.2), ("lighting.sky.b", 0.3),
    ("lighting.sky.xp", 0.5), ("lighting.sky.xn", 0.5), ("lighting.sky.yp", 0.75),
    ("lighting.sky.yn", 0.25), ("lighting.sky.zp", 0.5), ("lighting.sky.zn", 0.5),
];

/// `g` compiled (builds waited for); `None` where a device does not open here.
fn compiled(g: BuiltPipeline) -> Option<Result<Fed, String>> {
    match CompiledPipeline::compile_with(&g, &library(), Options::default()) {
        Err(e) if mr_testing::unopened(&e) => None,
        Err(e) => Some(Err(mr_core::compile::said(&e))),
        Ok(p) => Some(Ok(Fed::with(p, mr_testing::tests_world()).unwrap_or_else(|e| panic!("{e}")))),
    }
}

/// The image of one run.
fn image(p: &mut Fed) -> std::sync::Arc<[u32]> {
    mr_parts::set_size(p, SIZE).unwrap();
    let out = p.run_once().unwrap_or_else(|e| panic!("{e}"));
    out.into_iter().find(|o| o.name == "image").expect("an image").words
}

/// The parts the edge `edge` (as shown) holds.
fn holds(p: &CompiledPipeline, edge: &str) -> Vec<&'static str> {
    let all: Vec<_> = p.edges().iter().map(|e| (e.edge.clone(), e.parts.clone())).collect();
    all.iter().find(|(e, _)| e == edge).unwrap_or_else(|| panic!("no edge `{edge}`: {all:?}")).1.clone()
}

/// Both parts, either or none: each edge holds what its readers read; the reader keeps the
/// hits marked [`GIVEN`], so the image is the plane's as without it, on every API; the mark is
/// computed only where held.
#[test]
fn a_hit_holds_both_parts_either_or_none() {
    for lit in [false, true] {
        let mut images: Vec<(How, bool, std::sync::Arc<[u32]>)> = vec![];
        for marked in [false, true] {
            for how in HOWS {
                let Some(made) = compiled(pipeline(PLANE, lit, marked, how)) else { continue };
                let mut prog = made.unwrap_or_else(|e| panic!("{how:?}, lit {lit}, marked {marked}: {e}"));
                let shown: Vec<&str> = if lit { vec![mr_parts::edges::ray_query::ORIENTATION] } else { vec![] };
                assert_eq!(holds(&prog, "prim.hits -> shade.hits"), shown, "{how:?}, lit {lit}, marked {marked}");
                let asked: Vec<&str> = shown.iter().copied().chain(marked.then_some(MARK)).collect();
                let first = if marked { "q.query -> read.marked" } else { "q.query -> prim.query" };
                assert_eq!(holds(&prog, first), asked, "{how:?}, lit {lit}, marked {marked}");
                let before = MARKS.load(Ordering::Relaxed);
                images.push((how, marked, image(&mut prog)));
                if how == How::CpuApart {
                    assert_eq!(MARKS.load(Ordering::Relaxed) > before, marked, "lit {lit}, marked {marked}: the mark computed");
                }
            }
        }
        let (how, marked, first) = &images[0];
        assert!(first.chunks(3).any(|c| c != &first[..3]), "lit {lit}: the plane and the sky expected");
        for (other, m, image) in &images[1..] {
            assert!(image == first, "lit {lit}: {other:?} (marked {m}) differs from {how:?} (marked {marked})");
        }
    }
}

/// A reader of the mark bound to the triangle query (which gives none) is refused, as is one
/// bound to a join of the plane and the triangle query (which carries the triangle query's).
#[test]
fn a_reader_of_the_mark_bound_to_a_query_not_giving_it_is_refused() {
    for (query, how, from) in [(TRIANGLES, "reads", "`q`"), (JOINED, "carries to a reader", "`t`")] {
        let Some(made) = compiled(pipeline(query, true, true, How::CpuApart)) else { continue };
        let said = made.err().unwrap_or_else(|| panic!("compiled: the query {from} {how} the mark"));
        assert!(said.contains(&format!("{how} the part(s) {MARK}")) && said.contains(&format!("which {from} does not give on demand")), "{said}");
    }
    assert!(compiled(pipeline(TRIANGLES, true, false, How::CpuApart)).is_some_and(|p| p.is_ok()), "the orientation alone is given");
}

/// A world stored and walked, and a batch of `count` rays cast into it: by the pipeline's one
/// thread, or split over a work group of `members` units of one core each.
fn batch_cast(caster: Planted, count: u32, members: usize) -> BuiltPipeline {
    built_in(&batches(), |s| {
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        store.changes(s.input("world").named("world"));
        let walk = s.add(VolumeQuery::Dda).named("walk");
        walk.volume(store.volume);
        let rays = s.add(Planted::Batch).named("rays").knob("count", count as i32);
        let cast = s.add(caster).named("cast");
        cast.read(In::query, walk.query);
        if members == 0 {
            cast.read(In::rays, rays.out(Out::rays));
            s.output(cast.out(Out::met)).named("met");
            return;
        }
        let units: Vec<_> = (0..members).map(|k| s.unit(&["cpu"]).cores(1).named(&format!("u{k}"))).collect();
        let (split, join) = (s.add(Split), s.add(Join));
        split.whole(rays.out(Out::rays));
        cast.within(s.work_group(&units).named("all")).read(In::rays, split.pieces);
        join.pieces(cast.out(Out::met));
        s.output(join.whole).named("met");
    })
}

fn batches() -> Library {
    let mut lib = library();
    lib.nodes_mut().extend([
        (Planted::Batch.name(), mr_core::node_maker(rays)),
        (Planted::Cast.name(), mr_core::node_maker(|| cast_batch(mr_core::Access::AtOwn))),
        (Planted::CastAny.name(), mr_core::node_maker(|| cast_batch(mr_core::Access::AtAny))),
    ]);
    lib
}

#[test]
fn a_batch_of_rays_split_over_a_work_group_meets_what_it_meets_whole() {
    // Fewer rays than members, none, one share longer than another.
    for count in [0, 1, 2, 1000, 1001] {
        let met = |members: usize, deterministic: bool| {
            let options = Options { deterministic, ..Options::default() };
            let p = CompiledPipeline::compile_with(&batch_cast(Planted::Cast, count, members), &batches(), options);
            let mut p = mr_testing::fed(p.unwrap_or_else(|e| panic!("{e:?}")));
            let met: Vec<Vec<u32>> = (0..3).map(|_| p.run_stored().unwrap_or_else(|f| panic!("{f}"))[0].1.to_vec()).collect();
            for k in 0..members {
                let ran = p.ran_on();
                let unit = ran.iter().find(|r| r.units == [format!("u{k}")]).expect("the unit ran something");
                assert!(unit.calls.iter().any(|c| c.0 == "cast"), "{ran:?}");
            }
            met
        };
        let whole = met(0, false);
        assert_eq!(whole[2].len(), 6 * count as usize);
        assert!(count < 1000 || whole[2].chunks(6).filter(|r| f32::from_bits(r[1]) > 0.0).count() > 100, "the rays meet the world");
        for (members, deterministic) in [(1, false), (2, false), (3, false), (2, true), (3, true)] {
            assert!(met(members, deterministic) == whole, "{count} rays over {members} units, deterministic {deterministic}");
        }
    }
}

/// A piece of a batch reads nothing of its neighbours: a reader asking for more is refused.
#[test]
fn a_reader_of_a_batch_at_any_index_is_refused_in_pieces() {
    let e = CompiledPipeline::refused(&batch_cast(Planted::CastAny, 10, 2), &batches(), Options::default());
    let said: Vec<String> = e.iter().map(|e| e.to_string()).collect();
    assert_eq!(said, ["cast: on work group `all`: `rays` is read at any index, and a piece of `rays` reads nothing of its neighbours"]);
    assert!(CompiledPipeline::refused(&batch_cast(Planted::CastAny, 10, 0), &batches(), Options::default()).is_empty(), "whole, it may");
}
