//! A renderer built through its host in the tests with a component of its own on a far machine:
//! `far_view`, a source of one camera view, on a unit of the machine [`MACHINE`], its view read
//! here by `view_kept` (its other component, giving the view it reads), whose view is the output.
//! The view crosses as a raw stream, written there and read here by a way of the program's own.
use mr_core::{
    Access, Component, Domain, DynNode, FnDecl, InputRole, Io, Knobs, OutputRole, Read, Way,
    structure::{Build, Structure},
};
use mr_parts::edges::camera_data::{self, View};

mr_core::roles! { in { view } out { view } }

/// The far machine the component's unit is on.
pub const MACHINE: &str = "far-hosted";

/// The view the component gives.
pub const GIVEN: View = View { eye: [1.0, 2.0, 3.0], target: [4.0, 5.0, 6.0], w: 8, h: 4, fov: 60.0, shift: 0.0, height: 32.0, frame: 0 };

/// A node of `far_view`.
struct Given;

impl DynNode for Given {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::view, GIVEN);
    }
}

/// A node of `view_kept`.
struct Kept;

impl DynNode for Kept {
    fn call(&mut self, _: usize, io: &mut Io) {
        let view = *io.read::<View>(In::view);
        io.write(Out::view, view);
    }
}

/// The function of a component of this program, reading what `reads` names.
fn function(reads: Vec<Read>) -> FnDecl {
    let writes = vec![Out::view.write(mr_core::Out::One)];
    FnDecl { reads, writes, apis: vec!["scalar"], ..FnDecl::new("view", Domain::Once) }
}

/// A component this program defines: a source of the view [`GIVEN`].
pub fn given() -> Component {
    Component {
        outputs: vec![camera_data::port(Out::view)],
        functions: vec![function(vec![])],
        ..Component::new("A source of one camera view.", mr_core::node_maker(|_| Box::new(Given)))
    }
}

/// A component this program defines: the view it reads.
pub fn kept() -> Component {
    Component {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![camera_data::port(Out::view)],
        functions: vec![function(vec![In::view.read(Access::AtAny)])],
        ..Component::new("The view it reads.", mr_core::node_maker(|_| Box::new(Kept)))
    }
}

/// A view as its stored words, the last of them first.
pub struct Backwards;

impl Way for Backwards {
    const NAME: &'static str = "backwards";
    type Value = View;
    fn write(v: &View, _: &Knobs) -> Vec<u8> {
        v.words().iter().rev().flat_map(|w| w.to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], _: &Knobs) -> Result<View, String> {
        let words: Vec<u32> = bytes.as_chunks::<4>().0.iter().rev().map(|b| u32::from_le_bytes(*b)).collect();
        Ok(View::of(&words))
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let there = s.unit(&["cpu"]).named("there").on_machine(MACHINE);
        let given = s.own_node("far_view", given).named("given").within(there);
        let kept = s.own_node("view_kept", kept).named("kept");
        let written = s.node("write").named("written").within(there);
        written.choice(mr_core::way::<Backwards>()).knob("way", "backwards").read("value", given.out("view"));
        let read = s.node("read").named("read").of("camera data");
        read.choice(mr_core::way::<Backwards>()).knob("way", "backwards").read("stream", written.out("stream"));
        kept.read("view", read.out("value"));
        s.output(kept.out("view")).named("view");
    }
}
