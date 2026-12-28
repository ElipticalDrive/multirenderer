//! A history starts over by itself where the view does not go on from the one it was made of
//! (`colour_history`), told by the view's own motion alone: nobody names it. Each on the CPU and on a
//! GPU, the spine's picture blended with its last. That the WGSL finds the camera as far off as the Rust
//! is seen by where each starts over.
use mr_core::{BuiltPipeline, pipeline::Timing};
use mr_parts::{Viewpoint, flown::{Given, Pose, steered}};
use mr_testing::{end, instance_of, link, pipeline};
use std::{sync::Arc, time::Duration};

const SIZE: [u32; 2] = [40, 25];

/// The spine with a history of its picture, shown before the picture itself, `tolerance` its knob.
fn with_history(gpu: bool, tolerance: Option<f64>) -> BuiltPipeline {
    let mut g = pipeline("spine");
    let picture = g.outputs[0].1.clone();
    let mut history = instance_of("history", "temporal_accumulate");
    history.knobs.extend(tolerance.map(|t| ("tolerance".into(), t)));
    if gpu {
        g.topology.units.push(mr_core::UnitSpec::on("gpu", &["gpu"]));
        history.unit = Some("gpu".into());
    }
    g.instances.push(history);
    let mut last = link("history.colour", "history.last");
    last.timing = Timing::Late;
    g.edges.extend([link(&picture.to_string(), "history.colour"), link("view", "history.view"), last]);
    g.outputs = vec![("image".into(), end("history.colour")), ("bare".into(), picture)];
    g
}

/// A picture of both outputs: the history's, the present one.
type Pictures = [Arc<[u32]>; 2];

/// A renderer whose camera a host flies.
struct Flown {
    p: mr_testing::Running,
    given: Given,
    name: String,
    steer: Viewpoint,
    pose: Pose,
    now: Duration,
    /// How far along x the camera is moved after its motion is told, which so says nothing of it.
    off: f32,
}

impl Flown {
    /// `None` where the device does not open here.
    fn new(g: &BuiltPipeline) -> Option<Flown> {
        let lib = mr_parts::library();
        let p = mr_testing::running(mr_testing::made(g, &lib, Default::default())?);
        let (name, steer) = steered(g, &lib).into_iter().next().unwrap();
        let pose = Pose::of(g, &lib, &name, &steer).unwrap();
        Some(Flown { p, given: Given::of(g, &lib).unwrap(), name, steer, pose, now: Duration::ZERO, off: 0.0 })
    }

    /// Gives the view of its next run, 6 ms on, told its motion (`Some(jumped)`) or none.
    fn give(&mut self, told: Option<bool>) {
        let (eye, target) = self.pose.look();
        let size = SIZE.map(f64::from);
        let fields = self.steer.set(eye, target).into_iter().chain([("w".into(), size[0]), ("h".into(), size[1])]);
        let mut views = self.given.words(vec![(self.name.clone(), fields.collect())]).unwrap();
        self.now += Duration::from_millis(6);
        if let Some(jumped) = told {
            self.given.moved(&mut views, self.now, jumped);
        }
        for (name, element, mut words) in views {
            for x in [0, 3] {
                words[x] = (f32::from_bits(words[x]) + self.off).to_bits();
            }
            self.p.compiled.set_input(&name, &element, words).unwrap();
        }
    }

    fn run(&mut self) -> Pictures {
        let out = self.p.run_once().unwrap();
        ["image", "bare"].map(|name| out.iter().find(|o| o.name == name).unwrap().words.clone())
    }

    /// Its next run, at its pose.
    fn next(&mut self, told: Option<bool>) -> Pictures {
        self.give(told);
        self.run()
    }

    /// Flown on by a step, turning.
    fn fly(&mut self) {
        self.pose.eye = [self.pose.eye[0] + 0.1, self.pose.eye[1] + 0.05, self.pose.eye[2] - 0.03];
        self.pose.turn(0.02, -0.003);
    }
}

/// Where a jump goes.
fn elsewhere(pose: Pose) -> Pose {
    Pose { eye: [pose.eye[0] + 3.0, pose.eye[1] + 1.0, pose.eye[2]], yaw: pose.yaw + 0.2, ..pose }
}

/// Runs `test` on both devices, those not here left out.
fn on_each(tolerance: Option<f64>, test: impl Fn(&str, &dyn Fn() -> Flown)) {
    let _keep = mr_core::Keep::new();
    for gpu in [false, true] {
        let g = with_history(gpu, tolerance);
        if Flown::new(&g).is_none() {
            eprintln!("gpu {gpu}: SKIPPED, no device");
            continue;
        }
        test(if gpu { "gpu" } else { "cpu" }, &|| Flown::new(&g).unwrap());
    }
}

