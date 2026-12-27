//! Rays meeting an edge of cells exactly, their numbers worked by hand so that both planes of the
//! edge are reached at one and the same `t`, on every API: the cell is met by one face of the two.
use mr_core::structure::Part as _;
use mr_core::{Builds, Options, Program};
use mr_testing::{built, placed, unopened};
use mr_parts::parts::{ChangesVolume, QueryHits, ViewCamera, VolumeQuery};

mr_core::roles! { in { volume } out { query } }

/// `g` compiled, its world's cells given by `feed`. None where no device opens.
fn fed(g: &mr_core::BuiltStructure, feed: fn(&str) -> Option<mr_parts::NewFeed>) -> Option<mr_parts::Fed> {
    let mut all = mr_parts::worlds();
    all.retain(|w| w.0 == mr_testing::tests_world());
    all[0].1.feed = feed;
    let options = Options { builds: Builds::Wait, swap_checks: 0, ..Options::default() };
    let p = match Program::compile_with(g, &mr_parts::library(), options) {
        Err(e) if unopened(&e) => return None,
        made => made.unwrap_or_else(|e| panic!("{e:?}")),
    };
    let chosen: Vec<_> = p.inputs().iter().map(|i| (i.0.clone(), all[0].0.to_string())).collect();
    let feeder = mr_parts::Feeder::among(&all, &p.inputs(), &chosen).unwrap_or_else(|e| panic!("{e}"));
    Some(mr_parts::Fed::of(p, feeder))
}

/// The cell at the origin, and where `AMONG` two more, off every ray asked, so that the ray starts
/// within the bounds and steps up to the cell, else enters it with the bounds.
fn cell<const AMONG: bool>(path: &str) -> Option<mr_parts::NewFeed> {
    if path != "geometry" {
        let worlds = mr_parts::worlds();
        return (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path);
    }
    Some(|_| {
        let all = [[0i32, 0, 0, 1], [-6, -6, -6, 1], [6, 6, 6, 1]].into_iter().take(if AMONG { 3 } else { 1 });
        let mut given = Some(all.flatten().map(|x| x as u32).collect::<Vec<u32>>());
        Box::new(move || given.take().unwrap_or_default())
    })
}

/// The cell at the origin met at each of its edges, the ray at rest or moving either way along it, and
/// at each corner, by every walk that steps or samples its way through cells: the hit is of that
/// cell, by the face of least normal of those entered at once. The planes met at once are as far
/// from the eye along each axis and the ray as fast along each, so every device finds them at one
/// `t`.
#[test]
fn a_cell_walked_into_at_any_edge_or_corner_gives_the_face_of_least_normal() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made_of = lib.made();
    let walks = |like: VolumeQuery, api: &str| {
        let ty = made_of.type_name(made_of.part(like.name()).expect("listed")).expect("typed");
        let all = made_of.of_type(ty).filter(|p| p.meaning == Some(mr_core::Meaning::Compared));
        let all = all.filter(|p| p.component.functions.iter().all(|f| f.apis.contains(&api)));
        all.map(|p| p.name).collect::<Vec<_>>()
    };
    let ways = |gpu: bool| {
        let api = if gpu { "wgsl" } else { "scalar" };
        [(ChangesVolume::DenseGrid, walks(VolumeQuery::Dda, api))]
    };
    // From the middle of the cell to the eye: 5/2 along the axes whose planes are met at once.
    let steps = [-2.5f64, -1.0, 0.0, 1.0, 2.5];
    let eyes: Vec<[f64; 3]> = (0..125).map(|k| [k % 5, k / 5 % 5, k / 25].map(|i| steps[i])).filter(|e| e.iter().filter(|x| x.abs() == 2.5).count() > 1).collect();
    assert_eq!(eyes.len(), 12 * 3 + 8);
    let mut wrong = vec![];
    for (gpu, among) in [(false, false), (false, true), (true, false), (true, true)] {
        let g = built(|s| {
            let unit = gpu.then(|| s.unit(&["gpu"]));
            let view = [("w", 1.0), ("h", 1.0), ("fov", 60.0), ("tx", 0.5), ("ty", 0.5), ("tz", 0.5)];
            let view = view.into_iter().fold(s.input("camera data").named("view"), |v, (name, x)| v.field(name, x));
            let world = s.input("world").named("world");
            let cam = placed(s.add(ViewCamera::PinholeCamera).named("cam"), unit);
            cam.view(view);
            for (storage, walks) in &ways(gpu) {
                let store = s.add(*storage).named(storage.name());
                store.changes(world);
                for name in walks {
                    let walk = placed(s.add(lib.listing(name).unwrap()).named(name), unit);
                    walk.read(In::volume, store.volume);
                    let seen = placed(s.add(QueryHits::Primary).named(&format!("seen_{name}")), unit);
                    seen.camera(cam.camera);
                    seen.query(walk.out(Out::query));
                    seen.view(view);
                    s.output(seen.hits).named(name);
                }
            }
        });
        let Some(mut p) = fed(&g, if among { cell::<true> } else { cell::<false> }) else { continue };
        for eye in &eyes {
            for (name, x) in ["x", "y", "z"].into_iter().zip(eye) {
                mr_testing::Framed::program(&mut p).set_input_field("view", name, 0.5 + x).unwrap();
            }
            let least = (0..3).filter(|&a| eye[a].abs() == 2.5).map(|a| [0, 1, 2].map(|c| if c == a { eye[a].signum() as i32 } else { 0 })).min();
            let hits = mr_testing::words::<Vec<(String, Vec<u32>)>>(mr_testing::frame_stored(&mut p, [1, 1]).unwrap());
            assert_eq!(hits.len(), ways(gpu).iter().map(|w| w.1.len()).sum::<usize>());
            for (name, words) in hits {
                let h = mr_testing::hits8(&words, 1)[0];
                let n = [4, 5, 6].map(|k| f32::from_bits(h[k]) as i32);
                if h[7] != 1 || h[1..4] != [0; 3] || Some(n) != least {
                    wrong.push(format!("{name}, gpu {gpu}, among {among}, from {eye:?}: {:?} of material {} by {n:?}, not {least:?}", [h[1] as i32, h[2] as i32, h[3] as i32], h[7]));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
