//! Rays meeting an edge of cells exactly, their numbers worked by hand so that both planes of the
//! edge are reached at one and the same `t`, on every API: what is seen there is seen on one side
//! of the edge at least.
use mr_core::{Builds, Options, Program};
use mr_testing::{built, made, placed, unopened};

/// How many pixels the frame has across, one high.
const ACROSS: u32 = 6;

/// Rows of cells beside the origin: those with z 1 and z -2 (`ALONG_X`: with x 1 and x -2), 17 each,
/// of two materials in turn, so that no two are merged into one box, or of one (`MERGED`), each row a box.
fn rows<const ALONG_X: bool, const MERGED: bool>(path: &str) -> Option<mr_parts::NewFeed> {
    if path == "geometry" {
        return Some(|_| {
            let cells = [1, -2].into_iter().flat_map(|far| (-8..9).map(move |k: i32| (if ALONG_X { [far, 0, k] } else { [k, 0, far] }, if MERGED { 1 } else { 1 + k.rem_euclid(2) as u32 })));
            let words: Vec<u32> = cells.flat_map(|(c, m)| c.map(|x| x as u32).into_iter().chain([m])).collect();
            let mut given = Some(words);
            Box::new(move || given.take().unwrap_or_default())
        });
    }
    let worlds = mr_parts::worlds();
    (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path)
}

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

/// What `technique` sees of the rows from `ahead` of the origin, half a cell up, looking `towards`: t,
/// cell, orientation and material per pixel. None where no device opens.
fn seen(technique: &str, towards: [i32; 3], ahead: f64, merged: bool, gpu: bool) -> Option<Vec<[u32; 8]>> {
    let g = built(|s| {
        let unit = gpu.then(|| s.unit(&["gpu"]));
        let [tx, _, tz] = towards.map(f64::from);
        let pose = [("w", f64::from(ACROSS)), ("h", 1.0), ("fov", 90.0), ("x", ahead * tx), ("y", 0.5), ("z", ahead * tz)];
        let pose = pose.into_iter().chain([("tx", 2.0 * tx), ("ty", 0.5), ("tz", 2.0 * tz)]);
        let view = pose.fold(s.input("camera data").named("view"), |v, (name, x)| v.field(name, x));
        let world = s.input("world").named("world");
        let boxes = s.node("box_list").named("boxes");
        boxes.read("changes", world);
        let cam = placed(s.node("pinhole_camera").named("cam"), unit);
        cam.read("view", view);
        let seen = placed(s.node(technique).named("seen"), unit);
        seen.read("camera", cam.out("camera"));
        seen.read("blocks", boxes.out("blocks"));
        seen.read("view", view);
        s.output(seen.out("hits")).named("hits");
    });
    let feed = match (towards[0] != 0, merged) {
        (true, true) => rows::<true, true>,
        (true, false) => rows::<true, false>,
        (false, true) => rows::<false, true>,
        (false, false) => rows::<false, false>,
    };
    let mut p = fed(&g, feed)?;
    let words = mr_testing::words::<Vec<(String, Vec<u32>)>>(mr_testing::frame_stored(&mut p, [ACROSS, 1]).unwrap()).swap_remove(0).1;
    Some(mr_testing::hits8(&words, ACROSS as usize))
}

