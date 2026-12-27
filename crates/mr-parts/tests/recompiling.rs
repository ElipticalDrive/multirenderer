//! Knobs needing recompilation (`InputKnob::recompiles`): the planted view's `precision`
//! (`planted::sight::PRECISION`) reaches the nodes its value is fed to at compile time. A planted node asking it (`planted::asked`) is
//! made and built differently at two values, on the CPU apart and fused and on the GPU; a change
//! of the value leaves stale exactly the nodes that asked it (`Program::incomplete`); two values
//! reaching one node are refused.
use mr_testing::{recorded, sorted_words, unopened};
use mr_core::compile::said;

use mr_core::{
    Access, Builds, Component, DynNode, FnDecl, BuiltStructure, InputRole, KnobDecl, Knobs, Library,
    Options, Port, Program, Read, Why,
};
use mr_parts::planted;
use mr_testing::{built, placed};
use mr_core::structure::Part as _;

mr_core::roles! { in { x, a, b, size, view } out { out, size } }

mr_core::parts! {
    Planted {
        Size = "size", Asker = "asker", PlainView = "plain_view", TwoAsking = "two_asking",
        OwningPrecision = "owning_precision", OwningOther = "owning_other",
    }
}

const SIZE: [u32; 2] = [16, 12];

fn apis() -> (&'static str, &'static str) {
    mr_parts::planted::apis(&mr_parts::library())
}

/// A list of words over the frame, one `u32` per element.
fn list(name: &'static str) -> Port {
    planted::list(name, apis())
}

/// A function over the frame reading `reads`.
fn over_frame(name: &'static str, reads: Vec<Read>) -> FnDecl {
    planted::over_frame(name, reads, Out::out, apis())
}

const ASKED: &str = "
fn $self.asked(px: vec2<u32>, extent: vec2<u32>) -> u32 {
    return u32($knob.precision);
}
";

const PLAIN: &str = "
fn $self.plain(px: vec2<u32>, extent: vec2<u32>, x: $type.x) -> u32 {
    return x + 5u;
}
";

fn view(name: &'static str) -> Port {
    planted::sight::sight(name, apis().0, apis().1)
}

fn component(inputs: Vec<Port>, f: FnDecl, new: fn(&Knobs) -> Box<dyn DynNode>, scalar: &'static str, wgsl: &'static str) -> Component {
    planted::component(inputs, vec![list("out")], vec![f], new, scalar, wgsl, apis())
}

/// Asks `precision` of its view.
fn asker() -> Component {
    component(vec![list("size"), view("view")], over_frame("asked", vec![]), planted::asked::new, planted::asked::CODE, ASKED)
}

/// Adds 5 to its input `x` over the frame, asking no knob: the knob reaches it, a change
/// leaves it current.
fn plain_view() -> Component {
    let new = |_: &Knobs| -> Box<dyn DynNode> { Box::new(planted::asked::Plain) };
    let code = planted::asked::PLAIN;
    component(vec![list("size"), view("view"), list("x")], over_frame("plain", vec![In::x.read(Access::AtOwn)]), new, code, PLAIN)
}

/// Asks `precision` of two views.
fn two_views() -> Component {
    let inputs = vec![list("size"), view("a"), view("b")];
    component(inputs, over_frame("asked", vec![]), planted::asked::new, planted::asked::CODE, ASKED)
}

/// [`asker`] with a knob of its own named `name`.
fn owning(name: &'static str) -> Component {
    Component { knobs: vec![KnobDecl { name, ..KnobDecl::NONE }], ..asker() }
}

fn library(sources: &recorded::Sources) -> Library {
    let mut lib = recorded::recording(mr_parts::library(), sources, |_| true);
    lib.components_mut().extend([
        (Planted::Size.name(), mr_core::component_maker(|| planted::size(&SIZE, apis()))),
        (Planted::Asker.name(), mr_core::component_maker(asker)),
        (Planted::PlainView.name(), mr_core::component_maker(plain_view)),
        (Planted::TwoAsking.name(), mr_core::component_maker(two_views)),
        (Planted::OwningPrecision.name(), mr_core::component_maker(|| owning("precision"))),
        (Planted::OwningOther.name(), mr_core::component_maker(|| owning("other"))),
    ]);
    lib
}

/// Where the nodes run and whether the CPU's first frame is their dynamic form or the build.
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    CpuApart,
    CpuFused,
    Gpu,
}

fn structure(precision: u32, how: How) -> BuiltStructure {
    built(|s| {
        let gpu = (how == How::Gpu).then(|| s.unit(&["gpu"]));
        let view = s.input("Vec<Sight<0>>").named("view").field("precision", f64::from(precision));
        let z = s.add(Planted::Size).named("z");
        let a = placed(s.add(Planted::Asker).named("a"), gpu);
        let p = placed(s.add(Planted::PlainView).named("p"), gpu);
        a.read(In::size, z.out(Out::size));
        p.read(In::size, z.out(Out::size));
        a.read(In::view, view);
        p.read(In::view, view);
        p.read(In::x, a.out(Out::out)).fuse();
        s.output(p.out(Out::out)).named("p");
    })
}

