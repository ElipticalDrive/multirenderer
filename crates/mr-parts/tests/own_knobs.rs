//! A pipeline's own knobs (`sources/counted.rs`): given another value, the pipeline is run again in
//! the process running it, on a thread here and in its host's worker alike, and what it builds is
//! taken over, whatever is untouched going on with its state; what it states no knob for, or
//! outside its range, is refused by name.
use std::path::Path;

use mr_core::{
    Isolated, Options, CompiledPipeline, RendererThread, Shot,
    pipeline::{Build, Builder, Settings},
};

#[path = "sources/counted.rs"]
mod counted;

fn given(words: &[&str]) -> Settings {
    Settings::parse(words.iter().copied()).unwrap()
}

fn built(settings: &Settings) -> Result<mr_core::pipeline::Assembled, String> {
    mr_parts::assembled_with(|s| counted::Renderer.build(s), settings)
}

/// The runs each output shown says its tally counted, in steps of its own.
fn runs(shot: Shot) -> Vec<(String, f32)> {
    let outputs = shot.outputs.unwrap_or_else(|f| panic!("{f}"));
    outputs.iter().map(|o| (o.name.clone(), f32::from_bits(o.words[0]))).collect()
}

fn of(runs: &[(String, f32)], name: &str) -> f32 {
    runs.iter().find(|r| r.0 == name).unwrap_or_else(|| panic!("no `{name}` in {runs:?}")).1
}

#[test]
fn a_count_set_from_three_to_five_makes_five_and_the_others_go_on() {
    let options = Options { deterministic: true, ..Options::default() };
    let builder = Builder::new(built);
    let again = builder.clone();
    let make = move || {
        let a = again.build(&Settings::default(), None).map_err(mr_core::Unmade::from)?;
        CompiledPipeline::compile_with(&a.pipeline, &a.library, options).map_err(mr_core::Unmade::from)
    };
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources/counted.rs");
    let host = mr_parts::host::build(&source).unwrap_or_else(|d| panic!("{d:?}"));
    let all: [Box<dyn Isolated>; 2] = [Box::new(RendererThread::start("thread", make).built_by(builder)), Box::new(mr_parts::host::start(&host, &options))];
    for mut r in all {
        let run = |r: &dyn Isolated| r.shoot(vec![], true).wait().unwrap();
        let step = 0.0625;
        run(&*r);
        let before = runs(run(&*r));
        assert_eq!(before.len(), 4);
        assert_eq!((of(&before, "apart_shown"), of(&before, "shown_2")), (2.0 * step, 2.0 * step));

        let five = r.build(&given(&["count=5"])).wait().unwrap().unwrap();
        let instances = |g: &mr_core::BuiltPipeline| g.instances.iter().filter(|n| n.id.starts_with("tally_")).map(|n| n.id.clone()).collect::<Vec<_>>();
        assert_eq!(instances(&five.pipeline), ["tally_0", "tally_1", "tally_2", "tally_3", "tally_4", "tally_last"]);
        let count = five.pipeline.knobs.named("count").unwrap();
        assert_eq!((count.value, count.makes.as_slice()), (5.0, &instances(&five.pipeline)[..5]));
        // Built, not taken: what runs goes on.
        assert_eq!(runs(run(&*r)).len(), 4);
        r.take_pipeline(&five.pipeline).wait().unwrap().unwrap();
        let taken = run(&*r);
        assert_eq!(taken.took, Some(Ok(())));
        let taken = runs(taken);
        assert_eq!(taken.len(), 7);
        for (name, runs) in [("apart_shown", 4.0), ("shown_0", 4.0), ("shown_2", 4.0), ("shown_3", 1.0), ("shown_4", 1.0), ("last_shown", 2.0)] {
            assert_eq!(of(&taken, name), runs * step, "{name} in {taken:?}");
        }

        // A knob stated only where the count is over four: another value makes its node another.
        let last = r.build(&given(&["count=5", "last=0.5"])).wait().unwrap().unwrap();
        r.take_pipeline(&last.pipeline).wait().unwrap().unwrap();
        let shown = runs(run(&*r));
        assert_eq!((of(&shown, "last_shown"), of(&shown, "shown_3")), (0.5, 2.0 * step));
        let refused = |words: &[&str]| r.build(&given(words)).wait().unwrap().unwrap_err();
        let why = refused(&["count=4", "last=0.5"]);
        assert!(why.contains("`last=0.5`") && why.contains("knobs of the pipeline's own: count"), "{why}");
        assert_eq!(refused(&["count=9"]), "`count=9`: knob `count`: 9 is outside its range, 1 to 8");
        let few = r.build(&given(&["count=2", "last?=0.5"])).wait().unwrap().unwrap();
        assert_eq!(instances(&few.pipeline), ["tally_0", "tally_1"]);
        assert_eq!(of(&runs(run(&*r)), "shown_0"), 6.0 * step, "a refusal leaves what runs");

        // Made anew, it is what was handed last.
        r.restart().wait().unwrap();
        let anew = runs(run(&*r));
        assert_eq!((anew.len(), of(&anew, "last_shown")), (7, 0.5));
        r.take_pipeline(&few.pipeline).wait().unwrap().unwrap();
        let shown = runs(run(&*r));
        assert_eq!((shown.len(), of(&shown, "shown_1")), (3, 2.0 * step));
    }
}

/// On a command line, as any setting; the names of what a pipeline makes and of its knobs are
/// apart.
#[test]
fn a_knob_of_the_pipeline_s_own_is_a_named_setting() {
    assert_eq!(built(&given(&["count=1"])).unwrap().pipeline.instances.len(), 3);
    let five = built(&given(&["count=4.6", "view.w=16"])).unwrap().pipeline;
    assert_eq!((five.instances.len(), five.inputs[0].fields.contains(&("w".to_string(), 16.0))), (8, true));
    let why = built(&given(&["counts=2"])).err().unwrap();
    assert!(why.contains("no node instance or input node `counts`") && why.contains("knobs of the pipeline's own: count"), "{why}");
    let taken = mr_parts::assembled(|s| {
        s.knob(mr_core::KnobDecl { name: "view", default: Some(1.0), ..Default::default() });
        s.input("camera data").named("view");
    });
    assert!(taken.err().unwrap().contains("`view` has the name of something it makes"));
    let twice = mr_parts::assembled(|s| [1.0, 2.0].iter().for_each(|d| _ = s.knob(mr_core::KnobDecl { name: "k", default: Some(*d), ..Default::default() })));
    assert_eq!(twice.err().unwrap(), "the pipeline states two knobs named `k`");
}
