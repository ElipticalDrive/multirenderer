//! Labels (`mr_core::label`) of what is made of the shipped worlds: a planted node folding a
//! world's changes states its output labelled. After its state starts over its input is given all
//! that is held, joined into one value: the first word for word of a world that stands still, whose
//! label it keeps; another of one edited while it runs, whose label is another too, though the node
//! holds the same.
use mr_core::{
    Node, Domain, DynInstance, FnDecl, Io, Library, OutputRole, Port, CompiledPipeline, Read, Value, Write,
    far::Code, label::Label, model::Access,
};
use mr_parts::feed::{Fed, Feeder};
use mr_core::pipeline::Part as _;

mr_core::roles! { in { changes } out { out } }

mr_core::parts! { Planted { Folds = "folds" } }

/// Counts the values it folded.
struct Folds(u32);
impl DynInstance for Folds {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.write(Out::out, self.0);
    }
}

fn num(name: &'static str) -> Port {
    let upload = |v: &Value| vec![*v.downcast_ref::<u32>().expect("a number")];
    Port::of::<u32>(name).stored(mr_core::Stored::new(1, upload, |w, _, _| Box::new(w.first().copied().unwrap_or(0))))
}

/// The type of the worlds' values that are changes.
fn changes() -> Port {
    let members = mr_parts::worlds().into_iter().flat_map(|w| w.1.members());
    members.map(|m| m.1).find(|p| p.changes.is_some()).expect("a world that changes")
}

/// The library with `folds`, its code of a planted digest.
fn library() -> Library {
    let folds = Node {
        inputs: vec![Port { name: "changes", ..changes() }],
        outputs: vec![num("out").labelled()],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::AtAny }, Read::State],
            writes: vec![Write::State, Out::out.write(mr_core::Out::One)],
            apis: mr_parts::library().native_apis(),
            ..FnDecl::new("fold", Domain::Once)
        }],
        doc: "Counts the values it folded.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Folds(0))))
    }
    .passive();
    let mut lib = mr_parts::library();
    lib.nodes_mut().push((Planted::Folds.name(), mr_core::node_maker(move || folds.clone())));
    lib.with_code(Code::of(&[("folds", "d")], &[("folds", &["folds"])], &[], &[]))
}

/// `folds` fed world `world`.
fn fed(world: &str) -> Fed {
    let s = mr_core::Pipeline::default();
    let folds = s.add(Planted::Folds).named("folds");
    folds.read(In::changes, s.input(&changes().category_name()).named("world"));
    s.output(folds.out(Out::out)).named("out");
    let compiled = CompiledPipeline::compile(&s.built().unwrap(), &library()).unwrap_or_else(|e| panic!("{e:?}"));
    Fed::with(compiled, world).unwrap()
}

/// The names of the worlds with changes to give, each as it stands and, where it has the setting,
/// edited while it runs.
fn worlds() -> Vec<(&'static str, bool)> {
    let of = |w: &mr_parts::World| w.members().iter().any(|m| m.1.ty == changes().ty);
    let ways = |w: &mr_parts::World| if w.settings.iter().any(|s| s.name == EDITS) { vec![false, true] } else { vec![false] };
    let all = mr_parts::worlds().into_iter().filter(|w| of(&w.1));
    all.flat_map(|(name, w)| ways(&w).into_iter().map(move |edited| (name, edited))).collect()
}

/// The setting saying how many cells a world changes a value.
const EDITS: &str = "edits";

fn label(f: &mut Fed) -> Label {
    f.run_once().unwrap();
    f.compiled.labels()[0].2.clone().unwrap()
}

/// The next value of the changes `feeder` gives.
fn value(feeder: &mut Feeder) -> Vec<u32> {
    feeder.values(&[]).remove(0).2
}

#[test]
fn a_world_joined_after_a_swap_keeps_its_label_where_it_is_its_first_value() {
    let mut said = [0, 0];
    for (world, edited) in worlds() {
        let of = || {
            let mut f = fed(world);
            // A feeder beside it, giving the same values.
            let mut beside = Feeder::of_world(&f.compiled.inputs(), world).unwrap();
            for feeder in [&mut f.feeder, &mut beside] {
                (0..usize::from(edited)).for_each(|_| feeder.set("world", EDITS, 24.0).unwrap());
            }
            (f, beside)
        };
        let ((mut f, mut beside), mut again) = (of(), of().0);
        let first = value(&mut beside);
        let labels = [label(&mut f), label(&mut f), label(&mut f)];
        assert_eq!(labels, [label(&mut again), label(&mut again), label(&mut again)], "{world}: two pipelines");
        assert_eq!([labels[0] == labels[1], labels[1] == labels[2]], [!edited; 2], "{world}: edited {edited}");
        (0..2).for_each(|_| _ = value(&mut beside));
        f.compiled.start_over("folds").unwrap();
        let after = label(&mut f);
        let same = beside.values(&["world".into()]).remove(0).2 == first;
        assert_eq!(after == labels[0], same, "{world}: edited {edited}");
        assert_eq!(same, !edited, "{world}");
        assert!(!edited || !labels.contains(&after) && after != label(&mut again), "{world}: told apart from what came one by one");
        said[usize::from(edited)] += 1;
    }
    assert!(said.iter().all(|&n| n > 0), "standing and edited: {said:?}");
}
