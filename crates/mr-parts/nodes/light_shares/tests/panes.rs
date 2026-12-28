use super::*;
use crate::edges::ray_query::{Hit, Plain, Reach};

/// As far as a light reaches here.
const FAR: f32 = 1000.0;

/// A roof: the plane y = 1 over x from `from` to `to` (every z).
struct Roof {
    from: f32,
    to: f32,
}

impl RayQuery<Plain> for Roof {
    fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Plain>> {
        if ray.dir[1] <= 0.0 {
            return None;
        }
        let t = (1.0 - ray.origin[1]) / ray.dir[1];
        let x = ray.origin[0] + ray.dir[0] * t;
        (reach.holds(t) && x >= self.from && x <= self.to).then_some(Hit { material: 1, ..Hit::MISS })
    }
}

/// The share of `light` seen at `p` under `roof` by `rays` rays across it at pixel `px`.
fn share(roof: &Roof, p: [f32; 3], light: &Light, px: [u32; 2], rays: u32) -> f32 {
    let dir = lights::toward(light, p);
    let [s] = across::<Plain, _, Plain, Roof, _, 1>(roof, None::<&Panes<Roof>>, p, light, FAR, dir, px, rays, true);
    s
}

/// In the open the whole light, under a roof far wider than the disc none, at a shadow's edge
/// strictly between at a radius above 0 (and wholly one or the other at radius 0).
#[test]
fn open_roofed_and_at_the_edge() {
    let seen = |from, to, radius: f32, rays| {
        let light = Light::direction([0.0, 1.0, 0.0], [1.0; 3], 1.0, 2.0 * radius.atan());
        share(&Roof { from, to }, [0.0, 0.0, 0.25], &light, [3, 5], rays)
    };
    for rays in [1, 4, 8, 16] {
        assert_eq!(seen(1.0e9, 2.0e9, 0.0625, rays), 1.0);
        assert_eq!(seen(-100.0, 100.0, 0.0625, rays), 0.0);
    }
    for rays in [4, 8, 16] {
        let s = seen(0.0, 100.0, 0.0625, rays);
        assert!(s > 0.0 && s < 1.0, "{rays} rays at the edge: {s}");
    }
    assert!([0.0, 1.0].contains(&seen(0.0, 100.0, 0.0, 16)));
}

/// Angular size 0 is one ray along the light's direction, whatever `rays` says: random lights,
/// roofs and points.
#[test]
fn angular_size_0_is_one_shadow_ray() {
    let mut s = 4242u64;
    let mut f = move || (mr_seeded::next(&mut s) >> 8) as f32 / 16_777_216.0;
    let mut hidden = 0;
    for i in 0..4000 {
        let d = lights::unit([f() * 2.0 - 1.0, f() + 1.0 / 16.0, f() * 2.0 - 1.0]);
        let light = Light::direction(d, [1.0; 3], 1.0, 0.0);
        let from = f() * 4.0 - 2.0;
        let roof = Roof { from, to: from + f() * 8.0 };
        let origin = [f() * 4.0 - 2.0, f() * 0.5, f()];
        let one = if roof.cast(&Ray { origin, dir: d }, Reach::to(FAR)).is_none() { 1.0 } else { 0.0 };
        hidden += u32::from(one == 0.0);
        assert_eq!(share(&roof, origin, &light, [i % 320, i % 200], 1 + i % 16), one, "case {i}");
    }
    assert!(hidden > 400 && hidden < 3600, "{hidden} hidden");
}
