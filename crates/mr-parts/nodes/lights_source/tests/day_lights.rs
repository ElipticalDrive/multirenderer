use super::*;

fn at(hour: f64) -> Lights {
    lights(&Day { hour, latitude: 0.0, day: 80.0 })
}

#[test]
fn day_dusk_and_night() {
    assert_eq!(at(12.0).sky, [0.45, 0.65, 1.0]);
    assert_eq!(at(0.0).sky, [0.02, 0.03, 0.06]);
    let dusk = at(18.0).sky;
    assert!(dusk[0] > dusk[2], "reddish at dusk: {dusk:?}");
    let noon = at(12.0);
    assert!(noon.sides[2] > noon.sides[0] && noon.sides[0] > noon.sides[3]);
}

#[test]
fn continuous_over_the_day() {
    let mut last = at(0.0);
    for i in 1..=2400 {
        let now = at(f64::from(i) / 100.0);
        let words = now.sky.iter().chain(&now.sides).zip(last.sky.iter().chain(&last.sides));
        assert!(words.into_iter().all(|(a, b)| (a - b).abs() < 0.05), "a jump at {i}");
        last = now;
    }
}
