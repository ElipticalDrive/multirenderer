//! The share of a light given by a node of its own: a reader asking it has its provider compiled
//! in, natively and in a shader; only where coloured shadows are requested is a share more than
//! one number, and a technique not giving the colours' is refused there; what the provider's type
//! takes and the provider does not read is not made, nor what a shading reads with a feature left
//! out. A medium asks the shares of the points of the rays through it as a shading does of its hits.
//! So of how open the sky is and of the light arriving from other surfaces, asked of nodes of
//! their own too: a technique for one of the three goes with those standing for the others, unchanged.
use mr_core::check::{Sampling, TRUTH, check};
use mr_core::structure::{BuiltStructure, Part, Placed};
use mr_core::{Builds, Component, Invalid, Library, Options, Program, Why};
use mr_testing::{built, edge_mut, end, fed_by, frame_stored, link, on_gpu, settled_at, unopened};
use mr_parts::parts::{
    ArrivingLights, ArrivingSamples, ChangesVolume, LightShares, LitShading, Nodes, OpennessSamples,
    PicturesLevels, QueryHits, ShareSamples, SkyOpennesses, ViewCamera, VolumeQuery,
};

mr_core::roles! {
    in {
        camera, hits, lights, materials, query, share, sky, transmission, view, arriving, openness,
    }
    out { samples, share, arriving, openness }
}

mr_core::parts! { Planted { GreyRays = "grey_rays" } }

const SCREEN: [u32; 2] = [64, 40];
const COLOURED: (&str, i32) = ("coloured_shadows", 1);

