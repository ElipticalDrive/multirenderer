//! A renderer built through its host in the tests whose program states knobs of its own: how many
//! tallies it makes, each counting its runs, and, where there are more than four, by how much a last
//! one counts. One tally stands apart, made before them.
use std::sync::Arc;

use mr_core::{
    KnobDecl,
    structure::{Build, Conversion, Structure},
};
use mr_parts::{
    edges::{camera_data::View, field::{Field, Value}},
    image::Rgb,
};

/// What every tally reads: outputs whose nodes share one are made together, one run each frame.
mod black {
    use super::*;

    mr_core::conversion! {
        Blank: "Black, a colour per pixel of the view.";
        takes { view: View }
        gives { colour: Value<Rgb> }
    }

    /// Makes it.
    #[derive(Clone)]
    pub struct Black;

    impl Conversion for Black {
        const NAME: &'static str = "black";
        const DOC: &'static str = "Every colour black.";
        type Is<'s> = Blank<'s>;
        fn run(&mut self, takes: Takes) -> Gives {
            Gives { colour: Arc::new(Field { values: vec![Rgb([0.0; 3]); (takes.view.w * takes.view.h) as usize] }) }
        }
    }
}

mr_core::conversion! {
    Tallied: "Counts its runs.";
    takes { under: Value<Rgb> }
    gives { colour: Value<Rgb> }
}

/// Counts its runs, in steps.
#[derive(Clone)]
pub struct Tally {
    pub by: f32,
    pub runs: u32,
}

impl Conversion for Tally {
    const NAME: &'static str = "tally";
    const DOC: &'static str = "Every colour the number of its runs so far, times `by`.";
    type Is<'s> = Tallied<'s>;
    fn run(&mut self, takes: Takes) -> Gives {
        self.runs += 1;
        Gives { colour: Arc::new(Field { values: vec![Rgb([self.by * self.runs as f32; 3]); takes.under.values.len()] }) }
    }
    fn same(&self, other: &Tally) -> bool {
        self.by == other.by
    }
}

const COUNT: KnobDecl = KnobDecl { name: "count", default: Some(3.0), doc: "how many tallies it makes", range: Some((1.0, 8.0)), step: 1.0, ..KnobDecl::NONE };
const LAST: KnobDecl = KnobDecl { name: "last", default: Some(0.125), doc: "by how much the last of more than four counts", range: Some((0.0, 1.0)), ..KnobDecl::NONE };

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        // Every tally runs every frame, though nothing it reads changes.
        let view = s.input("camera data").named("view").field("w", 8).field("h", 4).field("skip_unchanged", 0).holding::<View>();
        let black = s.add(black::Black).named("black").view(view);
        let apart = s.add(Tally { by: 0.0625, runs: 0 }).named("apart").under(black.colour);
        s.output(apart.colour).named("apart_shown");
        let mut made = 0;
        for k in s.times(COUNT) {
            let tally = s.add(Tally { by: 0.0625, runs: 0 }).named(&format!("tally_{k}")).under(black.colour);
            s.output(tally.colour).named(&format!("shown_{k}"));
            made += 1;
        }
        if made > 4 {
            let last = s.add(Tally { by: s.knob(LAST) as f32, runs: 0 }).named("tally_last").under(black.colour);
            s.output(last.colour).named("last_shown");
        }
    }
}
