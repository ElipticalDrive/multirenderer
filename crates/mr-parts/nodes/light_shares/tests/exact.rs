use super::*;
use crate::edges::ray_query::{Hit, Plain, Reach};

/// [`super::seen_fraction`] where every surface stops a ray, in one number.
fn seen_fraction<Q: RayQuery<Plain>>(query: &Q, origin: [f32; 3], light: &Light, far: f32) -> f64 {
    super::seen_fraction::<_, _, _, _, _, 1>(query, None::<&Panes<Q>>, origin, light, far, true, 64)[0]
}

/// A roof: the plane y = 1 where x is at least `edge` (every z). Seen from the
/// origin with the light straight up (u = +x, v = -z), it blocks the disc of radius r where its x
/// is at least edge / r: a straight outline.
struct Roof {
    edge: f32,
}

impl RayQuery<Plain> for Roof {
    fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Plain>> {
        if ray.dir[1] <= 0.0 {
            return None;
        }
        let t = (1.0 - ray.origin[1]) / ray.dir[1];
        let x = ray.origin[0] + ray.dir[0] * t;
        (reach.holds(t) && x >= self.edge).then_some(Hit { material: 1, ..Hit::MISS })
    }
}

/// As far as a light reaches here.
const FAR: f32 = 1000.0;
const UP: [f32; 3] = [0.0, 1.0, 0.0];
const RADIUS: f32 = 0.0625;

/// A direction light straight up whose disc has radius `r` at distance 1.
fn light(r: f32) -> Light {
    Light::direction(UP, [1.0; 3], 1.0, 2.0 * r.atan())
}
/// [`seen_fraction`]'s bound per straight edge of the outline across a disc.
const BOUND: f64 = 130.0 / 4096.0;

/// The true fraction of the unit disc seen where the part with x at least `e` is hidden.
fn seen_beyond(e: f64) -> f64 {
    let e = e.clamp(-1.0, 1.0);
    1.0 - (e.acos() - e * (1.0 - e * e).sqrt()) / std::f64::consts::PI
}

/// In the open 1, under a roof over the whole disc 0, at a straight edge through the disc's
/// centre 1/2, and at edges anywhere across it the analytic fraction, each within the bound.
#[test]
fn the_true_fraction_knows_its_answers() {
    assert_eq!(seen_fraction(&Roof { edge: 1.0e9 }, [0.0; 3], &light(RADIUS), FAR), 1.0);
    assert_eq!(seen_fraction(&Roof { edge: -1.0e9 }, [0.0; 3], &light(RADIUS), FAR), 0.0);
    let half = seen_fraction(&Roof { edge: 0.0 }, [0.0; 3], &light(RADIUS), FAR);
    assert!((half - 0.5).abs() <= BOUND, "through the centre: {half}");
    for i in -20..=20 {
        let e = f64::from(i) / 16.0;
        let got = seen_fraction(&Roof { edge: (e * f64::from(RADIUS)) as f32 }, [0.0; 3], &light(RADIUS), FAR);
        assert!((got - seen_beyond(e)).abs() <= BOUND, "edge at {e}: {got} against {}", seen_beyond(e));
    }
    assert_eq!(seen_fraction(&Roof { edge: 0.0 }, [0.0; 3], &light(0.0), FAR), 0.0);
    assert_eq!(seen_fraction(&Roof { edge: 1.0e-3 }, [0.0; 3], &light(0.0), FAR), 1.0);
}

/// The places' share against the true fraction over 4096 pixels at a roof's edge half the
/// radius off the centre (true fraction 0.80): each pixel's share of 8 rays is k / 8, off the
/// fraction by up to 1, but unbiased for places uniform on the disc, so the mean over M pixels
/// is within 4 sigma / sqrt M (sigma at most 1 / (2 sqrt 8)) plus the quadrature's bound of it.
/// Places drawn wrongly (all in one half of the disc, or the radius halved) miss that by far:
/// the scenario a reference at the technique's own places cannot catch.
#[test]
fn places_drawn_wrongly_are_caught_against_the_true_fraction() {
    let (rays, m) = (8u32, 4096u32);
    let roof = Roof { edge: RADIUS * 0.5 };
    let truth = seen_fraction(&roof, [0.0; 3], &light(RADIUS), FAR);
    let limit = 4.0 * 0.5 / f64::from(rays * m).sqrt() + BOUND;
    let mean = |place: &dyn Fn([u32; 2], u32) -> [i32; 2]| {
        let sum: f64 = (0..m).map(|i| sampled::<_, _, _, _, _, 1>(&roof, None::<&Panes<Roof>>, [0.0; 3], &light(RADIUS), FAR, true, (0..rays).map(|k| drawn(place([i % 64, i / 64], k))))[0]).sum();
        sum / f64::from(m)
    };
    let right = mean(&direct::place);
    assert!((right - truth).abs() <= limit, "the technique's places: mean {right}, true {truth}, limit {limit}");
    let one_half = mean(&|px, k| {
        let [a, b] = direct::place(px, k);
        [-a.abs(), b]
    });
    let halved = mean(&|px, k| direct::place(px, k).map(|c| c / 2));
    for (name, wrong) in [("one half of the disc", one_half), ("the radius halved", halved)] {
        assert!((wrong - truth).abs() > 4.0 * limit, "{name}: mean {wrong}, true {truth}, limit {limit}");
    }
}