/// The reader `read` asking `component` for the shares of the input `lights` among the test world's
/// cells and materials letting light through as the input `through` says, the view requesting
/// `features`.
fn asking(component: impl Part, features: &[(&'static str, i32)]) -> BuiltStructure {
    built(|s| {
        let view = features.iter().fold(s.input("camera data").named("view").field("w", 64).field("h", 40), |v, &(f, on)| v.field(f, on));
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        store.changes(world);
        let walk = s.add(VolumeQuery::Dda).named("walk");
        walk.volume(store.volume);
        let prim = s.add(QueryHits::Primary).named("prim");
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        let lights = s.input("light list").named("lights");
        let through = s.input("transmission list").named("through");
        let share = s.add(component).node().named("share");
        share.read(In::hits, prim.hits);
        share.read(In::view, view);
        share.read(In::camera, cam.camera);
        share.read(In::lights, lights);
        share.read(In::query, walk.query);
        share.read(In::transmission, through);
        let read = s.add(ShareSamples::ShareProbe).named("read");
        read.share(share.out(Out::share));
        read.view(view);
        s.output(read.samples).named("samples");
    })
}

/// `g`, of [`asking`], compiled, its lights and transmission fed by generators.
fn compiled(g: &BuiltStructure, lib: &Library, options: Options) -> Result<Program, Vec<Invalid>> {
    let g = fed_by(lib, g, &[("lights", "light_mix", &[]), ("through", "random_transmission", &[])]);
    Program::compile_fed(&g, lib, options)
}

/// What a structure gives and how it came to: the samples of its second frame, the functions run for
/// it, the calls through dynamic forms, the WGSL type of a share as its provider declares it, and
/// the source built for the reader.
struct Said {
    words: Vec<u32>,
    ran: Vec<String>,
    calls: u64,
    share: String,
    source: String,
}

/// `g` [`compiled`] and run; none where a device it asks for cannot be opened here.
fn said(g: &BuiltStructure, lib: &Library, fuse: bool) -> Option<Said> {
    let options = Options { fuse, builds: Builds::Wait, swap_checks: 0, ..Options::default() };
    // Every function in every frame: nothing changes before the second.
    let g = &mr_testing::without(g, lib, mr_core::compile::SKIP_UNCHANGED.name);
    let p = match compiled(g, lib, options) {
        Err(e) if unopened(&e) => return None,
        p => p.unwrap_or_else(|e| panic!("{e:?}")),
    };
    let backend = mr_testing::fusing_backend(lib).expect("a native API that fuses");
    let source = backend.sources_of(p.plan(), "read").0.into_iter().map(|(_, text)| text).collect();
    let provider = p.plan().nodes.iter().find(|n| n.id == "share").expect("the provider");
    let share = provider.decl.outputs[0].element.expect("an element").element("wgsl").expect("in WGSL").name.to_string();
    let mut p = mr_testing::fed(p);
    // Settled, so that both frames show the world and the lights.
    settled_at(&mut p, SCREEN).unwrap();
    p.program.settle();
    let open = p.program.open_calls();
    open.counting(true);
    let mut out = frame_stored(&mut p, SCREEN).unwrap();
    let calls = open.calls();
    open.counting(false);
    let words: Vec<u32> = mr_testing::words::<Vec<(String, Vec<u32>)>>(std::mem::take(&mut out)).swap_remove(0).1;
    assert_eq!(words.len(), 4 * 64 * 40);
    Some(Said { words, ran: p.program.ran(), calls, share, source })
}

/// The one number and the colours' of each sample.
fn samples(words: &[u32]) -> Vec<(f32, [f32; 3])> {
    words.as_chunks::<4>().0.iter().map(|w| w.map(f32::from_bits)).map(|[one, r, g, b]| (one, [r, g, b])).collect()
}

/// Natively the provider is compiled into its reader, with every set of features, and gives what
/// its dynamic form gives; without coloured shadows the code built asks one number and answers no
/// colour, that number the one a reader of the colours finds beside them.
#[test]
fn a_share_is_compiled_into_its_reader_in_the_form_it_asks() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    for features in [&[][..], &[("extent", 1)], &[("extent", 1), ("transparency", 1)]] {
        let both = [vec![], vec![COLOURED]].map(|more| {
            let g = asking(LightShares::LightRays, &[features, &more].concat());
            let [dynamic, fused] = [false, true].map(|fuse| said(&g, &lib, fuse).expect("runs on the CPU"));
            assert!(dynamic.calls > 0 && fused.calls == 0, "{features:?} {more:?}: {} and {} calls", dynamic.calls, fused.calls);
            assert_eq!(dynamic.words, fused.words, "{features:?} {more:?}");
            fused
        });
        let [one, each] = &both;
        assert_eq!((one.share.as_str(), each.share.as_str()), ("f32", "vec4<f32>"));
        for (s, coloured) in [(one, false), (each, true)] {
            let code: String = s.source.split_whitespace().collect();
            assert!(code.contains(&format!("Asks::<{coloured}>::samples")), "{features:?}: {}", s.source);
            let made_with = code.split("Has<").skip(1).any(|t| t.split(['>', ',']).next().is_some_and(|f| f.ends_with("::features::coloured_shadows")));
            assert_eq!(made_with, coloured, "{}", s.source);
        }
        let (alone, beside) = (samples(&one.words), samples(&each.words));
        assert!(alone.iter().zip(&beside).all(|(a, b)| a.0.to_bits() == b.0.to_bits() && a.1 == [0.0; 3]), "{features:?}");
        // The materials' numbers alone let light through here: every colour alike.
        assert!(beside.iter().all(|(one, c)| c.iter().all(|x| x == one)), "{features:?}");
        assert!([0.0, 1.0].iter().all(|v| alone.iter().any(|s| s.0 == *v)), "{features:?}: both seen and hidden");
        let partly = alone.iter().any(|s| s.0 > 0.0 && s.0 < 1.0);
        assert_eq!(partly, !features.is_empty(), "{features:?}: a share between");
    }
}

/// In a shader the provider is compiled into its reader too: one number, and with coloured shadows
/// the colours' beside it, all but the few rays grazing an edge as on the CPU.
#[test]
fn a_share_is_compiled_into_a_shader() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    for more in [vec![], vec![COLOURED]] {
        let mut g = asking(LightShares::LightRays, &more);
        let cpu = said(&g, &lib, true).expect("runs on the CPU");
        on_gpu(&mut g, |n| ["store", "walk", "share", "read"].contains(&n.id.as_str()));
        let Some(gpu) = said(&g, &lib, true) else { return };
        assert_eq!(gpu.share, if more.is_empty() { "f32" } else { "vec4<f32>" });
        let equal = samples(&cpu.words).iter().zip(&samples(&gpu.words)).filter(|(a, b)| a == b).count();
        println!("{more:?}: {equal} of {} as on the CPU", 64 * 40);
        assert!(equal * 100 >= 64 * 40 * 99, "{more:?}: {equal} equal");
        assert!(gpu.ran.iter().all(|f| !f.starts_with("prim.")), "{:?}", gpu.ran);
    }
}

