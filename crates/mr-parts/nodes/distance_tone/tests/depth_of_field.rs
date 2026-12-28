use crate::image::Rgb;
use super::{NodeInstance, blur, reach};
use crate::edges::field::{self, mean::rounded};
use crate::edges::ray_query::{Hit, Plain};
use crate::same_bits::Made;

/// Over made runs and distances (some on and beside the multiples of `range`) and knob
/// settings: each pixel is the correctly rounded mean of its (2 r + 1)^2 window, r its
/// reach; reach 0 or a pixel in focus gives the input bit for bit (but -0); r is the f64
/// rule min(R, floor(|t - focus| / range)) but where |t - focus| lies within two f32 steps
/// of a multiple of `range`, which are counted.
#[test]
fn each_pixel_is_the_rounded_mean_of_its_window_of_its_own_reach() {
    let mut m = Made::new(29);
    let (mut near, mut wide) = (0, [0; 5]);
    for round in 0..300u32 {
        let size = [1 + m.below(11), 1 + m.below(9)];
        let colour = |m: &mut Made| match round % 3 {
            0 => m.point(-1.0, 3.0),
            1 => [m.tie(0.0, 1.0), m.tie(0.0, 1.0), m.tie(0.0, 1.0)],
            _ => [[0.0; 3], [0.5, 1.0, 0.25]][m.below(2) as usize],
        };
        let n = (size[0] * size[1]) as usize;
        let colours: Vec<Rgb> = (0..n).map(|_| colour(&mut m)).map(Rgb).collect();
        let instance = NodeInstance {
            focus: [0.0, 16.0, 3.5][m.below(3) as usize],
            range: [8.0, 0.75, 3.0, 0.0][m.below(4) as usize],
            reach: m.below(5),
        };
        let hits: Vec<Hit<Plain>> = (0..n)
            .map(|_| match m.below(4) {
                0 => Hit::MISS,
                1 => Hit::new(instance.focus + instance.range * m.below(6) as f32, [0; 3], 1),
                _ => Hit::new(m.point(0.0, 60.0)[0], [0; 3], 1),
            })
            .collect();
        for y in 0..size[1] {
            for x in 0..size[0] {
                let h = hits[(y * size[0] + x) as usize];
                let r = reach(&instance, &h);
                wide[r as usize] += 1;
                if h.material != 0 && instance.range > 0.0 {
                    let d = (f64::from(h.t) - f64::from(instance.focus)).abs();
                    let want = (d / f64::from(instance.range)).floor().min(f64::from(instance.reach));
                    if f64::from(r) != want {
                        let k = (d / f64::from(instance.range)).round();
                        let step = f64::from(h.t.abs().max(instance.focus.abs())) * f64::from(f32::EPSILON);
                        assert!((d - k * f64::from(instance.range)).abs() <= 2.0 * step, "{h:?} {r} {want}");
                        near += 1;
                    }
                } else {
                    assert_eq!(r, instance.reach);
                }
                let got = blur(&instance, &colours, [x, y], size, &h);
                let c = colours[(y * size[0] + x) as usize];
                if r == 0 {
                    assert_eq!(got.map(f32::to_bits), c.map(|v| (v + 0.0).to_bits()));
                }
                let r = r as i32;
                let window: Vec<_> = (-r..=r)
                    .flat_map(|dy| (-r..=r).map(move |dx| [dx, dy]))
                    .map(|d| field::clamped_at(&colours, [x, y], d, size))
                    .collect();
                let want = [0, 1, 2].map(|k| rounded(&window.iter().map(|p| (p[k], 1)).collect::<Vec<_>>()));
                assert_eq!(got.map(f32::to_bits), want.map(f32::to_bits), "{x}, {y} of {size:?}");
            }
        }
    }
    assert!(wide.iter().all(|&n| n > 100), "{wide:?} pixels by reach");
    assert!(near < 50, "{near} pixels whose reach turned by rounding");
}