/// The first picture after a jump is that of a renderer started there; the next is blended.
#[test]
fn the_first_picture_after_a_jump_is_a_fresh_ones() {
    on_each(None, |on, new| {
        let mut p = new();
        for _ in 0..3 {
            p.fly();
            p.next(Some(false));
        }
        p.pose = elsewhere(p.pose);
        let mut fresh = new();
        fresh.pose = p.pose;
        let (after, first) = (p.next(Some(true)), fresh.next(Some(false)));
        assert!(after == first, "{on}: not a fresh one's");
        for p in [&mut p, &mut fresh] {
            p.fly();
        }
        let (after, second) = (p.next(Some(false)), fresh.next(Some(false)));
        assert!(after == second && after[0] != after[1], "{on}: the run after");
    });
}

/// The same where no run read the view of the jump, only one flown on from there, given before any
/// ran; and where none read a view of a flight without a jump, it goes on.
#[test]
fn a_jump_is_learnt_by_who_did_not_read_its_view() {
    on_each(None, |on, new| {
        for jumps in [true, false] {
            let mut p = new();
            for _ in 0..3 {
                p.fly();
                p.next(Some(false));
            }
            if jumps {
                p.pose = elsewhere(p.pose);
            }
            p.fly();
            p.give(Some(jumps));
            p.fly();
            let [image, bare] = p.next(Some(false));
            assert_eq!(image == bare, jumps, "{on}, jumps {jumps}");
        }
    });
}

/// Moving evenly, turning, and standing, told so, it never starts over.
#[test]
fn a_told_motion_never_starts_it_over() {
    on_each(None, |on, new| {
        let mut p = new();
        p.next(Some(false));
        for k in 0..40 {
            match k {
                0..15 => p.pose.go([0.1, 0.0, 0.02]),
                15..30 => p.pose.turn(0.02, 0.004),
                _ => {}
            }
            // Standing long enough, the blend is the picture itself: only the start is looked at.
            let [image, bare] = p.next(Some(false));
            assert!(k > 33 || image != bare, "{on}, run {k}: started over");
        }
    });
}

/// Moved by whoever tells nothing of it, it starts over each time; standing, it goes on.
#[test]
fn a_motion_not_told_starts_it_over() {
    on_each(None, |on, new| {
        let mut p = new();
        p.next(None);
        for k in 0..5 {
            p.fly();
            let [image, bare] = p.next(None);
            assert!(image == bare, "{on}, run {k}: went on");
        }
        p.fly();
        p.next(Some(false));
        p.fly();
        let [image, bare] = p.next(Some(false));
        assert!(image != bare, "{on}: told, it goes on");
    });
}

/// What the tests above see where nothing starts over: tolerating any jump, the old picture stays.
#[test]
fn a_jump_tolerated_leaves_the_old_picture() {
    on_each(Some(1024.0), |on, new| {
        let mut p = new();
        for _ in 0..3 {
            p.fly();
            p.next(Some(false));
        }
        p.pose = elsewhere(p.pose);
        let [image, bare] = p.next(Some(true));
        assert!(image != bare, "{on}: nothing of the old picture is left");
    });
}

/// The devices find a camera as far off, to 1 in 1000, following none of its motion to as many
/// terms as there are: moved further and further past where its motion leads, the history starts over
/// from the same place on.
#[test]
fn a_camera_is_as_far_off_on_every_device() {
    let _keep = mr_core::Keep::new();
    for terms in 0..=3 {
        let mut from = vec![];
        for gpu in [false, true] {
            let mut g = with_history(gpu, Some(1.0));
            mr_testing::set_field(&mut g, "view", "motion_terms", Some(f64::from(terms)));
            let Some(mut p) = Flown::new(&g) else {
                eprintln!("gpu {gpu}: SKIPPED, no device");
                continue;
            };
            p.pose.turn(0.4, 0.3);
            // Whether it starts over in a run so far off, a flight speeding up and slowing down behind it.
            let start = p.pose;
            let mut over = |off: f32| {
                (p.off, p.pose) = (0.0, start);
                p.next(Some(true));
                for steps in [1, 3, 2] {
                    (0..steps).for_each(|_| p.fly());
                    p.off = if steps == 2 { off } else { 0.0 };
                    let [image, bare] = p.next(Some(false));
                    if steps == 2 {
                        return image == bare;
                    }
                }
                unreachable!("the last is of 2 steps")
            };
            let (mut on, mut off) = (0.0, 2.0);
            assert!(!over(on) && over(off), "gpu {gpu}, {terms} terms");
            for _ in 0..12 {
                let half = (on + off) / 2.0;
                if over(half) { off = half } else { on = half }
            }
            println!("gpu {gpu}, {terms} terms: from {on} to {off}");
            from.push(on);
        }
        assert!(from.iter().all(|f| (f - from[0]).abs() < 1e-3), "{terms} terms: {from:?}");
    }
}
