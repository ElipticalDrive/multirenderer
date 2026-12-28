use super::*;
use crate::edges::the_world::lighting::lights::LightKind;

#[test]
fn holds_the_sun_and_a_light_of_every_kind() {
    let d = Day { hour: 12.0, latitude: 45.0, day: 80.0 };
    let l = mix(&d, 0.0, 0.2);
    assert_eq!(l[0], day::sun_light(&d, 0.0));
    assert_eq!(l.iter().map(|l| l.kind).collect::<Vec<_>>(), [LightKind::Direction, LightKind::Direction, LightKind::Point, LightKind::Area, LightKind::Ambient]);
    let len = l[1].at.iter().map(|c| c * c).sum::<f32>().sqrt();
    assert!((len - 1.0).abs() < 1e-6 && l[1].at[1] > 0.0);
    assert!(l[2..4].iter().all(|l| l.at.iter().all(|c| c.fract() != 0.0)), "off every face of the grid");
    let ([u, v], squared) = ([l[3].u, l[3].v], |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f32>());
    assert!(squared(u, u) != squared(v, v) && squared(u, v) != 0.0, "its edges told apart");
    assert!(l[2].size > 0.0 && l[2].texture != 0 && l[3].texture != 0);
}
