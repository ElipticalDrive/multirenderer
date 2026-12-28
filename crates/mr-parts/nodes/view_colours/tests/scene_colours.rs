use super::*;

const SIZE: [u32; 2] = [33, 31];

/// The scenes of a check's seeds, each seen from every pose picked by hand.
fn scenes() -> Vec<Scene> {
    let views = camera_data::poses::picked(SIZE[0], SIZE[1]);
    (1..=3).flat_map(|seed| views.iter().map(move |(_, v)| Scene::new(seed, v))).collect()
}

/// The mean over the pixels of the largest difference of a channel.
fn apart(a: &[Rgb], b: &[Rgb]) -> f64 {
    let far = |(a, b): (&Rgb, &Rgb)| (0..3).map(|k| f64::from((a[k] - b[k]).abs())).fold(0.0, f64::max);
    a.iter().zip(b).map(far).sum::<f64>() / a.len() as f64
}

/// Twice as many rays along each side move the truth by less than a fiftieth of what the
/// picture of one ray per pixel is from it, and that distance itself by less than a thousandth, over all scenes; and the truth stays in [0, 1].
#[test]
fn more_rays_move_the_truth_little() {
    let (mut plain, mut finer, mut moved) = (0.0, 0.0, vec![0.0; 3]);
    for s in scenes() {
        let truth = s.truth(SIZE, SIDE);
        assert!(truth.iter().flat_map(|c| c.0).all(|v| (0.0..=1.0).contains(&v)));
        let one: Vec<Rgb> = (0..SIZE[0] * SIZE[1]).map(|i| Rgb(s.seen([i % SIZE[0], i / SIZE[0]], SIZE))).collect();
        plain += apart(&one, &truth);
        finer += apart(&one, &s.truth(SIZE, 2 * SIDE));
        for (m, side) in moved.iter_mut().zip([SIDE / 4, SIDE / 2, SIDE]) {
            *m += apart(&s.truth(SIZE, side), &s.truth(SIZE, 2 * side));
        }
    }
    println!("one ray {plain:.5}, by twice the rays {finer:.5}, moved by twice the rays from {} per side on {moved:.5?}", SIDE / 4);
    assert!(moved[2] < plain / 50.0, "{moved:?} of {plain}");
    assert!((plain - finer).abs() < plain / 1000.0, "{plain} against {finer}");
}

/// The filter's weights are those of its paper at whole distances (8/9, 1/18, 0, by hand), and
/// add up to one at every place, so it changes no flat field.
#[test]
fn the_filter_keeps_a_flat_field() {
    for (d, want) in [(0.0, 8.0 / 9.0), (1.0, 1.0 / 18.0), (-1.0, 1.0 / 18.0), (2.0, 0.0)] {
        assert!((mitchell(d) - want).abs() < 1e-12, "{d}: {}", mitchell(d));
    }
    // As many columns and rows as rays.
    for a in 0..2 {
        let mut met: Vec<u32> = places(16).iter().map(|(at, _)| at[a]).collect();
        met.sort();
        assert!(met.into_iter().eq(0..256));
    }
    for i in 0..10 {
        let all: f64 = (-2..=2).map(|k| mitchell(f64::from(k) + f64::from(i) / 10.0)).sum();
        assert!((all - 1.0).abs() < 1e-12, "{all}");
    }
    let flat = Scene { solids: vec![], ..Scene::new(1, &View { w: SIZE[0], h: SIZE[1], ..View::EMPTY }) };
    assert!(flat.truth(SIZE, 4).iter().all(|c| *c == Rgb(GROUND)));
}
