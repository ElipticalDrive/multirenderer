//! Rays that are not those through their pixels' centres (moved within them, or cast for a pixel
//! beside), shaded at the points they meet: a floor lit evenly keeps its light, whatever place its
//! pixels' rays go through. The points lie along the rays cast, whose camera the node casting them
//! gives; and a picture kept over frames is moved from there.
use mr_core::{BuiltStructure, Program};
use mr_testing::{built, fed, frame_stored, words};
use std::collections::BTreeMap;

const SCREEN: [u32; 2] = [256, 160];

/// The rays through the pixels' centres, and those moved among 4 x 4 places of each pixel: the
/// node casting them and its knobs.
const CENTRES: Rays = ("jittered_rays", &[("grid", 1.0)]);
const MOVED: Rays = ("jittered_rays", &[("grid", 4.0)]);

type Rays = (&'static str, &'static [(&'static str, f64)]);

/// The test world shaded by its hits along `cast`'s rays, their points sought along the rays of
/// the camera node `points` gives.
fn lit(cast: Rays, points: &str) -> BuiltStructure {
    built(|s| {
        let view = s.input("camera data").named("view").field("w", 256).field("h", 160).field("lighting", 1);
        let world = s.input("world").named("world");
        let cam = s.node("pinhole_camera").named("cam");
        cam.read("view", view);
        let store = s.node("dense_grid").named("store");
        store.read("changes", world);
        let walk = s.node("dda").named("walk");
        walk.read("volume", store.out("volume"));
        let rays = cast.1.iter().fold(s.node(cast.0).named("rays"), |n, &(knob, v)| n.knob(knob, v));
        rays.read("camera", cam.out("camera"));
        rays.read("query", walk.out("query"));
        rays.read("view", view);
        let seen_by = || if points == "rays" { rays.out("camera") } else { cam.out("camera") };
        let share = s.node("light_rays").named("share");
        share.read("hits", rays.out("hits"));
        share.read("view", view);
        share.read("camera", seen_by());
        share.read("lights", world);
        share.read("query", walk.out("query"));
        let shade = s.node("lit_shade").named("shade");
        shade.read("hits", rays.out("hits"));
        shade.read("view", view);
        for p in ["materials", "sky", "lights"] { shade.read(p, world); }
        shade.read("camera", seen_by());
        shade.read("share", share.out("share"));
        s.output(shade.out("colour")).named("image");
    })
}

/// Each pixel's colour in each of `count` frames of [`lit`].
fn frames(cast: Rays, points: &str, count: usize) -> Vec<Vec<[f32; 3]>> {
    let mut p = fed(Program::compile(&lit(cast, points), &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}")));
    let colours = |w: &[u32]| w.as_chunks::<3>().0.iter().map(|c| c.map(f32::from_bits)).collect();
    let mut frame = || colours(&words::<BTreeMap<_, _>>(frame_stored(&mut p, SCREEN).unwrap())["image"]);
    (0..count).map(|_| frame()).collect()
}

/// The floor's lighter cells in the open, by hand: their colour (0.45, 0.6, 0.3) times the light
/// on a side facing up, 1, and the sun's, of strength 1 at an equinox noon at 45 degrees north: the
/// cosine 0.70711 of its angle to the side; the output shows no channel above 1. A pixel seeing
/// them alone about it keeps that colour in every frame, whichever ray is cast for it. Its points sought
/// along the rays through the pixels' centres instead, it does not: some lie below the floor.
#[test]
fn a_floor_lit_evenly_keeps_its_light_wherever_its_pixels_rays_go() {
    let floor = [0.45, 0.6, 0.3].map(|c: f64| (c * 1.70711).min(1.0));
    let is = |c: &[f32; 3]| (0..3).all(|k| (f64::from(c[k]) - floor[k]).abs() < 1e-5);
    let still = frames(CENTRES, "rays", 1).remove(0);
    let [w, h] = SCREEN.map(|s| s as usize);
    let about = |i: usize| [i - w, i, i + w].into_iter().flat_map(|n| n - 1..=n + 1);
    let inside = (w..w * (h - 1)).filter(|i| (1..w - 1).contains(&(i % w)));
    let open: Vec<usize> = inside.filter(|i| about(*i).all(|n| is(&still[n]))).collect();
    assert!(open.len() > 200, "{} pixels see the open floor", open.len());
    let changed = |moved: &Vec<[f32; 3]>| open.iter().filter(|&&i| !is(&moved[i])).count();
    for (cast, count) in [(MOVED, 40), (("half_rays", &[]), 1), (("checkerboard_rays", &[]), 2)] {
        let along = |points| frames(cast, points, count).iter().map(changed).collect::<Vec<_>>();
        let (right, wrong, of) = (along("rays"), along("cam"), open.len());
        println!("{}: of {of} pixels changed in each frame: {right:?}, along the centres' rays {wrong:?}", cast.0);
        assert!(right.iter().all(|&n| n == 0), "{}: of {of} pixels changed in each frame: {right:?}", cast.0);
        assert!(wrong.iter().any(|&n| n > of / 8), "{}: of {of} pixels changed in each frame: {wrong:?}", cast.0);
    }
}

/// The test world by rays moved within their pixels, each frame's picture blended with the last,
/// moved from the camera node `from` gives to the last frame's of the pixels' centres; without,
/// each frame's own.
fn kept(from: Option<&str>) -> BuiltStructure {
    built(|s| {
        let view = s.input("camera data").named("view").field("w", 256).field("h", 160).field("textures", 1);
        let world = s.input("world").named("world");
        let cam = s.node("pinhole_camera").named("cam");
        cam.read("view", view);
        let store = s.node("dense_grid").named("store");
        store.read("changes", world);
        let walk = s.node("dda").named("walk");
        walk.read("volume", store.out("volume"));
        let rays = s.node("jittered_rays").named("rays");
        rays.read("camera", cam.out("camera"));
        rays.read("query", walk.out("query"));
        rays.read("view", view);
        let shade = s.node("face_shade").named("shade");
        shade.read("hits", rays.out("hits"));
        shade.read("view", view);
        for p in ["materials", "sky", "lights", "pictures"] { shade.read(p, world); }
        let Some(from) = from else {
            s.output(shade.out("colour")).named("image");
            return;
        };
        let moved = s.node("bilinear_reprojection").named("moved");
        let blend = s.node("variance_clip_history").named("blend");
        moved.read("colour", shade.out("colour"));
        moved.read("last", blend.out("colour")).late();
        moved.read("hits", rays.out("hits"));
        moved.read("last_hits", rays.out("hits")).late();
        moved.read("camera", if from == "cam" { cam.out("camera") } else { rays.out("camera") });
        let before = s.node("pinhole_camera").named("before");
        before.read("view", view).late();
        moved.read("last_camera", before.out("camera"));
        moved.read("view", view);
        blend.read("colour", shade.out("colour"));
        blend.read("last", moved.out("colour"));
        blend.read("view", view);
        s.output(blend.out("colour")).named("image");
    })
}

/// Of a textured world, whose picture changes within its cells, a picture kept over frames is
/// nearer the mean of many frames' pictures moved from the camera of the rays moved, along which
/// the hits lie, than from that of the pixels' centres, the camera still. While it moves the two
/// are about equally near, and both far nearer than one frame alone.
#[test]
fn a_picture_kept_over_frames_is_moved_from_the_camera_of_its_rays() {
    let lib = &mr_parts::library();
    // The last frames of `count`, the camera coming to rest in the last by `step` cells a frame.
    let run = |from: Option<&str>, step: f64, count: usize, last: usize| -> Vec<Vec<f32>> {
        let mut p = fed(Program::compile(&kept(from), lib).unwrap_or_else(|e| panic!("{e:?}")));
        let mut frame = |k: usize| {
            for (field, end) in [("x", -10.0), ("tx", 16.0)] {
                p.set_input_field("view", field, end + step * (count - 1 - k) as f64).unwrap();
            }
            let image = words::<BTreeMap<_, _>>(frame_stored(&mut p, SCREEN).unwrap()).remove("image");
            image.unwrap().iter().map(|w| f32::from_bits(*w)).collect()
        };
        (0..count).map(&mut frame).collect::<Vec<_>>().split_off(count - last)
    };
    let run = &run;
    let (many, still, moving) = std::thread::scope(|t| {
        let many = t.spawn(|| run(None, 0.0, 128, 128));
        let each = |from| {
            let still = t.spawn(move || run(Some(from), 0.0, 40, 24));
            (still, [33, 34, 35, 36, 37, 38].map(|n| t.spawn(move || run(Some(from), 0.2, n, 1).remove(0))))
        };
        let all = ["cam", "rays"].map(each).map(|(still, moving)| (still.join().unwrap(), moving.map(|f| f.join().unwrap())));
        let [(a, b), (c, d)] = all;
        (many.join().unwrap(), [a, c], [b.to_vec(), d.to_vec()])
    });
    let of = many.len() as f64;
    let mean: Vec<f64> = (0..many[0].len()).map(|i| many.iter().map(|f| f64::from(f[i])).sum::<f64>() / of).collect();
    let off = |f: &Vec<f32>| {
        let squares = f.iter().zip(&mean).map(|(a, b)| (f64::from(*a) - b).powi(2));
        (squares.sum::<f64>() / mean.len() as f64).sqrt()
    };
    let off = |frames: &Vec<Vec<f32>>| frames.iter().map(off).sum::<f64>() / frames.len() as f64;
    let alone = off(&many);
    for (what, frames) in [("still", still), ("moving", moving)] {
        let [centres, moved] = [0, 1].map(|k| off(&frames[k]));
        println!("{what}: off by {moved} from the rays' camera, {centres} from the centres', one frame alone {alone}");
        assert!(moved < 0.7 * alone, "{what}: {moved} from the rays' camera, {alone} one frame alone");
        assert!(what == "moving" || moved < 0.95 * centres, "{what}: {moved} from the rays' camera, {centres} from the centres'");
    }
}
