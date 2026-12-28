//! How far the camera's ray goes, a light reaches a point and a ray gathers media, each held by one
//! node instance (`farthest_seen`, `farthest_shadow` and `farthest_media`): what stands beyond the
//! first is not seen, behind what lets light through either, beyond the second it shadows nothing,
//! beyond the third no medium is seen, in every technique as in its reference; at the upper end of
//! the second every storage and walk of cells still answers rightly and its rays end; one set while
//! running shows as compiled at its value; and a setting of the name the view had for one is
//! refused.
use mr_core::{Options, CompiledPipeline};
use mr_testing::{all_on_gpu, built, compiled, run_stored, link, on_gpu, set_field, pipeline_fed, unopened};
use mr_testing::parts::{
    ChangesQuery, ChangesVolume, LightReaches, LightShares, Nodes, QueryHits, ShareSamples, ViewCamera,
    VolumeQuery,
};

mr_core::roles! { in { camera, changes, hits, light_reach, lights, query, view, volume } out { query, share, changes, volume } }

const SCREEN: [u32; 2] = [64, 40];

/// The cells of a wall across the x axis, its lower half, and one behind the points asked, so the
/// bounds span both.
fn far_wall() -> Vec<([i32; 3], u16)> {
    let wall = (-8..0).flat_map(|y| (-8..8).map(move |z| ([1200, y, z], 1)));
    wall.chain([([-20, -1, 0], 1)]).collect()
}

/// What of the cells and lights of a world is fed: the far wall under one light along the x axis.
fn feed(path: &str) -> Option<mr_parts::NewFeed> {
    match path {
        "volume" => Some(|_| {
            let mut cells = Some(far_wall());
            Box::new(move || cells.take().unwrap_or_default().into_iter().flat_map(|([x, y, z], m)| [x as u32, y as u32, z as u32, m.into()]).collect())
        }),
        "lighting.lights" => Some(|_| {
            let numbers = [1.0f32, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0].into_iter().chain([0.0; 11]);
            let words: Vec<u32> = std::iter::once(1).chain(numbers.map(f32::to_bits)).collect();
            Box::new(move || words.clone())
        }),
        _ => None,
    }
}

/// What makes the cells into what a query takes (none: the changes as they are), the port, the query.
type Way = (Option<Nodes>, (In, Out), Nodes);

