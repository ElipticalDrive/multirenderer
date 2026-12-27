//! A renderer built through its host in the tests whose definitions are known by names another
//! program may give its own: the way `mine` and the component `own_turned`, each with knobs. A
//! camera view is written and read back by that way, and given on by that component.
use mr_core::{
    Access, Component, Domain, DynNode, FnDecl, InputRole, Io, KnobDecl, Knobs, Mode, OutputRole,
    Way, structure::{Build, Structure},
};
use mr_parts::edges::camera_data::{self, View};
use mr_core::structure::generic::{Read, Write};

mr_core::roles! { in { view } out { view } }

/// A knob of this program's own.
const KNOB: KnobDecl = KnobDecl { default: Some(1.0), range: Some((0.0, 31.0)), step: 1.0, ..KnobDecl::NONE };

/// A view as its stored words, the bits of each turned.
pub struct Mine;

impl Way for Mine {
    const NAME: &'static str = "mine";
    const KNOBS: &'static [KnobDecl] = &[KnobDecl { name: "way_turns", doc: "how many bits each word is turned", ..KNOB }];
    type Value = View;
    fn write(v: &View, k: &Knobs) -> Vec<u8> {
        v.words().iter().flat_map(|w| w.rotate_left(k.get(Self::KNOBS[0].name) as u32).to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], k: &Knobs) -> Result<View, String> {
        let back = |b: &[u8; 4]| u32::from_le_bytes(*b).rotate_right(k.get(Self::KNOBS[0].name) as u32);
        Ok(View::of(&bytes.as_chunks::<4>().0.iter().map(back).collect::<Vec<u32>>()))
    }
}

/// A node of `own_turned`.
struct Kept;

impl DynNode for Kept {
    fn call(&mut self, _: usize, io: &mut Io) {
        let view = *io.read::<View>(In::view);
        io.write(Out::view, view);
    }
}

/// The component this program defines: the view it reads, whatever its knobs say.
pub fn component() -> Component {
    let modes = &[Mode { value: 0.0, name: "near" }, Mode { value: 1.0, name: "far" }];
    let end = KnobDecl { name: "end", default: Some(0.0), doc: "which end is meant", modes, step: 1.0, ..KnobDecl::NONE };
    let turns = KnobDecl { name: "own_turns", doc: "how many turns are meant", ..KNOB };
    let (reads, writes) = (vec![In::view.read(Access::AtAny)], vec![Out::view.write(mr_core::Out::One)]);
    Component {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![camera_data::port(Out::view)],
        knobs: vec![end, turns],
        functions: vec![FnDecl { reads, writes, apis: vec!["scalar"], ..FnDecl::new("view", Domain::Once) }],
        ..Component::new("The view it reads.", mr_core::node_maker(|_| Box::new(Kept)))
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data").named("view");
        let written = s.add(Write).named("written").choice(mr_core::way::<Mine>());
        written.value(view);
        let read = s.add(Read).named("read").of("camera data").choice(mr_core::way::<Mine>());
        read.stream(written.stream);
        let kept = s.own_node("own_turned", component).named("kept");
        kept.read(In::view, read.value);
        s.output(kept.out(Out::view)).named("view");
    }
}