/// The hits and the camera the type takes for techniques working on what is seen, which casting
/// rays reads none of, are not made for it.
#[test]
fn what_a_provider_does_not_read_is_not_made() {
    let lib = mr_parts::library();
    for fuse in [false, true] {
        let s = said(&asking(LightShares::LightRays, &[]), &lib, fuse).expect("runs on the CPU");
        assert!(s.ran.iter().any(|f| f.starts_with("read.")), "{:?}", s.ran);
        assert!(s.ran.iter().all(|f| !f.starts_with("prim.")), "fuse {fuse}: {:?}", s.ran);
    }
}

/// What feeds an input of a shading that exists only with a feature is not made without it: here
/// the levels of pictures, on the CPU built together or not, the shading's shares found as before.
#[test]
fn what_feeds_a_shading_s_feature_is_not_made_without_it() {
    let lib = mr_parts::library();
    let shading = |on: i32| {
        built(|s| {
            let view = s.input("camera data").named("view").field("w", 64).field("h", 40).field("textures", 1);
            let view = view.field("lighting", 1).field("mip_levels", on).field("footprint", on);
            let world = s.input("world").named("world");
            let (cam, store) = (s.add(ViewCamera::PinholeCamera).named("cam"), s.add(ChangesVolume::DenseGrid).named("store"));
            let (walk, prim) = (s.add(VolumeQuery::Dda).named("walk"), s.add(QueryHits::Primary).named("prim"));
            let shade = s.add(LitShading::LitShade).named("shade");
            mr_testing::spine(s, view, world, (cam, store, walk, prim, shade));
            shade.camera(cam.camera);
            shade.pictures(world);
            mr_testing::shared(s, LightShares::LightRays, None, view, world, (cam, walk, prim, shade));
            let levels = s.add(PicturesLevels::PictureLevels).named("levels");
            levels.pictures(world);
            shade.levels(levels.levels);
        })
    };
    for (on, fuse) in [(0, false), (0, true), (1, false), (1, true)] {
        let options = Options { fuse, builds: Builds::Wait, swap_checks: 0, ..Options::default() };
        let made = Program::compile_with(&shading(on), &lib, options);
        let mut p = made.map(mr_testing::fed).unwrap_or_else(|e| panic!("{e:?}"));
        frame_stored(&mut p, SCREEN).unwrap();
        let ran = p.program.ran();
        let of = |id: &str| ran.iter().any(|f| f.starts_with(id));
        assert!(of("store.") && of("shade."), "{ran:?}");
        assert_eq!(of("levels."), on == 1, "mip levels {on}, fuse {fuse}: {ran:?}");
    }
}

/// A technique giving one number alone is refused where coloured shadows are requested, the edge
/// named; where they are not it is taken, and gives what one giving them gives.
#[test]
fn a_technique_without_the_colours_is_refused_where_they_are_requested() {
    let mut lib = mr_parts::library();
    let made = lib.component("light_rays").expect("in the library");
    let grey = move || {
        let mut c: Component = made.clone();
        c.outputs[0].gives.clear();
        c
    };
    lib.components_mut().push((Planted::GreyRays.name(), mr_core::component_maker(grey)));
    let [grey, both] = [asking(Planted::GreyRays, &[("transparency", 1)]), asking(LightShares::LightRays, &[("transparency", 1)])].map(|g| said(&g, &lib, true).expect("runs on the CPU"));
    assert_eq!((grey.words, grey.share), (both.words, both.share));
    let e = compiled(&asking(Planted::GreyRays, &[COLOURED]), &lib, Options::default()).err().expect("refused");
    assert_eq!(e, [(Why::PartsNotGiven, "read.share")]);
    assert!(e[0].reason.contains("colour") && e[0].reason.contains("`share`"), "{e:?}");
}