/// The share `technique` finds of the light at points up to 12 each side of the origin, its rays
/// going `way`, the light reaching as far as `reach`; none where no device opens or runs it.
fn shares(lib: &mr_core::Library, technique: Nodes, way: Way, reach: f64, gpu: bool) -> Option<Vec<f32>> {
    let (store, (taken, given), query) = way;
    let mut g = built(|s| {
        let view = s.input("camera data").named("view").field("w", 64).field("h", 40);
        let world = s.input("world").named("world");
        let (cam, walk, prim) = (s.add(ViewCamera::PinholeCamera).named("cam"), s.add(query).named("walk"), s.add(QueryHits::Primary).named("prim"));
        let (share, read) = (s.add(technique).named("share"), s.add(ShareSamples::ShareProbe).named("read"));
        cam.view(view);
        match store {
            Some(store) => {
                let store = s.add(store).named("store");
                store.read(In::changes, world);
                walk.read(taken, store.out(given));
            }
            None => _ = walk.read(taken, world),
        }
        prim.camera(cam.camera);
        prim.query(walk.out(Out::query));
        prim.view(view);
        share.read(In::hits, prim.hits);
        share.read(In::view, view);
        share.read(In::camera, cam.camera);
        share.read(In::lights, world);
        share.read(In::light_reach, s.add(LightReaches::FarthestShadow).named("light_reach").knob("distance", reach).light_reach);
        share.read(In::query, walk.out(Out::query));
        read.share(share.out(Out::share));
        read.view(view);
        s.output(read.samples).named("samples");
    });
    mr_testing::instance_mut(&mut g, "read").knobs.push(("lights".into(), 1.0));
    if gpu {
        on_gpu(&mut g, |n| ["walk", "share", "read"].contains(&n.id.as_str()));
    }
    let options = Options::default();
    let p = match CompiledPipeline::compile_with(&g, lib, options) {
        // A storage read by the CPU alone.
        Err(e) if unopened(&e) || gpu && e.iter().any(|e| e.why == mr_core::Why::Unfit) => return None,
        p => p.unwrap_or_else(|e| panic!("{technique:?} by {way:?}, gpu {gpu}: {e:?}")),
    };
    let mut p = fed(p, feed);
    let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(run_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
    Some(words.as_chunks::<4>().0.iter().map(|w| f32::from_bits(w[0])).collect())
}

const VOLUME: (In, Out) = (In::volume, Out::volume);

const PLAIN: Way = (Some(Nodes::ChangesVolume(ChangesVolume::DenseGrid)), VOLUME, Nodes::VolumeQuery(VolumeQuery::BruteWalk));

/// The shares behind the wall by the plain search of the cells: of points within 12 each side,
/// those with y from -8 to 0 and z from -8 to 8 hidden, 2 in 9.
fn hidden(lib: &mr_core::Library, reach: f64) -> Vec<f32> {
    let want = shares(lib, Nodes::LightShares(LightShares::LightRays), PLAIN, reach, false).expect("the CPU");
    let part = want.iter().filter(|&&s| s == 0.0).count() as f64 / want.len() as f64;
    assert!((part - 2.0 / 9.0).abs() < 0.03, "{part} hidden at {reach}");
    want
}

/// Where `got` is not `want` but at a few rays grazing the wall's edge.
fn off(got: &[f32], want: &[f32]) -> bool {
    got.iter().zip(want).filter(|(a, b)| a == b).count() * 1000 < want.len() * 995
}

#[test]
fn a_wall_beyond_the_light_s_reach_shadows_nothing() {
    let _keep = mr_core::Keep::new();
    let lib = mr_testing::library();
    let want = hidden(&lib, 2000.0);
    for (technique, gpu) in [(Nodes::LightShares(LightShares::LightRays), false), (Nodes::LightShares(LightShares::LightRays), true)] {
        let of = |reach| shares(&lib, technique, (Some(Nodes::ChangesVolume(ChangesVolume::DenseGrid)), VOLUME, Nodes::VolumeQuery(VolumeQuery::Dda)), reach, gpu);
        let (Some(near), Some(far)) = (of(1000.0), of(2000.0)) else { continue };
        assert!(near.iter().all(|&s| s == 1.0), "{technique:?}, gpu {gpu}: shadowed from beyond the reach");
        assert!(!off(&far, &want), "{technique:?}, gpu {gpu}: not shadowed within the reach");
    }
}

/// Every storage, walk and query of cells, on the CPU and the GPU, answers rays as long as the knob
/// allows as the plain search of the cells does, and the rays past the wall end.
#[test]
fn the_longest_rays_meet_what_stands_far_and_end() {
    let _keep = mr_core::Keep::new();
    let lib = mr_testing::library();
    let made = lib.made();
    let alike = |of: Nodes| {
        let ty = made.type_name(made.part(of.name()).expect("listed")).expect("typed");
        let all = made.of_type(ty).filter(|p| matches!(p.meaning, Some(mr_core::Meaning::Compared | mr_core::Meaning::Reference)));
        all.map(|p| p.name.parse::<Nodes>().unwrap()).collect::<Vec<_>>()
    };
    let mut ways: Vec<Way> = vec![];
    ways.extend(alike(Nodes::ChangesVolume(ChangesVolume::DenseGrid)).into_iter().map(|s| (Some(s), VOLUME, Nodes::VolumeQuery(VolumeQuery::Dda))));
    ways.extend(alike(Nodes::VolumeQuery(VolumeQuery::Dda)).into_iter().map(|q| (Some(Nodes::ChangesVolume(ChangesVolume::DenseGrid)), VOLUME, q)));
    ways.extend(alike(Nodes::ChangesQuery(ChangesQuery::CellWalk)).into_iter().map(|q| (None, (In::changes, Out::changes), q)));
    let want = hidden(&lib, 65536.0);
    let mut wrong = vec![];
    for way in ways {
        let apis = &made.part(way.2.name()).expect("listed").node.functions;
        for (api, gpu) in [("scalar", false), ("wgsl", true)] {
            if !apis.iter().any(|f| f.domain == mr_core::Domain::Open && f.apis.contains(&api)) {
                continue;
            }
            let Some(got) = shares(&lib, Nodes::LightShares(LightShares::LightRays), way, 65536.0, gpu) else { continue };
            if off(&got, &want) {
                wrong.push(format!("{way:?} {api}: {} of {} hidden", got.iter().filter(|&&s| s == 0.0).count(), got.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `p` fed the tests' world, its parts given by `feed`.
pub(super) fn fed(p: CompiledPipeline, feed: fn(&str) -> Option<mr_parts::NewFeed>) -> mr_parts::Fed {
    let mut all = mr_parts::worlds();
    all.retain(|w| w.0 == mr_testing::tests_world());
    all[0].1.feed = feed;
    let chosen: Vec<_> = p.inputs().iter().map(|i| (i.0.clone(), all[0].0.to_string())).collect();
    let feeder = mr_parts::Feeder::among(&all, &p.inputs(), &chosen).unwrap_or_else(|e| panic!("{e}"));
    mr_parts::Fed::of(p, feeder)
}

/// The feed of the tests' world, in a medium as it states, whose pillars let half the light
/// through.
pub(super) fn panes(path: &str) -> Option<mr_parts::NewFeed> {
    match path {
        "materials.transmission" => Some(|_| Box::new(|| [0.0, 0.0, 0.5, 0.0, 0.0, 0.0f32].map(f32::to_bits).to_vec())),
        _ => {
            let worlds = mr_parts::worlds();
            (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path)
        }
    }
}

/// The picture of the renderer of `name` with `fields` of its view set, media seen up to `reach`
/// and `parts` in the place of nodes', of [`panes`].
fn picture(name: &str, fields: &[(&str, f64)], reach: f64, parts: &[(&str, &str)], gpu: bool) -> Option<Vec<f32>> {
    let mut g = pipeline_fed(name);
    fields.iter().for_each(|&(f, v)| set_field(&mut g, "view", f, Some(v)));
    mr_testing::instance_mut(&mut g, "media_reach").knobs.push(("distance".into(), reach));
    if parts.iter().any(|p| p.0 == "shade") {
        g.edges.extend([link("view_reach.view_reach", "shade.view_reach"), link("media_reach.media_reach", "shade.media_reach"), link("walk.query", "shade.query"), link("world", "shade.transmission"), link("world", "share.transmission"), link("shafts.stretch", "shade.stretch")]);
    }
    parts.iter().for_each(|&(instance, part)| mr_testing::instance_mut(&mut g, instance).node = part.into());
    if gpu {
        all_on_gpu(&mut g);
    }
    let options = Options::default();
    let p = compiled(&g, &mr_testing::library(), options)?.unwrap_or_else(|e| panic!("{name} {parts:?}: {e:?}"));
    let mut p = fed(p, panes);
    let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(run_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
    Some(words.into_iter().map(f32::from_bits).collect())
}

/// How far two pictures lie apart at most.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

/// Media end at the knob's distance for the walk before the first surface and the shading behind
/// it, each as its reference has it, on the CPU and the GPU.
#[test]
fn media_beyond_their_reach_are_not_seen() {
    let _keep = mr_core::Keep::new();
    for between in [0.0, 1.0] {
        let at = |reach: f64| {
            let fields = [("media", 1.0), ("transparency", 1.0), ("media_between_surfaces", between)];
            let of = |shade, seen| picture("spine-lit-medium", &fields, reach, &[("shade", shade), ("seen", seen)], false).expect("the CPU");
            let (technique, reference) = (of("lit_shade", "through_media"), of("lit_reference", "through_media_reference"));
            let off = apart(&technique, &reference);
            assert!(off < 1.0 / 4096.0, "between surfaces {between} at {reach}: {off} off the references");
            technique
        };
        let far = at(128.0);
        assert!(apart(&at(8.0), &far) > 1.0 / 64.0, "between surfaces {between}: the reach changes nothing");
        at(65536.0);
    }
    let of = |reach, gpu| picture("spine-lit-medium", &[("media", 1.0)], reach, &[], gpu);
    let near = of(8.0, false).expect("the CPU");
    assert!(apart(&near, &of(128.0, false).expect("the CPU")) > 1.0 / 64.0, "the reach changes nothing");
    if let Some(gpu) = of(8.0, true) {
        assert!(apart(&near, &gpu) < 1.0 / 4096.0, "the GPU {} off the CPU", apart(&near, &gpu));
    }
}

/// The cells of a wall across the x axis 1200 from the origin, and behind the eye a cell; with `PANE` a
/// pane right before the eye letting all light through.
fn wall_behind<const PANE: bool>(path: &str) -> Option<mr_parts::NewFeed> {
    match path {
        "volume" => Some(|_| {
            let wall = (-16..16).flat_map(|y| (-24..24).map(move |z| ([1200, y, z], 1)));
            let pane = (-2..2).flat_map(|y| (-2..2).map(move |z| ([2, y, z], 2))).filter(|_| PANE);
            let mut cells = Some(wall.chain(pane).chain([([-20, 0, 0], 1)]).collect::<Vec<([i32; 3], u32)>>());
            Box::new(move || cells.take().unwrap_or_default().into_iter().flat_map(|([x, y, z], m)| [x as u32, y as u32, z as u32, m]).collect())
        }),
        "materials.transmission" => Some(|_| Box::new(|| [0.0, 1.0f32].map(f32::to_bits).to_vec())),
        _ => {
            let worlds = mr_parts::worlds();
            (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path)
        }
    }
}

/// The picture of the pipeline `g`, the camera at the origin looking along x at the wall alone, its
/// rays reaching `reach`; none where no device opens.
fn along_x(g: &mr_core::BuiltPipeline, reach: f64, feed: fn(&str) -> Option<mr_parts::NewFeed>) -> Option<Vec<[f32; 3]>> {
    let mut g = g.clone();
    for (field, value) in [("x", 0.0), ("y", 0.5), ("z", 0.5), ("tx", 1200.0), ("ty", 0.5), ("tz", 0.5), ("fov", 1.0), ("shift", 0.0)] {
        set_field(&mut g, "view", field, Some(value));
    }
    mr_testing::instance_mut(&mut g, "view_reach").knobs.push(("distance".into(), reach));
    let options = Options::default();
    let p = compiled(&g, &mr_testing::library(), options)?.unwrap_or_else(|e| panic!("{e:?}"));
    let mut p = fed(p, feed);
    let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(run_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
    Some(words.as_chunks::<3>().0.iter().map(|c| c.map(f32::from_bits)).collect())
}

/// Behind a pane letting all light through a wall 1200 away is seen by rays reaching 2000 as with no
/// pane, and not by rays reaching 1000: the sky alone.
#[test]
fn a_wall_behind_a_pane_is_seen_as_far_as_the_view_reaches() {
    let _keep = mr_core::Keep::new();
    for shade in ["lit_reference", "lit_shade"] {
        let mut g = pipeline_fed("spine-transparency view.transparency=1");
        mr_testing::instance_mut(&mut g, "shade").node = shade.into();
        let of = |reach, feed| along_x(&g, reach, feed).expect("the CPU");
        let sky = of(1000.0, wall_behind::<false>);
        assert!(sky.iter().all(|c| *c == sky[0]), "{shade}: the sky alone");
        let near = of(1000.0, wall_behind::<true>);
        assert!(near == sky, "{shade}: seen from beyond the reach: {:?}, not {:?}", near[0], sky[0]);
        let (bare, through) = (of(2000.0, wall_behind::<false>), of(2000.0, wall_behind::<true>));
        assert!(bare.iter().all(|c| *c != sky[0]), "{shade}: the wall fills the picture");
        let off = bare.iter().zip(&through).filter(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 1.0e-3)).count();
        assert_eq!(off, 0, "{shade}: not seen through the pane as without it");
    }
}

/// How far the camera's rays go is one knob for every way of finding what a pixel sees: a wall 1200
/// away is not there at 1000 and fills the picture at 2000.
#[test]
fn a_wall_is_seen_as_far_as_the_view_reaches_by_every_way_of_hits() {
    let _keep = mr_core::Keep::new();
    let mut ways: Vec<String> = ["reference", "faces", "cells-hardware", "discover", "discover disc=quarter_rays", "spine prim=jittered_rays"].map(String::from).to_vec();
    ways.extend(["face_rays", "hardware_face_raster raster.place=gpu", "face_raster raster.place=gpu"].map(|c| format!("faces raster={c}")));
    ways.push("plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu".into());
    let all: Vec<_> = ways.iter().map(|way| (way.clone(), mr_testing::handed(pipeline_fed(way)))).collect();
    let mut wrong = vec![];
    for (way, g) in &all {
        let [Some(near), Some(far)] = [1000.0, 2000.0].map(|reach| along_x(g, reach, wall_behind::<false>)) else { continue };
        let sky = near[0];
        let found = far.iter().filter(|c| **c != sky).count();
        if near.iter().any(|c| *c != sky) || found < far.len() {
            wrong.push(format!("{way}: {} of {} seen at 1000, {found} at 2000", near.iter().filter(|c| **c != sky).count(), far.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A reach set while running gives the picture of the pipeline compiled at its value, on the CPU
/// and the GPU, and another than before.
#[test]
fn a_reach_set_while_running_shows_as_compiled_at_its_value() {
    let _keep = mr_core::Keep::new();
    for (holder, near) in [("view_reach", 20.0), ("light_reach", 3.0), ("media_reach", 8.0)] {
        for gpu in [false, true] {
            let made = |distance: Option<f64>| {
                let mut g = pipeline_fed("spine-lit-medium view.media=1");
                mr_testing::instance_mut(&mut g, holder).knobs.extend(distance.map(|d| ("distance".into(), d)));
                if gpu {
                    all_on_gpu(&mut g);
                }
                compiled(&g, &mr_testing::library(), Options::default()).map(|p| fed(p.unwrap_or_else(|e| panic!("{holder}: {e:?}")), panes))
            };
            let (Some(mut set), Some(mut at)) = (made(None), made(Some(near))) else { continue };
            let shown = |p: &mut mr_parts::Fed| mr_testing::words::<Vec<(String, Vec<u32>)>>(run_stored(p, SCREEN).unwrap());
            let was = shown(&mut set);
            set.set_knob(holder, "distance", near).unwrap_or_else(|e| panic!("{holder}: {e}"));
            set.finish_builds();
            let now = shown(&mut set);
            assert!(now == shown(&mut at), "{holder}, gpu {gpu}: not as compiled at it");
            assert!(now != was, "{holder}, gpu {gpu}: changes nothing");
        }
    }
}

#[test]
fn the_names_the_view_had_are_refused() {
    for name in ["view_reach", "light_reach", "media_reach", "white", "level"] {
        let e = CompiledPipeline::compile(&pipeline_fed(&format!("spine view.{name}=8")), &mr_parts::library()).err().expect("refused");
        assert!(e.iter().any(|e| e.to_string().contains("view") && e.reason.contains(name)), "{e:?}");
    }
}
