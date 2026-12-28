//! This API's extension: its code of the forms shared types state ([`mr_core::Element::FORM`]),
//! by the name every API knows each type by, and of the combines types state
//! ([`mr_core::Element::COMBINE`]), by the combine's name. To the rest of the code it is part of
//! the API.
use mr_core::{CombineCode, Combined, Element, FormCode};

use crate::image::Rgb;

/// The forms' code: a function putting one element in the form, the knobs' values given in the
/// order the type states them.
pub(crate) const FORMS: &[(&str, FormCode)] = &[("Rgb", FormCode::Native(|e, k| {
    let c = e.downcast_mut::<Rgb>().expect("an Rgb");
    *c = rgb(*c, k);
}))];

/// Light as written: each channel saturated at 2^headroom (the knob `headroom`, whole bits),
/// below zero kept.
#[inline]
fn rgb(c: Rgb, k: &[f64]) -> Rgb {
    let top = (k[0] as u32 as f32).exp2();
    Rgb(c.0.map(|x| x.min(top)))
}

/// `e` in the form [`FORMS`] holds at `at`, the knobs' values `knobs`: what built code calls.
#[inline]
pub fn formed<T: 'static>(mut e: T, at: usize, knobs: &[f64]) -> T {
    match FORMS[at].1 {
        FormCode::Native(f) => f(&mut e, knobs),
        FormCode::Text(_) => unreachable!("this API's forms are native"),
    }
    e
}

/// The combines' code: into the earlier element's words the later one's, word by word.
pub(crate) const COMBINES: &[(&str, CombineCode)] = &[
    ("u32 sum", CombineCode::Native(|a, b| a.iter_mut().zip(b).for_each(|(x, y)| *x = x.wrapping_add(*y)))),
    ("f32 sum", CombineCode::Native(|a, b| {
        a.iter_mut().zip(b).for_each(|(x, y)| *x = (f32::from_bits(*x) + f32::from_bits(*y)).to_bits())
    })),
];

/// The sink of a scatter over a grid of `extent` combined as `T` states ([`Element::COMBINE`]), by
/// the code of that combine [`COMBINES`] holds.
pub fn combined<T: Element>(extent: [u32; 2]) -> Combined<T> {
    let name = T::COMBINE.expect("a type stating its combine").name;
    match COMBINES.iter().find(|c| c.0 == name) {
        Some((_, CombineCode::Native(f))) => Combined::new(extent, *f),
        Some((_, CombineCode::Text(_))) => unreachable!("this API's combines are native"),
        None => panic!("this API's extension holds no code of `{name}`"),
    }
}