/// One technique planted for the shares of lights, for how open the sky is or for the light arriving
/// goes with the shipped structure's own for the other two, unchanged: nothing is written per pair,
/// and nothing tried per pair (that a technique of the library runs in its place: swaps.rs).
#[test]
fn a_technique_goes_with_what_stands_for_the_rest_of_the_light() {
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    // Each a generator of its edge type made a node: written in a file of its own, naming none.
    let planted = [("planted_shares", "share", "hard_shares"), ("planted_openness", "openness", "told_openness"), ("planted_light", "arriving", "told_arriving")];
    for (name, _, from) in planted {
        let made = lib.component(from).expect("in the library");
        lib.components_mut().push((name, mr_core::component_maker(move || Component { meta: &[], ..made.clone() })));
    }
    for (name, id, _) in planted {
        let picture = |feature: &str| {
            let mut g = mr_testing::structure(&format!("spine {feature}"));
            mr_testing::node_mut(&mut g, id).component = name.into();
            let made = Program::compile_with(&g, &lib, Options { builds: Builds::Wait, swap_checks: 0, ..Options::default() });
            let mut p = made.map(mr_testing::fed).unwrap_or_else(|e| panic!("{name} {feature}: {e:?}"));
            let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(frame_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
            let ran = p.program.ran();
            (words, ran)
        };
        let [plain, open, lit] = ["", "view.occlusion=1", "view.bounces=1"].map(picture);
        assert!(plain.0 != open.0 && plain.0 != lit.0 && open.0 != lit.0, "{name}: each feature shows");
        assert!(plain.1.iter().all(|f| f != "arriving.arriving" && f != "openness.openness"), "{:?}", plain.1);
        assert!(open.1.iter().all(|f| f != "arriving.arriving"), "{:?}", open.1);
    }
}

/// How far the rays of occlusion and of a bounce go is a knob the technique and its reference both
/// follow: at one value both give the same, at another both give something else, the same again.
#[test]
fn a_changed_reach_changes_a_technique_and_its_reference_alike() {
    let lib = mr_parts::library();
    let around = |component: Nodes, probe: Nodes, (taken, given): (In, Out), reach: f64| {
        let g = built(|s| {
            let view = s.input("camera data").named("view").field("w", 64).field("h", 40);
            let world = s.input("world").named("world");
            let (cam, store) = (s.add(ViewCamera::PinholeCamera).named("cam"), s.add(ChangesVolume::DenseGrid).named("store"));
            let (walk, prim) = (s.add(VolumeQuery::Dda).named("walk"), s.add(QueryHits::Primary).named("prim"));
            cam.view(view);
            store.changes(world);
            walk.volume(store.volume);
            prim.camera(cam.camera);
            prim.query(walk.query);
            prim.view(view);
            let asked = s.add(component).named("asked").knob("reach", reach);
            asked.read(In::view, view);
            asked.read(In::query, walk.query);
            if given == Out::arriving {
                asked.read(In::materials, world);
                asked.read(In::sky, world);
                asked.read(In::lights, world);
                let share = s.add(LightShares::LightRays).named("share");
                share.hits(prim.hits);
                share.view(view);
                share.camera(cam.camera);
                share.lights(world);
                share.query(walk.query);
                asked.read(In::share, share.share);
            }
            let read = s.add(probe).named("read");
            read.read(taken, asked.out(given));
            read.read(In::view, view);
            s.output(read.out(Out::samples)).named("samples");
        });
        let made = Program::compile_with(&g, &lib, Options { builds: Builds::Wait, ..Options::default() });
        let mut p = made.map(mr_testing::fed).unwrap_or_else(|e| panic!("{component:?}: {e:?}"));
        mr_testing::words::<Vec<(String, Vec<u32>)>>(frame_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1
    };
    let types = [
        ([Nodes::SkyOpennesses(SkyOpennesses::AmbientOcclusion), Nodes::SkyOpennesses(SkyOpennesses::OpennessReference)], Nodes::OpennessSamples(OpennessSamples::OpennessProbe), (In::openness, Out::openness), 2.0),
        ([Nodes::ArrivingLights(ArrivingLights::BounceRays), Nodes::ArrivingLights(ArrivingLights::ArrivingReference)], Nodes::ArrivingSamples(ArrivingSamples::ArrivingProbe), (In::arriving, Out::arriving), 8.0),
    ];
    for (both, probe, port, usual) in types {
        let [near, far] = [usual / 4.0, usual].map(|reach| {
            let [technique, reference] = both.map(|c| around(c, probe, port, reach));
            assert!(technique == reference, "{port:?} at {reach}: the technique off its reference");
            technique
        });
        assert!(near != far, "{port:?}: the reach changes nothing");
    }
}

/// A technique for shadows reaches the points inside a medium too, no medium knowing which: the
/// shafts by the reference of shadows are near those by a ray per part, against how far those of
/// lights seen whole (by the same rays among no cells) lie from them.
#[test]
fn a_shadow_technique_reaches_the_points_of_a_medium() {
    let mut lib = mr_parts::library();
    let made = lib.component("stated_cells").expect("in the library");
    lib.components_mut().push(("no_cells", mr_core::component_maker(move || Component { meta: &[], ..made.clone() })));
    let shipped = mr_testing::structure("spine-lit-medium view.media=1");
    let picture = |technique: &str, cells: bool| {
        let mut g = shipped.clone();
        // The medium's shares by a node of their own, the surfaces' by the shipped one in each.
        g.nodes.push(mr_testing::node_of("beams", technique));
        let read: Vec<_> = g.edges.iter().filter(|e| e.to.node == "share").cloned().collect();
        g.edges.extend(read.into_iter().map(|mut e| {
            e.to.node = "beams".into();
            e
        }));
        edge_mut(&mut g, "share.share", "shafts.share").from = end("beams.share");
        if !cells {
            let mut none = mr_testing::node_of("none", "no_cells");
            none.knobs = vec![("a_material".into(), 0.0), ("b_material".into(), 0.0)];
            g.nodes.extend([none, mr_testing::node_of("empty", "dense_grid"), mr_testing::node_of("past", "dda")]);
            g.edges.extend([link("none.changes", "empty.changes"), link("empty.volume", "past.volume")]);
            edge_mut(&mut g, "walk.query", "beams.query").from = end("past.query");
        }
        let options = Options { fuse: false, swap_checks: 0, ..Options::default() };
        let mut p = Program::compile_with(&g, &lib, options).map(mr_testing::fed).unwrap_or_else(|e| panic!("{technique}: {e:?}"));
        frame_stored(&mut p, SCREEN).unwrap();
        let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(frame_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
        words.into_iter().map(|w| f64::from(f32::from_bits(w))).collect::<Vec<_>>()
    };
    let [rays, reference, whole] = [("light_rays", true), ("share_reference", true), ("light_rays", false)].map(|(t, cells)| picture(t, cells));
    let off = |a: &[f64]| a.iter().zip(&rays).map(|(a, b)| (a - b).abs()).sum::<f64>() / rays.len() as f64;
    println!("off the shafts by rays: by the reference {}, lights seen whole {}", off(&reference), off(&whole));
    assert!(off(&whole) > 0.0 && off(&reference) * 10.0 < off(&whole), "by the reference {}, seen whole {}", off(&reference), off(&whole));
}

/// A medium told no shares is refused, not lit as if nothing cast a shadow; so is a view asking media
/// of a walk no medium is given to, which one not asking them needs none of.
#[test]
fn a_medium_told_no_shares_is_refused() {
    let lib = mr_parts::library();
    let made = |media: i32, without: &str| {
        let mut g = mr_testing::structure(&format!("spine-lit-medium view.media={media}"));
        g.edges.retain(|e| e.to != end(without));
        Program::compile_with(&g, &lib, Options { fuse: false, ..Options::default() })
    };
    let refused = |media, without, why: Why, at: &str, named: &str| {
        let e = made(media, without).err().expect("refused");
        assert!(e.iter().any(|e| *e == (why, at) && e.reason.contains(named)), "{e:?}");
    };
    refused(1, "shafts.share", Why::MissingInput, "shafts", "`share`");
    refused(1, "seen.stretch", Why::Unsupported, "image, view", "`media`");
    assert!(made(0, "seen.stretch").is_ok(), "{:?}", made(0, "seen.stretch").err());
}

/// A technique for shares is scored against the share itself beside its rounding: where a light has
/// an extent its few rays are off the truth its reference gives, and with the extent left out, one
/// ray showing the whole light, off it by rounding alone. Without that truth a technique drawing
/// its places wrongly scored as one drawing them rightly wherever its reference drew the same.
#[test]
fn a_technique_for_shares_is_scored_against_the_share_itself() {
    let sampling = Sampling { seeds: vec![1], ..Sampling::default() };
    let scores = check(&mr_parts::library(), "light_rays", &sampling);
    let scored = scores.iter().filter_map(|s| s.outcome.as_ref().ok().map(|i| (s, i)));
    let mut seen = [0; 2];
    for (score, ideal) in scored {
        let one = score.departs.contains(&mr_core::Departs::Without("extent"));
        for o in &ideal.outputs {
            let off = o.kind(TRUTH).map_or(0, |k| k.largest.expect("in steps"));
            assert!(if one { off < 64 } else { off > 1 << 16 }, "{}, {}: {off} steps off the truth", score.placement, o.output);
            seen[usize::from(one)] += 1;
        }
    }
    assert!(seen[0] > 0 && seen[1] > 0, "scores with the extent and without it: {seen:?}");
}

/// The truth of a reference's shares is worked out by a function of its own, not run where nothing
/// reads it.
#[test]
fn a_truth_of_shares_nothing_reads_is_not_worked_out() {
    let lib = mr_parts::library();
    let calls = |g: &BuiltStructure| compiled(g, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}")).calls();
    let mut g = asking(LightShares::ShareReference, &[]);
    let contract = calls(&g);
    assert!(contract.contains(&"share.share".into()) && !contract.contains(&"share.truth".into()), "{contract:?}");
    edge_mut(&mut g, "share.share", "read.share").from = end("share.truth");
    let truth = calls(&g);
    assert!(truth.contains(&"share.truth".into()), "{truth:?}");
}

/// One node saying what the media do over a stretch serves both who asks: with media between
/// surfaces the shading asks it behind the first surface and the walk before it, without them the
/// walk alone, and either pair gives what the references of both give, of a world whose
/// pillars let light through. A shading not told of the media is refused where they are asked for
/// between surfaces.
#[test]
fn media_between_surfaces_are_asked_of_the_same_node() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made = |between: i32, media: i32, [shade, seen]: [&str; 2], told: bool| {
        let mut g = mr_testing::structure(&format!("spine-lit-medium view.media={media}"));
        g.inputs.iter_mut().find(|i| i.name == "view").expect("a view").fields.extend([("transparency".into(), 1.0), ("media_between_surfaces".into(), between.into())]);
        g.edges.extend([link("walk.query", "shade.query"), link("world", "shade.transmission"), link("world", "share.transmission")]);
        g.edges.extend(told.then(|| link("shafts.stretch", "shade.stretch")));
        mr_testing::node_mut(&mut g, "shade").component = shade.into();
        mr_testing::node_mut(&mut g, "seen").component = seen.into();
        Program::compile_with(&g, &lib, Options { fuse: false, swap_checks: 0, ..Options::default() })
    };
    let picture = |between, media, parts| {
        let p = made(between, media, parts, true).unwrap_or_else(|e| panic!("{parts:?}: {e:?}"));
        let mut p = super::reaches::fed(p, super::reaches::panes);
        let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(frame_stored(&mut p, SCREEN).unwrap()).swap_remove(0).1;
        words.into_iter().map(f32::from_bits).collect::<Vec<_>>()
    };
    let techniques = ["lit_shade", "through_media"];
    let [between, whole] = [1, 0].map(|on| {
        let [a, b] = [techniques, ["lit_reference", "through_media_reference"]].map(|parts| picture(on, 1, parts));
        let off = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!("between surfaces {on}: at most {off} off the references");
        assert!(off < 1.0 / 4096.0, "between surfaces {on}: {off} off the references");
        a
    });
    let clear = picture(1, 0, techniques);
    assert!(clear != whole && clear != between, "the media show either way");
    assert_eq!(clear, picture(0, 0, techniques), "without media nothing lies between");
    let e = made(1, 1, techniques, false).err().expect("refused");
    assert!(e.iter().any(|e| e.why == Why::Unsupported && e.reason.contains("`media_between_surfaces`")), "{e:?}");
}
