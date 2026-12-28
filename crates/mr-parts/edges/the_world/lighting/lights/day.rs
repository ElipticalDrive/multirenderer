//! The sun's place in the sky at an hour of a day, for generators of a day's light: knobs
//! `hour` (0 to 24, fractions allowed, local solar time: 12 the sun's highest), `latitude`
//! (degrees, -90 to 90, north positive) and `day` (of the year, 0 the first of January; 80
//! the March equinox). Axes: +x east, +y up, +z south.
//!
//! The plain solar-position rule: the declination d = 23.44 deg sin(2 pi (day - 80) / 365),
//! the hour angle h = 15 deg (hour - 12), and with the latitude p the direction towards the sun
//! east = -cos d sin h, up = sin p sin d + cos p cos d cos h,
//! north = cos p sin d - sin p cos d cos h,
//! a unit vector by construction (a rotation of the celestial pole's frame); its `up` is the
//! sine of the sun's elevation.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::{LightKind, Light};
use crate::setting;
use mr_core::{Element, InputKnob, KnobDecl, Knobs, Vec3};

/// The knobs of a day's light: the hour, the latitude, the day of the year, at the default day
/// `default`, which the node having them states.
pub const fn knobs(default: Day) -> [KnobDecl; 3] {
    [
        setting::share("hour", default.hour, (0.0, 24.0), "local solar time, 0 to 24 (12: noon)"),
        setting::share("latitude", default.latitude, (-90.0, 90.0), "degrees north (negative: south), -90 to 90"),
        setting::share("day", default.day, (0.0, 365.0), "day of the year from 0 (80: the March equinox)"),
    ]
}

/// The day the world's input node states as its default, the one a world is fed at before its knobs act.
pub(crate) const SHOWN: Day = Day { hour: 12.0, latitude: 45.0, day: 80.0 };

/// The day as knobs of the world's input node: the hour, latitude and day the world is shown
/// at, acting on its lights ([`follow`]).
pub(crate) const INPUT_KNOBS: &[InputKnob] = &[input_knob(0), input_knob(1), input_knob(2)];

const fn input_knob(i: usize) -> InputKnob {
    InputKnob { knob: knobs(SHOWN)[i], apply: follow, member: "lighting.lights", recompiles: false, widens: false }
}

/// One light of a world's list in its stored form as the day of `knobs` makes it: the light the
/// day feeds, the list's first ([`super::feed`]) where it is a direction light, made the whole
/// [`sun_light`] of that day at its own size; every other light, the world's own of any kind,
/// left as it is. Made from the knobs' values alone, so made twice it is the same.
pub(crate) fn follow(words: &mut [u32], at: usize, knobs: &[(&str, f64)]) {
    let light = Light::read(words);
    if at != 0 || light.kind != LightKind::Direction {
        return;
    }
    let of = |name: &str, shown: f64| knobs.iter().find(|k| k.0 == name).map_or(shown, |k| k.1);
    let day = Day { hour: of("hour", SHOWN.hour), latitude: of("latitude", SHOWN.latitude), day: of("day", SHOWN.day) };
    let mut sun = vec![];
    sun_light(&day, light.size).write(&mut sun);
    words.copy_from_slice(&sun);
}

/// The hour, latitude and day a node is made with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub hour: f64,
    pub latitude: f64,
    pub day: f64,
}

impl Day {
    /// From the knobs of [`knobs`].
    pub fn of(k: &Knobs) -> Day {
        Day { hour: k.get("hour"), latitude: k.get("latitude"), day: k.get("day") }
    }

    /// The unit direction towards the sun (x east, y up, z south), in f64; below the horizon
    /// too (y negative).
    pub fn sun(&self) -> [f64; 3] {
        let d = (23.44f64.to_radians()) * (std::f64::consts::TAU * (self.day - 80.0) / 365.0).sin();
        let h = (15.0 * (self.hour - 12.0)).to_radians();
        let p = self.latitude.to_radians();
        let east = -d.cos() * h.sin();
        let up = p.sin() * d.sin() + p.cos() * d.cos() * h.cos();
        let north = p.cos() * d.sin() - p.sin() * d.cos() * h.cos();
        [east, up, -north]
    }

    /// The sine of the sun's elevation, -1 to 1 (0 on the horizon).
    pub(crate) fn elevation(&self) -> f64 {
        self.sun()[1]
    }
}

/// The smooth step: 0 at or below `lo`, 1 at or above `hi`, 3 w^2 - 2 w^3 between (w the
/// share of the way), its slope continuous.
pub(crate) fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let w = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    w * w * (3.0 - 2.0 * w)
}

/// The colour `a` turning into `b` by the share `w` (0: `a`, 1: `b`).
pub fn blend(a: [f64; 3], b: [f64; 3], w: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * w)
}

/// `c` as f32.
pub fn narrow(c: [f64; 3]) -> Vec3 {
    c.map(|x| x as f32)
}

/// The sun of `d` as a direction light of angular size `size` (radians), s the sine of the
/// sun's elevation: towards the sun mirrored in the horizon plane (up taken as |s|: a unit
/// vector never down, continuous over the horizon), its intensity smooth(0, 0.1, s), its
/// colour (1, 0.5, 0.2) turning white by smooth(0, 0.5, s).
pub(crate) fn sun_light(d: &Day, size: f32) -> Light {
    let [x, s, z] = d.sun();
    let colour = blend([1.0, 0.5, 0.2], [1.0; 3], smooth(0.0, 0.5, s));
    Light::direction(super::unit(narrow([x, s.abs(), z])), narrow(colour), smooth(0.0, 0.1, s) as f32, size)
}

/// The knob of the sun's angular size, radians (0: a point, the hard shadow exactly).
pub(crate) fn size_knob(default: f64) -> KnobDecl {
    setting::share("sun_size", default, (0.0, 1.5), "the sun's angular size, radians (0: hard shadows)")
}

/// `own` and then the setting of [`size_knob`] at the default `size`, made once for each of
/// both (the worlds are listed anew each time they are asked for); the day is the world input's
/// knobs ([`INPUT_KNOBS`]).
pub(crate) fn with_day(own: &'static [KnobDecl], size: f64) -> &'static [KnobDecl] {
    type Made = HashMap<(usize, usize, u64), &'static [KnobDecl]>;
    static MADE: OnceLock<Mutex<Made>> = OnceLock::new();
    let mut made = MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let of = (own.as_ptr() as usize, own.len(), size.to_bits());
    made.entry(of).or_insert_with(|| Box::leak(own.iter().copied().chain([size_knob(size)]).collect()))
}

/// The lights of a world's settings' values, the same each value: the sun of [`sun_light`] alone
/// at the day [`SHOWN`], of the size of the last setting, that of [`size_knob`] (as
/// [`crate::edges::the_world::world`] places it); the world input's knobs make it follow the
/// day ([`INPUT_KNOBS`]).
pub fn feed(values: &[f64]) -> crate::Feed {
    let size = *values.last().expect("the sun's size");
    let mut words = vec![];
    Element::write(&sun_light(&SHOWN, size as f32), &mut words);
    Box::new(move || words.clone())
}
