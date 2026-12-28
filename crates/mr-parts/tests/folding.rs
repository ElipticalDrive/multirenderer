//! Folding ([`mr_parts::folding`]) leaves every output word as it was: three pipelines on the GPU
//! give the same words folded and not, and what folding removed from their shaders is printed.
//! A post effect at the knob value that makes it give its input (the vignette's strength 0)
//! behind the spine, whose branch on that value folding decides; the spine lit by shadow rays,
//! every node on the device; the spine with its storage's open function compiled into the
//! device's caller (fused). The planted forms, each folded or left, are the backend's own test
//! (its `fold_planted`).
use mr_core::{BuiltPipeline, Options};
use mr_core::compile::StoredOutput;
use mr_parts::folding::{self, Removed};
use mr_testing::{behind_the_output, compiled, run_stored, pipeline_fed};

const SIZE: [u32; 2] = [64, 40];

/// `g`'s stored outputs of one run with folding on or off, with what folding removed
/// meanwhile; `None` where the GPU cannot be opened here.
fn run(g: &BuiltPipeline, on: bool) -> Option<(Vec<StoredOutput>, Removed)> {
    let before = folding::tally();
    let mut p = compiled(g, &mr_parts::library(), Options { fold: on, ..Options::default() })?.unwrap_or_else(|e| panic!("{e:?}\n{g}"));
    let out = run_stored(&mut p, SIZE).unwrap_or_else(|e| panic!("{e}\n{g}"));
    let after = folding::tally();
    let less = |a: usize, b: usize| a - b;
    let removed = Removed {
        branches: less(after.branches, before.branches),
        loops: less(after.loops, before.loops),
        operations: less(after.operations, before.operations),
        statements: less(after.statements, before.statements),
        expressions: less(after.expressions, before.expressions),
        functions: less(after.functions, before.functions),
        declarations: less(after.declarations, before.declarations),
    };
    Some((out, removed))
}

/// The library's vignetting technique with a knob for its strength, by what it states.
fn vignetting(lib: &mr_core::Library) -> String {
    let stated = |c: &mr_core::Node| {
        c.tested.is_some() && mr_core::meta::job(&lib.made(), c).contains(&("effect", "vignetting")) && c.knobs.iter().any(|k| k.name == "strength")
    };
    let found = lib.nodes().iter().map(|(n, _)| *n).find(|n| lib.node(n).is_some_and(|c| stated(&c)));
    found.expect("a vignetting technique").to_string()
}

/// `g` with every node on the device (a unit `gpu` added).
fn on_the_device(mut g: BuiltPipeline) -> BuiltPipeline {
    mr_testing::all_on_gpu(&mut g);
    g
}

#[test]
fn three_pipelines_give_the_same_words_folded_and_not() {
    let lib = mr_parts::library();
    let mut off = behind_the_output(&lib, &pipeline_fed("spine walk.place=gpu prim.place=gpu shade.place=gpu"), &vignetting(&lib));
    let post = off.instances.iter_mut().find(|n| n.id == "post").expect("the post effect");
    post.unit = Some("gpu".into());
    post.knobs.push(("strength".into(), 0.0));
    let pipelines = [
        ("a post effect at its off value", off),
        ("shadow rays on the device", on_the_device(pipeline_fed("spine"))),
        ("the fused spine", pipeline_fed("spine walk.place=gpu prim.place=gpu shade.place=gpu")),
    ];
    for (what, g) in &pipelines {
        let Some((made, none)) = run(g, false) else {
            eprintln!("SKIPPED: no GPU");
            return;
        };
        assert_eq!(none, Removed::NONE, "{what}: nothing folded with folding off");
        let (folded, removed) = run(g, true).unwrap();
        println!("{what}: {removed:?}");
        assert!(removed.statements > 0 && removed.expressions > 0, "{what}: something folded: {removed:?}");
        assert_eq!(made.len(), folded.len());
        for ((name, a, _), (_, b, _)) in made.iter().zip(&folded) {
            assert!(a == b, "{what}: output {name} differs folded");
        }
    }
}
