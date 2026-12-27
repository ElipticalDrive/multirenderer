//! Everything a program can state of a renderer, by made-up names.
use mr_core::structure::{Build, Gate, Structure};
use mr_core::structure::generic::{Join, Split};
use super::made_up::{Camera, Walk};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let k = s.unit(&["dev"]).named("k").cores(2);
        let both_of = s.unit(&["dev", "dev1"]).named("both-of");
        let idle = s.unit(&["dev2"]).named("idle");
        s.unit(&["dev3"]).named("away").cores(1).on_machine("elsewhere");
        idle.driven_by(k);
        let all = s.work_group(&[k, both_of]).named("all");
        s.default_unit(k);
        s.fallback("elsewhere", k);
        let view = s.input("some category")
            .named("view")
            .field("x", 1)
            .field("y", 2.5)
            .field("far", -3e38);
        let for_2 = s.input("other").named("for");
        s.input("other").named("unread");
        let cam = s.add(Camera).named("cam").knob("tilt", 1).knob("roll", -0.0).knob("tilt", 0.1);
        let n2nd = s.add(Walk::SomeWalk).named("2nd").within(both_of).api("some_api").on(&["dev1"]);
        let split = s.add(Walk::SomeWalk)
            .named("split")
            .within(both_of)
            .on(&["dev", "dev1"])
            .knob("a", 1)
            .knob("b", 2)
            .knob("c", 3)
            .knob("d", 4)
            .knob("e", 5)
            .knob("f", 6)
            .knob("g", 7);
        s.add(Walk::SomeWalk).named("alone").within(all).api("some_api");
        let cut = s.add(Split).named("cut").by("some way").of("some category");
        let whole_again = s.add(Join).named("whole-again").by("some way");
        let lit = s.group("some members").named("lit");
        let both = s.group("other members").named("both").member("a", split.out);
        s.group("other").named("unread-too");
        lit.member("colour", cam.camera).member("far.light", for_2).member("inside", both);
        cam.pose(view);
        split.pose(view);
        split.camera(cam.camera.fuse());
        split.rays(cam.rays.apart());
        split.last(split.next.iterated());
        n2nd.kept(split.next.late());
        n2nd.changes(cam.chunks.asynchronous().knob("waiting", f64::INFINITY));
        split.changes(cam.chunks
            .asynchronous()
            .knob("waiting", 3)
            .observe("chunks")
            .gate(Gate::default())
            .gate(Gate::default().knob("latency", 20))
            .gate(Gate::default().knob("latency", 5).knob("bandwidth", 12.5)));
        n2nd.lights(for_2.observe("lights"));
        n2nd.lit(lit.late());
        n2nd.a(both.out("a"));
        cut.whole(split.out);
        whole_again.pieces(cut.pieces);
        s.output(split.out).named("shown");
        s.output(whole_again.whole).named("again");
        s.output(lit).named("whole");
        s.output(for_2).named("given");
    }
}
