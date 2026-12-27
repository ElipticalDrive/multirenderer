//! A renderer with a receiver of its own of the world's changes, wanting the cells about the eye of
//! its view alone: what a view moved comes to want is not there yet.
use std::collections::BTreeSet;

use mr_core::{
    Access, Choice, Component, Domain, DynNode, FnDecl, Io, Library, Out, Port, Read, Stored, Write,
    structure::Structure,
};
use mr_parts::edges::{camera_data::{self, View}, the_world::{self, geometry, world_state}};

/// Gives the eye's place along x and how many cells it holds there.
#[derive(Default)]
struct AboutTheEye {
    held: BTreeSet<[i32; 3]>,
    runs: u32,
}

/// The box wanted about an eye at `x`.
fn about(x: i32) -> ([i32; 3], [i32; 3]) {
    ([x, -500, -500], [x + 4, 500, 500])
}

impl DynNode for AboutTheEye {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.runs += 1;
        let x = io.input::<View>(2).eye[0].round() as i32;
        // The world's geometry, the member read, stands after the inputs declared.
        for c in io.input::<geometry::Value>(3).iter() {
            if c.material == 0 { self.held.remove(&c.cell) } else { self.held.insert(c.cell) };
        }
        let told = io.value(1).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state());
        let (lo, hi) = about(x);
        let there = self.held.iter().filter(|c| (lo[0]..hi[0]).contains(&c[0])).count();
        io.put(0, vec![x as u32, there as u32]);
        let wanted = world_state::Entry { lo, hi, info: 0, priority: 0.0, mark: world_state::Mark::Wanted, as_of: 0 };
        let as_of = told.map_or(0, |t| t.serial);
        io.put(1, world_state::State { serial: self.runs, as_of, entries: vec![wanted], ..Default::default() }.value());
    }
}

/// The library with the receiver, `looks`.
pub fn library() -> Library {
    let mut lib = mr_parts::library();
    let numbers = Stored::new(1, |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(), |w, _, _| Box::new(w.to_vec()));
    let some = [Choice::new::<AboutTheEye>(mr_core::strategy::STRATEGY, "some", &[], ())];
    let looks = Component {
        inputs: vec![
            the_world::port("changes").reads("geometry").strategies(some),
            world_state::port("told").hears("changes"),
            camera_data::port("view"),
        ],
        outputs: vec![Port::of::<Vec<u32>>("seen").stored(numbers), world_state::port("wish").says("changes")],
        functions: vec![FnDecl {
            reads: (0..3).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: (0..2).map(|port| Write::Output { port, how: Out::One }).collect(),
            apis: lib.native_apis(),
            ..FnDecl::new("f", Domain::Once)
        }],
        ..Component::new("A receiver of the cells about the eye.", mr_core::node_maker(|_| Box::new(AboutTheEye::default())))
    };
    lib.components_mut().push(("looks", mr_core::component_maker(move || looks.clone())));
    lib
}

/// The renderer: `seen`, what its receiver gives.
pub fn build(s: &Structure) {
    let looks = s.node("looks").named("looks");
    looks.read("changes", s.input(&the_world::port("").category_name()).named("world"));
    looks.read("view", s.input(&camera_data::port("").category_name()).named("view"));
    s.output(looks.out("seen")).named("seen");
}