/// A point light 2 above the origin and 1 / 4 across is there the disc of radius 1 / 16 at
/// distance 1: a roof at height 1 hiding all of x above 0 leaves half of it, one from x = 1 /
/// 32 (half its radius) on 0.804 of it, by the quadrature and by the techniques' places over
/// many pixels; without a diameter it is all or nothing. An ambient light is whole under any
/// roof.
#[test]
fn a_point_light_with_a_diameter_is_seen_as_a_disc() {
    let lamp = |diameter| Light::point([0.0, 2.0, 0.0], [1.0; 3], 1.0).wide(diameter);
    for (edge, seen) in [(0.0, 0.5), (0.03125, 0.804), (-1.0, 0.0), (1.0, 1.0)] {
        let got = seen_fraction(&Roof { edge }, [0.0; 3], &lamp(0.25), FAR);
        assert!((got - seen).abs() <= BOUND, "a roof from {edge}: {got}, not {seen}");
        let m = 4096u32;
        let sum: f32 = (0..m).map(|i| super::super::panes::across::<Plain, _, Plain, Roof, _, 1>(&Roof { edge }, None::<&Panes<Roof>>, [0.0; 3], &lamp(0.25), FAR, UP, [i % 64, i / 64], 8, true)[0]).sum();
        assert!((f64::from(sum) / f64::from(m) - seen).abs() <= 0.02, "a roof from {edge}, by places: {}", sum / m as f32);
    }
    assert_eq!(seen_fraction(&Roof { edge: 0.03125 }, [0.0; 3], &lamp(0.0), FAR), 1.0);
    assert_eq!(seen_fraction(&Roof { edge: -1.0 }, [0.0; 3], &Light::ambient([1.0; 3], 1.0), FAR), 1.0);
}

/// A corner of a roof: the plane y = 1 where x and z are both at least `edge`.
struct Corner {
    edge: f32,
}

impl RayQuery<Plain> for Corner {
    fn cast(&self, ray: &Ray, reach: Reach) -> Option<Hit<Plain>> {
        if ray.dir[1] <= 0.0 {
            return None;
        }
        let t = (1.0 - ray.origin[1]) / ray.dir[1];
        let [x, z] = [0, 2].map(|k| ray.origin[k] + ray.dir[k] * t);
        (reach.holds(t) && x >= self.edge && z >= self.edge).then_some(Hit { material: 1, ..Hit::MISS })
    }
}

/// An area light of the square x, z from -1 to 1 at y = 2 (its centre straight above the origin,
/// u = +x, v = +z, at distance 2), seen from the origin: under a [`Corner`] at y = 1 a ray to
/// the light's place (x, z) meets the roof at (x / 2, z / 2).
fn square() -> Light {
    Light::area([0.0, 2.0, 0.0], [1.0; 3], 1.0, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
}

/// The square's shape bound per straight edge of the outline.
const SQUARE: f64 = 127.0 / 4096.0;

/// A roof over the light's places x and z beyond 0.75 hides the corner 0.25 x 0.25 of the 2 x 2
/// square: 1 - 1 / 64 = 0.984375 seen, within the bound of its two straight edges; the unit
/// disc, the shape a parallelogram was sampled on before, has no place there and would see it
/// all. A corner beyond 0.5 (1 - 1/16 = 0.9375 seen): the square's places (`Shape::place`)
/// average to the true fraction over 4096 pixels as the disc's do in
/// [`places_drawn_wrongly_are_caught_against_the_true_fraction`].
#[test]
fn an_area_light_is_seen_across_its_square() {
    assert_eq!(lights::shape(&square()), lights::Shape::Square);
    assert_eq!(lights::Shape::Square.bound(64), SQUARE);
    let roof = Corner { edge: 0.375 };
    let got = seen_fraction(&roof, [0.0; 3], &square(), FAR);
    assert!((got - 63.0 / 64.0).abs() <= 2.0 * SQUARE, "the corner beyond 0.75: {got}");
    let on_disc = lights::Shape::Disc.cells(64).iter().filter(|&&[x, y]| x >= 0.75 && y >= 0.75).count();
    assert_eq!(on_disc, 0, "the disc has places in the corner");
    let (rays, m) = (8u32, 4096u32);
    let roof = Corner { edge: 0.25 };
    let truth = seen_fraction(&roof, [0.0; 3], &square(), FAR);
    assert!((truth - 0.9375).abs() <= 2.0 * SQUARE, "the corner beyond 0.5: {truth}");
    let limit = 4.0 * 0.5 / f64::from(rays * m).sqrt() + 2.0 * SQUARE;
    let sum: f64 = (0..m).map(|i| sampled::<_, _, _, _, _, 1>(&roof, None::<&Panes<Corner>>, [0.0; 3], &square(), FAR, true, (0..rays).map(|k| drawn(lights::Shape::Square.place([i % 64, i / 64], k))))[0]).sum();
    let mean = sum / f64::from(m);
    assert!((mean - truth).abs() <= limit, "the square's places: mean {mean}, true {truth}, limit {limit}");
}