/// `g` compiled and its sources built; `None` where a device does not open here.
fn compiled(g: &BuiltStructure, builds: Builds) -> Option<(Program, String)> {
    let sources = recorded::Sources::default();
    let p = mr_testing::made(g, &library(&sources), Options { builds, ..Options::default() })?;
    Some((p, std::mem::take(&mut *sources.lock().unwrap()).join("\n")))
}

fn expect(precision: u32) -> Vec<(String, Vec<u32>)> {
    let n = (SIZE[0] * SIZE[1]) as usize;
    vec![("p".into(), vec![precision + 5; n])]
}

/// At two values of `precision` the node asking it gives that value (its reader adds 5), made apart on the CPU and
/// built in the scalar and the WGSL code from `$knob.precision`, whose built sources differ by
/// it; the node not asking it is built the same.
#[test]
fn a_node_asking_a_recompiling_knob_is_built_differently_at_two_values() {
    for how in [How::CpuApart, How::CpuFused, How::Gpu] {
        let builds = if how == How::CpuApart { Builds::Background } else { Builds::Wait };
        // 40 lies above the knob's range: taken as it is, neither refused nor held to it.
        for precision in [8, 12, 40] {
            let Some((mut p, sources)) = compiled(&structure(precision, how), builds) else {
                eprintln!("{how:?}: no device, skipped");
                continue;
            };
            let said = format!("{how:?} precision={precision}");
            assert_eq!(sorted_words(&mut p), expect(precision), "{said}");
            let code = match how {
                How::CpuApart => continue,
                How::CpuFused => format!("Asked::<{precision}>::asked"),
                How::Gpu => format!("return u32({precision});"),
            };
            assert!(sources.contains(&code), "{said}: no `{code}` in\n{sources}");
            assert!(!sources.contains("$knob"), "{said}:\n{sources}");
        }
    }
}

/// A change of `precision` leaves stale the node that asked it and no other, also not the one
/// it reaches without asking; at its own value nothing is stale.
#[test]
fn a_change_of_the_knob_leaves_stale_only_the_nodes_asking_it() {
    let Some((p, _)) = compiled(&structure(8, How::CpuApart), Builds::Background) else { return };
    assert_eq!(p.incomplete("precision", 12.0), ["a"]);
    assert!(p.incomplete("precision", 8.0).is_empty());
    assert!(p.incomplete("precision", 8.3).is_empty(), "read as 8, its nearest step");
    assert!(p.incomplete("headroom", 3.0).is_empty(), "nothing asked the headroom");
}

/// A value between the knob's steps is compiled as the nearest.
#[test]
fn a_recompiling_knob_between_its_steps_is_compiled_at_the_nearest() {
    let mut g = structure(8, How::CpuApart);
    g.inputs[0].fields = vec![("precision".into(), 11.6)];
    let Some((mut p, _)) = compiled(&g, Builds::Background) else { return };
    assert_eq!(sorted_words(&mut p), expect(12));
}

/// Two values of `precision` reaching one node are refused at the node, with both values.
#[test]
fn two_values_reaching_one_node_are_refused() {
    let g = built(|s| {
        let a = s.input("Vec<Sight<0>>").named("a").field("precision", 8);
        let b = s.input("Vec<Sight<0>>").named("b").field("precision", 12);
        let (z, t) = (s.add(Planted::Size).named("z"), s.add(Planted::TwoAsking).named("t"));
        t.read(In::size, z.out(Out::size));
        t.read(In::a, a);
        t.read(In::b, b);
        s.output(t.out(Out::out)).named("t");
    });
    let e = Program::compile_with(&g, &library(&Default::default()), Options::default()).err().expect("refused");
    assert!(e.iter().any(|e| *e == (Why::Conflict, "t") && ["`precision`", "8", "12"].iter().all(|n| e.reason.contains(n))), "{e:?}");
}

/// A recompiling knob reaching a node with a knob of its own of that name is refused at the
/// node, naming the knob, the input it comes by and the component owning the other; of another
/// name it compiles.
#[test]
fn a_recompiling_knob_of_the_name_of_a_nodes_own_knob_is_refused() {
    let compile = |component: Planted| {
        let g = built(|s| {
            let view = s.input("Vec<Sight<0>>").named("view").field("precision", 8);
            let (z, o) = (s.add(Planted::Size).named("z"), s.add(component).named("o"));
            o.read(In::size, z.out(Out::size));
            o.read(In::view, view);
            s.output(o.out(Out::out)).named("o");
        });
        Program::compile_with(&g, &library(&Default::default()), Options::default())
    };
    let e = compile(Planted::OwningPrecision).err().expect("refused");
    let named = |e: &mr_core::Invalid| ["`precision`", "`view`", "`owning_precision`"].iter().all(|n| e.reason.contains(n));
    assert!(e.iter().any(|e| *e == (Why::Conflict, "o") && named(e)), "{e:?}");
    if let Err(e) = compile(Planted::OwningOther) {
        assert!(unopened(&e), "{}", said(&e));
    }
}
