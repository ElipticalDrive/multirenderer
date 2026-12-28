//! A node instance around another ([`around`], the library's: its own tests plant with it too), for
//! a node with something planted in its calls: made to fail, to give wrong values, watched,
//! timed.
use mr_core::{DynInstance, Io, Library};
use mr_parts::planted::changing::{self, KEPT, TAKE};

pub use mr_parts::planted::around;

/// The node instance `inner` with calls dropped: `drop` says before each whether it is, given the
/// function and what the call sees.
pub fn dropping(inner: Box<dyn DynInstance>, mut drop: impl FnMut(usize, &Io) -> bool + Send + 'static) -> Box<dyn DynInstance> {
    around(inner, move |inner, f, io| {
        if !drop(f, io) {
            inner.call(f, io);
        }
    })
}

/// The planted library ([`changing::library`]), [`KEPT`] missing the runs' readings `drops`
/// says, given the check's seed (a knob `seed`, which every check sets; its range its default alone, so
/// that no end of it is a setting of its own) and how many calls taking them came before.
pub fn losing(drops: fn(u32, usize) -> bool) -> Library {
    let mut lib = changing::library();
    let mut c = lib.node(KEPT).expect("listed");
    if !c.knobs.iter().any(|k| k.name == "seed") {
        c.knobs.push(mr_core::KnobDecl { name: "seed", default: Some(0.0), doc: "the check's seed", range: Some((0.0, 0.0)), ..Default::default() });
    }
    let new = c.new.clone();
    c.new = mr_core::instance_maker(move |k| {
        let (seed, mut calls) = (k.get("seed") as u32, 0);
        dropping(new(k), move |f, _| {
            calls += (f == TAKE) as usize;
            f == TAKE && drops(seed, calls - 1)
        })
    });
    crate::remade(&mut lib, KEPT, mr_core::node_maker(move || c.clone()));
    lib
}
