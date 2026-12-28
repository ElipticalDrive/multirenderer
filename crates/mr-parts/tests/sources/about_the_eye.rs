//! A renderer with a receiver of its own of the world's changes, wanting the cells about the eye of
//! its view alone: what a view moved comes to want is not there yet.
use std::collections::BTreeSet;

use mr_core::{
    Access, Choice, Node, Domain, DynInstance, FnDecl, InputRole, Io, Library, OutputRole, Port,
    PortRole, Stored, pipeline::Pipeline,
};
use mr_parts::edges::{camera_data::{self, View}, the_world::{self, volume, world_state}};
use mr_parts::parts::WorldSource;
use mr_core::pipeline::Part as _;

mr_core::roles! { in { changes, told, view } out { seen, wish } }

mr_core::parts! { Planted { Looks = "looks" } }

/// Gives the eye's place along x and how many cells it holds there.
struct AboutTheEye {
    /// The world's volume, the member of its input `changes` it reads.
    volume: PortRole,
    held: BTreeSet<[i32; 3]>,
    /// Where the eye was as it wanted something last, and how many wants it has said.
    wants: Option<i32>,
    wanted: u32,
}

/// The box wanted about an eye at `x`.
fn about(x: i32) -> ([i32; 3], [i32; 3]) {
    ([x, -500, -500], [x + 4, 500, 500])
}

impl DynInstance for AboutTheEye {
    fn call(&mut self, _: usize, io: &mut Io) {
        let x = io.read::<View>(In::view).eye[0].round() as i32;
        for c in io.read::<volume::Value>(self.volume).iter() {
            if c.material == 0 { self.held.remove(&c.cell) } else { self.held.insert(c.cell) };
        }
        let told = io.read_value(In::told).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state());
        self.wanted += u32::from(self.wants.replace(x) != Some(x));
        let (lo, hi) = about(x);
        let there = self.held.iter().filter(|c| (lo[0]..hi[0]).contains(&c[0])).count();
        io.write(Out::seen, vec![x as u32, there as u32]);
        let wanted = world_state::Entry { lo, hi, info: 0, priority: 0.0, mark: world_state::Mark::Wanted, as_of: 0 };
        let as_of = told.map_or(0, |t| t.serial);
        io.write(Out::wish, world_state::State { serial: self.wanted, as_of, entries: vec![wanted], ..Default::default() }.value());
    }
}

/// The library with the receiver, `looks`.
pub fn library() -> Library {
    let mut lib = mr_parts::library();
    let numbers = Stored::new(1, |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(), |w, _, _| Box::new(w.to_vec()));
    let some = [Choice::new::<AboutTheEye>(mr_core::strategy::STRATEGY, "some", &[], ())];
    let looks = Node {
        inputs: vec![
            the_world::port(In::changes).reads("volume").strategies(some),
            world_state::port(In::told).hears("changes"),
            camera_data::port(In::view),
        ],
        outputs: vec![Port::of::<Vec<u32>>("seen").stored(numbers), world_state::port(Out::wish).says("changes")],
        functions: vec![FnDecl {
            reads: [In::changes, In::told, In::view].map(|i| i.read(Access::AtAny)).to_vec(),
            writes: [Out::seen, Out::wish].map(|o| o.write(mr_core::Out::One)).to_vec(),
            apis: lib.native_apis(),
            ..FnDecl::new("f", Domain::Once)
        }],
        doc: "A receiver of the cells about the eye.",
        ..Node::new(mr_core::instance_maker(|k| {
            let volume = k.member_read(In::changes, "volume").expect("the member it reads");
            Box::new(AboutTheEye { volume, held: BTreeSet::new(), wants: None, wanted: 0 })
        }))
    };
    lib.nodes_mut().push((Planted::Looks.name(), mr_core::node_maker(move || looks.clone())));
    lib
}

/// The renderer: `seen`, what its receiver gives.
pub fn build(s: &Pipeline) {
    let looks = s.add(Planted::Looks).named("looks");
    looks.read(In::changes, s.add(WorldSource::Forest).named("world").cells);
    looks.read(In::view, s.input(&camera_data::port(PortRole::UNNAMED).category_name()).named("view"));
    s.output(looks.out(Out::seen)).named("seen");
}
