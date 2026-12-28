use super::*;

fn at(hour: f64, latitude: f64) -> lights::Light {
    day::sun_light(&Day { hour, latitude, day: 80.0 }, 0.0)
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)
}

#[test]
fn known_answers() {
    let noon = at(12.0, 0.0);
    assert!(near(noon.at, [0.0, 1.0, 0.0]), "noon at the equator: the zenith, {noon:?}");
    assert_eq!(noon.strength(), [1.0; 3]);
    assert!(near(at(6.0, 0.0).at, [1.0, 0.0, 0.0]), "hour 6: the horizon east");
    assert!(near(at(18.0, 0.0).at, [-1.0, 0.0, 0.0]), "hour 18: the horizon west");
    for latitude in [0.0, 45.0, -60.0] {
        let night = at(0.0, latitude);
        assert_eq!(night.strength(), [0.0; 3], "midnight at {latitude}");
        assert!(night.at[1] >= 0.0 && night.at.iter().all(|c| c.is_finite()));
    }
    assert!(near(at(0.0, 0.0).at, [0.0, 1.0, 0.0]), "the nadir hands over the zenith");
    for h in 0..=48 {
        let pole = at(f64::from(h) / 2.0, 90.0);
        assert!(pole.at[1].abs() < 1e-6, "latitude 90, hour {}: on the horizon", f64::from(h) / 2.0);
    }
    // At 45 degrees north the noon sun stands 45 degrees up in the south.
    let s = std::f32::consts::FRAC_1_SQRT_2;
    assert!(near(at(12.0, 45.0).at, [0.0, s, s]));
}

#[test]
fn a_unit_vector_never_down_over_hours_and_latitudes() {
    for day in [0.0, 80.0, 172.0, 355.0] {
        for l in -18..=18 {
            for h in 0..=96 {
                let d = Day { hour: f64::from(h) / 4.0, latitude: f64::from(l) * 5.0, day };
                let s = day::sun_light(&d, 0.0);
                let len = s.at.iter().map(|c| c * c).sum::<f32>().sqrt();
                assert!((len - 1.0).abs() < 1e-6, "{d:?}: length {len}");
                assert!(s.at[1] >= 0.0 && s.strength().iter().all(|c| (0.0..=1.0).contains(c)), "{d:?}: {s:?}");
            }
        }
    }
}

#[test]
fn continuous_over_the_horizon() {
    // Around hour 6 at the equator on the equinox, small steps of the hour change the
    // direction and the strength by little, across the horizon both ways.
    let step = 1e-4;
    let mut last = at(6.0 - 100.0 * step, 0.0);
    for i in -99..=100 {
        let now = at(6.0 + f64::from(i) * step, 0.0);
        for k in 0..3 {
            assert!((now.at[k] - last.at[k]).abs() < 1e-3, "direction jumps at {i}");
            assert!((now.strength()[k] - last.strength()[k]).abs() < 1e-3, "strength jumps at {i}");
        }
        last = now;
    }
    assert_eq!(at(6.0 - step, 0.0).strength(), [0.0; 3]);
    assert!(at(6.0 + 10.0 * step, 0.0).strength()[0] > 0.0);
}
