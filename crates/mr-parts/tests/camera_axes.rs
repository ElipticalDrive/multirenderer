//! The axes a camera finds on the device from the camera data (`camera::aim_wgsl`), seen through
//! the orthographic camera, whose rays hold them as they are: every ray's direction is the forward
//! axis, and it starts across the view along the other two. Looking along an axis of the cells
//! they are unit vectors exactly, on the CPU and on the GPU. And views made level
//! before they are given, by the rays a camera gives of them.
use mr_core::{BuiltPipeline, Options, CompiledPipeline};
use mr_testing::{built, made, placed, stored_words};
use mr_testing::parts::{CameraSamples, ViewCamera};

/// Pixels across and down.
const SIDE: u32 = 5;

/// The rays of an orthographic camera at `eye` looking at `target`, the camera aimed and asked on
/// the GPU when `gpu`.
fn rays(eye: [f32; 3], target: [f32; 3], gpu: bool) -> BuiltPipeline {
    built(|s| {
        let unit = gpu.then(|| s.unit(&["gpu"]));
        let pose = ["x", "y", "z", "tx", "ty", "tz"].into_iter().zip(eye.into_iter().chain(target));
        let view = s.input("camera data").named("view");
        let view = view.field("w", f64::from(SIDE)).field("h", f64::from(SIDE));
        let view = pose.fold(view, |view, (name, v)| view.field(name, f64::from(v)));
        let cam = placed(s.add(ViewCamera::OrthographicCamera).named("cam"), unit);
        let probe = placed(s.add(CameraSamples::RayProbe).named("probe"), unit);
        cam.view(view);
        probe.camera(cam.camera);
        probe.view(view);
        s.output(probe.rays).named("rays");
    })
}

/// The numbers of those rays; `None` where the device does not open here.
fn given(eye: [f32; 3], target: [f32; 3], gpu: bool) -> Option<Vec<f32>> {
    let mut p = made(&rays(eye, target, gpu), &mr_testing::library(), Options::default())?;
    Some(stored_words(&mut p)["rays"].iter().map(|&w| f32::from_bits(w)).collect())
}

/// Of an image's diagonals, whose pixels are as far across as up: seen from the origin, every ray
/// there starts as far along right as along up, as it does only with both of one length.
#[test]
fn looking_along_an_axis_the_axes_are_unit_vectors_exactly() {
    let _keep = mr_core::Keep::new();
    for gpu in [false, true] {
        for far in [0.37, 5.3, 15.25, 49.0, 1234.567] {
            for (a, sign) in [(0, 1.0), (0, -1.0), (2, 1.0), (2, -1.0)] {
                let mut forward = [0.0; 3];
                forward[a] = sign;
                let Some(rays) = given([0.0; 3], forward.map(|c| c * far), gpu) else {
                    eprintln!("gpu {gpu}: no device, skipped");
                    return;
                };
                let side = SIDE as usize;
                assert_eq!(rays.len(), side * side * 6);
                for (k, ray) in rays.chunks(6).enumerate() {
                    let [x, y] = [k % side, k / side];
                    let at = format!("gpu {gpu}, {far} along {forward:?}, ray {k}: {ray:?}");
                    assert_eq!(ray[3..], forward, "{at}");
                    assert_eq!(ray[a], 0.0, "{at}");
                    if x == y || x + y == side - 1 {
                        assert_eq!(ray[2 - a].abs(), ray[1].abs(), "{at}");
                    }
                }
            }
        }
    }
}

/// Whoever hands in views makes arbitrary ones level (`Viewpoint::level`): the target at the eye's
/// height, and a pinhole camera of the view handed on gives each screen column's rays in one
/// vertical plane (the region `level` of a camera, within its default tolerance).
#[test]
fn arbitrary_views_are_made_level_before_they_are_given() {
    let g = built(|s| {
        let view = s.input("camera data")
            .named("view")
            .field("w", 9)
            .field("h", 7);
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let probe = s.add(CameraSamples::RayProbe).named("probe");
        probe.camera(cam.camera);
        probe.view(view);
        s.output(probe.rays);
        s.output(view).named("given");
    });
    let lib = mr_testing::library();
    let steer = mr_parts::flown::steered(&g, &lib).remove(0).1;
    let given_by = mr_parts::flown::Given::of(&g, &lib).unwrap();
    let mut p = CompiledPipeline::compile(&g, &lib).unwrap();
    let mut seed = 0x9e37_79b9_u32;
    let mut next = |lo: f64, hi: f64| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        lo + (hi - lo) * f64::from(seed) / f64::from(u32::MAX)
    };
    for case in 0..64 {
        let view = [
            ("x", next(-50.0, 50.0)),
            ("y", next(-50.0, 50.0)),
            ("z", next(-50.0, 50.0)),
            ("tx", next(-50.0, 50.0)),
            ("ty", next(-50.0, 50.0)),
            ("tz", next(-50.0, 50.0)),
            ("fov", next(20.0, 100.0)),
            ("shift", next(-1.0, 1.0)),
        ];
        let set = view.map(|(field, v)| (field.to_string(), v)).to_vec();
        let mut words = given_by.words(vec![("view".into(), set)]).unwrap();
        (steer.level)(&mut words[0].2);
        let (name, element, value) = words.remove(0);
        p.set_input(&name, &element, value).unwrap();
        let out = p.next_stored().unwrap();
        let words = |n: &str| out.iter().find(|o| o.0 == n).unwrap().1.clone();
        let given = words("given");
        assert_eq!(given[1], given[4], "case {case}: the target at the eye's height ({view:?})");
        let rays = words("rays");
        let f = |i: usize| f64::from(f32::from_bits(rays[i]));
        for c in 0..9 {
            let at = |y: usize| 6 * (y * 9 + c);
            let ground = (0..7).map(|y| [f(at(y) + 3), f(at(y) + 5)]).max_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1]))).unwrap();
            let len = ground[0].hypot(ground[1]);
            for y in 0..7 {
                let side = (f(at(y) + 3) * ground[1] - f(at(y) + 5) * ground[0]) / len;
                assert!(side.abs() <= 1e-4, "case {case}, column {c}, row {y}: {side} off the column's plane ({view:?})");
            }
        }
    }
}
