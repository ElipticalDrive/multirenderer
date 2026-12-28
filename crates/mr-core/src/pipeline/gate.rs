//! What a gate on an edge states: its knobs. What it does stands in [`crate::gate`].
use crate::{KnobDecl, Mode, Spacing};

/// The knobs a gate has.
pub const KNOBS: &[KnobDecl] = &[
    KnobDecl {
        name: "latency",
        default: Some(0.0),
        doc: "how long each piece is held back, in milliseconds",
        range: Some((0.0, 1000.0)),
        ..KnobDecl::NONE
    },
    KnobDecl {
        name: "bandwidth",
        default: Some(0.0),
        doc: "how fast the link carries bytes, in megabytes (10^6 bytes) per second; 0: unlimited",
        range: Some((0.0, 1000.0)),
        ..KnobDecl::NONE
    },
    KnobDecl {
        name: "piece",
        default: Some(1400.0),
        doc: "the most bytes of a value one piece carries (a whole number from 1)",
        range: Some((1.0, 65536.0)),
        step: 1.0,
        spacing: Spacing::Logarithmic,
        ..KnobDecl::NONE
    },
    KnobDecl {
        name: "loss",
        default: Some(0.0),
        doc: "the share of pieces the relay drops, from 0 to 1",
        range: Some((0.0, 1.0)),
        ..KnobDecl::NONE
    },
    KnobDecl {
        name: "seed",
        default: Some(0.0),
        doc: "the seed of the generator deciding which pieces are dropped (a whole number from 0)",
        range: Some((0.0, 255.0)),
        step: 1.0,
        ..KnobDecl::NONE
    },
    KnobDecl {
        name: "resend",
        default: Some(0.0),
        doc: "1: a dropped piece is sent again on the receiver's notice, arriving late; 0: it leaves zeros",
        modes: &[Mode { value: 0.0, name: "off" }, Mode { value: 1.0, name: "on" }],
        ..KnobDecl::NONE
    },
];