/// The rays go 1, 3 and 5 sideways to either side while they go 1 ahead, so each reaches the row 1
/// ahead exactly where two of its cells touch: at one `t` it reaches the plane they share and the
/// row's. On either side of that edge it comes into a box by its face towards the origin; the face the
/// two share lies between them, which no ray sees. The same of rays that start on such an edge, at
/// `t` 0 of either sign, and of a row that is one box. Which of the two cells it is, all scalar code
/// says alike; a GPU, whose division is not exact, may round the ray to the other.
#[test]
fn a_ray_through_the_edge_two_boxes_share_sees_no_face_between_them() {
    let _keep = mr_core::Keep::new();
    let ways = [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0]].into_iter().flat_map(|d| [(d, 0.0), (d, 1.0)]);
    let mut wrong = vec![];
    for (towards, ahead, merged) in ways.flat_map(|(d, ahead)| [(d, ahead, false), (d, ahead, true)]) {
        let reference = seen("box_rays", towards, ahead, merged, false).expect("no device needed");
        for (technique, gpu) in [("box_rays", false), ("box_raster", false), ("box_raster", true), ("box_bvh", false)] {
            let Some(hits) = seen(technique, towards, ahead, merged, gpu) else { continue };
            for (i, (h, r)) in hits.iter().zip(&reference).enumerate() {
                let n = [4, 5, 6].map(|k| f32::from_bits(h[k]) as i32);
                if h[7] == 0 || n != towards.map(|x| -x) || !gpu && h[1..] != r[1..] || [1, 2, 3].iter().any(|&k| (h[k] as i32 - r[k] as i32).abs() > 1) {
                    let cell = |h: &[u32; 8]| [1, 2, 3].map(|k| h[k] as i32);
                    wrong.push(format!("{technique}, gpu {gpu}, merged {merged}, towards {towards:?} from {ahead}, pixel {i}: {:?} by {n:?}, material {}, the reference's {:?}", cell(h), h[7], cell(r)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The unit block met at the middle of each of its twelve edges, along the diagonal of the two
/// faces meeting there, so that it enters both at once: the hit is by the one of least normal.
#[test]
fn a_block_entered_at_any_edge_gives_the_face_of_least_normal() {
    // From the edge outwards: along two axes one way or the other, along the third not at all.
    let edges: Vec<[i8; 3]> = (0..27i8).map(|k| [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1]).filter(|out| out.iter().filter(|x| **x != 0).count() == 2).collect();
    for gpu in [false, true] {
        let g = built(|s| {
            let unit = gpu.then(|| s.unit(&["gpu"]));
            let sized = [("ex", 1), ("ey", 1), ("ez", 1), ("material", 1)];
            let block = sized.into_iter().fold(s.input("blocks").named("block"), |b, (name, x)| b.field(name, x));
            let view = [("w", 1.0), ("h", 1.0), ("fov", 60.0), ("tx", 0.5), ("ty", 0.5), ("tz", 0.5)];
            let view = view.into_iter().fold(s.input("camera data").named("view"), |v, (name, x)| v.field(name, x));
            let cam = s.node("pinhole_camera").named("cam");
            cam.read("view", view);
            let drawn = placed(s.node("box_raster").named("drawn"), unit);
            drawn.read("camera", cam.out("camera"));
            drawn.read("blocks", block);
            drawn.read("view", view);
            s.output(drawn.out("hits")).named("hits");
        });
        let Some(mut p) = made(&g, &mr_parts::library(), Options { builds: Builds::Wait, ..Options::default() }) else { continue };
        mr_parts::set_size(&mut p, [1, 1]).unwrap();
        for out in &edges {
            for (name, x) in ["x", "y", "z"].into_iter().zip(out) {
                p.set_input_field("view", name, 0.5 + 2.5 * f64::from(*x)).unwrap();
            }
            let (_, hit, stored) = p.next_stored().unwrap_or_else(|e| panic!("{e}")).swap_remove(0);
            let normal = ["nx", "ny", "nz"].map(|name| f32::from_bits(hit[stored.fields.iter().find(|f| f.name == name).expect("a field").word]) as i8);
            let least = (0..3).filter(|&a| out[a] != 0).map(|a| [0, 1, 2].map(|c| if c == a { out[a] } else { 0 })).min();
            assert_eq!(Some(normal), least, "gpu {gpu}, the edge towards {out:?}");
        }
    }
}

/// The cell at the origin, and where `AMONG` two more, off every ray asked, so that the ray starts
/// within the bounds and steps up to the cell, else enters it with the bounds.
fn cell<const AMONG: bool>(path: &str) -> Option<mr_parts::NewFeed> {
    if path != "geometry" {
        return rows::<false, false>(path);
    }
    Some(|_| {
        let all = [[0i32, 0, 0, 1], [-6, -6, -6, 1], [6, 6, 6, 1]].into_iter().take(if AMONG { 3 } else { 1 });
        let mut given = Some(all.flatten().map(|x| x as u32).collect::<Vec<u32>>());
        Box::new(move || given.take().unwrap_or_default())
    })
}

/// The cell at the origin met at each of its edges, the ray at rest or moving either way along it, and
/// at each corner, by every walk that steps through cells or columns: the hit is of that cell, by the
/// face of least normal of those entered at once, as of a block. The planes met at once are as far
/// from the eye along each axis and the ray as fast along each, so every device finds them at one `t`.
#[test]
fn a_cell_walked_into_at_any_edge_or_corner_gives_the_face_of_least_normal() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made_of = lib.made();
    let walks = |like: &str, api: &str| {
        let ty = made_of.type_name(made_of.part(like).expect("listed")).expect("typed");
        let all = made_of.of_type(ty).filter(|p| p.meaning == Some(mr_core::Meaning::Compared) && p.component.loss != mr_core::Loss::Design);
        let all = all.filter(|p| p.component.functions.iter().all(|f| f.apis.contains(&api)));
        all.map(|p| p.name).collect::<Vec<_>>()
    };
    let ways = |gpu: bool| {
        let api = if gpu { "wgsl" } else { "scalar" };
        [("dense_grid", "volume", walks("dda", api)), ("top_surface", "heightfield", walks("height_march", api))]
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
            let cam = placed(s.node("pinhole_camera").named("cam"), unit);
            cam.read("view", view);
            for (storage, port, walks) in &ways(gpu) {
                let store = s.node(storage).named(storage);
                store.read("changes", world);
                for name in walks {
                    let walk = placed(s.node(name).named(name), unit);
                    walk.read(port, store.out(port));
                    let seen = placed(s.node("primary").named(&format!("seen_{name}")), unit);
                    seen.read("camera", cam.out("camera"));
                    seen.read("query", walk.out("query"));
                    seen.read("view", view);
                    s.output(seen.out("hits")).named(name);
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
            assert_eq!(hits.len(), ways(gpu).iter().map(|w| w.2.len()).sum::<usize>());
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
