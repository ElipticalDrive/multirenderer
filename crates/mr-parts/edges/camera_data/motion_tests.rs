use super::*;
use crate::same_bits::Made;

/// The motion followed to the default number of terms.
const VELOCITY: usize = 1;

/// A camera at `eye` looking by `yaw` and `pitch`, told `before` (the newest first), `passed`
/// microseconds after the last.
fn told(eye: [f64; 3], [yaw, pitch]: [f64; 2], before: &[View], passed: u32, terms: usize, jumped: bool) -> View {
    let to = [yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()];
    let at = View { eye: eye.map(|c| c as f32), target: [0, 1, 2].map(|k| (eye[k] + to[k]) as f32), ..View::EMPTY };
    let mut words = at.words();
    let before: Vec<Vec<u32>> = before.iter().map(|b| b.words()).collect();
    tell(&mut words, &before, passed, terms, jumped);
    View::of(&words)
}

/// Paths flown: a second of each, at rates from 10 to 1000 views a second, at speeds from standing
/// to the fly window's fastest and its turning by keys, from places up to `far` from the origin.
/// Every two views of each `terms` + 1 one after the other, by `check` (the later first).
fn flown(far: f64, terms: usize, mut check: impl FnMut(&View, &View)) {
    let mut m = Made::new(5);
    for path in 0..400 {
        let mut eye = m.point(-far as f32, far as f32).map(f64::from);
        let (mut yaw, mut pitch) = (f64::from(m.tie(-3.0, 3.0)), f64::from(m.tie(-1.0, 1.0)));
        let speed = m.dir().map(|c| f64::from(c) * [0.0, 1.0, 10.0, 40.0][path % 4]);
        let (turn, up) = ([0.0, 1.5, -1.5][path % 3], [0.0, 0.3][path % 2]);
        let rate = [10.0, 60.0, 165.0, 1000.0][path / 4 % 4];
        let mut views: Vec<View> = vec![];
        for n in 0..(rate as usize).min(60) {
            // No two of one length.
            let passed = (1e6 / rate * f64::from(m.tie(0.5, 1.5))) as u32;
            let dt = f64::from(passed) * 1e-6;
            // Neither steady: it speeds up and slows down.
            let pace = 1.0 + (n as f64 * 0.7).sin();
            eye = [0, 1, 2].map(|k| eye[k] + speed[k] * dt * pace);
            (yaw, pitch) = (yaw + turn * dt * pace, (pitch + up * dt).min(1.55));
            let now = told(eye, [yaw, pitch], &views, passed, terms, false);
            views.iter().take(terms).for_each(|then| check(&now, then));
            views.insert(0, now);
            views.truncate(terms.max(1));
        }
    }
}

/// A view leads back to as many views before it as it has terms, however unevenly the camera moved
/// and turned: from places within 128 of the origin, to within a 4096th of a unit.
#[test]
fn a_view_leads_back_to_as_many_before_it_as_it_has_terms() {
    for terms in 1..=MOST {
        for far in [0.0, 128.0, 4096.0] {
            let (mut most, mut n) = (0.0_f32, 0);
            flown(far, terms, |now, then| {
                most = most.max(now.off(then, terms));
                n += 1;
            });
            println!("{terms} terms, within {far}: {n} pairs of views, at most {most:e} off");
            assert!(n > 5000 && most < if far > 128.0 { 1.0 / 128.0 } else { 1.0 / 4096.0 }, "{terms} terms, within {far}: {most}");
        }
    }
}

/// Moving evenly, it leads back past the views its motion was told from too.
#[test]
fn an_even_motion_leads_back_to_every_view() {
    let mut views: Vec<View> = vec![];
    for n in 0..100 {
        let n = f64::from(n);
        views.insert(0, told([0.1 * n, 0.0, -0.02 * n], [0.01 * n, 0.002 * n], &views, 6000, VELOCITY, false));
    }
    // The last eight.
    let off = views[1..9].iter().map(|then| views[0].off(then, VELOCITY)).fold(0.0, f32::max);
    println!("over eight views: {off:e}");
    assert!(off < 1.0 / 4096.0, "{off}");
}

/// A view set where it is has no motion, and leads back to none before it; so does one moved by
/// whoever tells nothing, by what it moved.
#[test]
fn a_view_set_elsewhere_leads_back_to_none() {
    let first = told([0.0; 3], [0.3, 0.0], &[], 5000, VELOCITY, false);
    assert_eq!(first.motion, Motion::default());
    let moved = told([0.1, 0.0, 0.0], [0.3, 0.0], &[first], 5000, VELOCITY, false);
    let set = told([3.0, 0.0, 4.0], [0.3, 0.0], &[moved, first], 5000, VELOCITY, true);
    assert_eq!((set.motion.terms, set.motion.moment), (Motion::default().terms, 10000));
    assert!((set.off(&first, VELOCITY) - 5.0).abs() < 1e-5);
    let untold = View { motion: Motion::default(), ..moved };
    assert!((untold.off(&first, VELOCITY) - 0.1).abs() < 1e-6);
    // Turned in place, by the way the point before it went.
    let turned = View { motion: Motion::default(), ..told([0.0; 3], [0.3 + std::f64::consts::PI, 0.0], &[first], 5000, VELOCITY, false) };
    assert!((turned.off(&first, VELOCITY) - 2.0).abs() < 1e-5);
    // Followed by no term, any motion told is none.
    assert!((moved.off(&first, 0) - 0.1).abs() < 1e-6);
}

/// The clock of a camera told to stand stands, so the view is the same value; it goes on by the time
/// passed since the view last given when the camera moves again, at the speed it moves at.
#[test]
fn a_standing_camera_is_one_value() {
    let one = told([0.0; 3], [0.3, 0.0], &[], 5000, VELOCITY, false);
    let two = told([1.0, 0.0, 0.0], [0.3, 0.0], &[one], 5000, VELOCITY, false);
    let rests = told([1.0, 0.0, 0.0], [0.3, 0.0], &[two], 5000, VELOCITY, false);
    assert_eq!((rests.motion.terms, rests.motion.moment), (Motion::default().terms, two.motion.moment));
    assert_eq!(told([1.0, 0.0, 0.0], [0.3, 0.0], &[rests], 5000, VELOCITY, false), rests);
    let goes = told([2.0, 0.0, 0.0], [0.3, 0.0], &[rests], 5000, VELOCITY, false);
    assert!((goes.motion.terms[0][0] - 200.0).abs() < 1e-3 && goes.off(&rests, VELOCITY) < 1e-6);
}

/// The view made level is told no turning up or down: looking up while moving, it still leads back.
#[test]
fn a_level_view_leads_back() {
    let knobs = [("level", 1.0)];
    let level = |v: View| {
        let mut words = v.words();
        (super::super::LEVEL.apply)(&mut words, 0, &knobs);
        View::of(&words)
    };
    let one = told([0.0; 3], [0.3, 0.0], &[], 5000, VELOCITY, false);
    let two = told([0.1, 0.0, 0.0], [0.35, 0.2], &[one], 5000, VELOCITY, false);
    assert!(level(two).off(&level(one), VELOCITY) < 1e-5, "{}", level(two).off(&level(one), VELOCITY));
}
