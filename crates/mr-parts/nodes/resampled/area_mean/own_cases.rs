//! The sizes it is checked at beside the one its inputs' type gives both views, 33 by 31.
use crate::edges::camera_data::{self, View};
use crate::nodes::resampled::In;
use mr_core::{picked::give, scoring::OwnCases};
use mr_core::FnDecl;

pub fn cases() -> Vec<OwnCases> {
    let cases = [
        ("the same size: the picture itself", 33, 31),
        ("twice as large: every pixel four times", 66, 62),
        ("a whole number of pixels to one along, one down", 11, 31),
        ("one pixel: the mean of all", 1, 1),
        ("smaller, no whole number of times", 20, 17),
        ("larger, no whole number of times", 50, 45),
        ("smaller along, larger down", 14, 70),
        ("larger along, smaller down", 80, 9),
    ];
    let views = cases.map(|(why, w, h)| (why, View { w, h, ..View::EMPTY }));
    let given = FnDecl { apis: vec!["scalar"], ..give(mr_core::Out::One) };
    vec![OwnCases::of("to", camera_data::port(In::to), given, views.to_vec())]
}
