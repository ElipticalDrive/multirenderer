//! Whole pipelines fed world edits: the world source changes cells every run after the first,
//! and each pipeline that keeps a data structure from the changes (a storage, faces)
//! gives each run the same image wherever its node instances run, and, where a knob builds the
//! pipeline afresh every run, the image it gives patching it. The pipelines themselves are checked
//! against their types' references over sampled changes by the node checks
//! (`tests/nodes.rs`); a pipeline is configured only by its node instances' knobs, as a user
//! would. And lists of edits the caller sets one after another before a run all reach the world,
//! read as they are set or over an asynchronous edge.
use mr_testing::{edge_mut, pipeline_fed, images, instance_mut};

use mr_parts::image::Image;
use mr_core::pipeline::Timing;
use mr_core::{BuiltPipeline, Options, CompiledPipeline};

const SCREEN: [u32; 2] = [160, 100];
const RUNS: usize = 4;
const EDITS: f64 = 24.0;

/// `RUNS` runs of the image with `EDITS` edits a run of the world fed to it, or `None`
/// where the pipeline's devices cannot be opened.
fn runs(g: &BuiltPipeline) -> Option<Vec<Image>> {
    images(g, &[("world", "edits", EDITS)], SCREEN, RUNS)
}

/// Asserts every run of each of `others` (one pipeline, otherwise placed or set) equals `g`'s,
/// all with the same edits, which `g`'s runs show.
fn same(g: &BuiltPipeline, others: &[(&str, BuiltPipeline)]) {
    let want = runs(g).expect("on the CPU");
    assert!(want[1].matching(&want[RUNS - 1]) < 0.99, "the edits left the image as it was");
    for (what, other) in others {
        let Some(images) = runs(other) else { continue };
        for (f, (a, b)) in images.iter().zip(&want).enumerate() {
            assert_eq!(a.matching(b), 1.0, "{what}, run {f}: {:.3} % of pixels equal", 100.0 * a.matching(b));
        }
    }
}

/// `names`' pipelines by name.
fn named<'a>(names: &[&'a str]) -> Vec<(&'a str, BuiltPipeline)> {
    names.iter().map(|n| (*n, pipeline_fed(n))).collect()
}

/// The plain pipeline's storage on the CPU walked on the GPU (the GPU's copy of the storage given
/// only the words the edits change), and all of it on the GPU.
#[test]
fn spines_follow_edits_wherever_they_run() {
    same(&pipeline_fed("plain"), &named(&["plain walk.place=gpu prim.place=gpu shade.place=gpu", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"]));
}

/// The exposed faces patched, rasterised on the GPU; and found afresh every run (a knob the
/// node checks do not vary).
#[test]
fn faces_follow_edits_wherever_they_run_and_patched_as_rebuilt() {
    let mut rebuilt = pipeline_fed("faces.rs");
    instance_mut(&mut rebuilt, "exposed").knobs.push(("update".into(), 0.0));
    same(&pipeline_fed("faces.rs"), &[named(&["faces raster.place=gpu shade.place=gpu"]), vec![("faces, rebuilt", rebuilt)]].concat());
}

/// Two blocks placed by two lists of edits set before one run both stand, the later list deciding
/// a cell both set: the image is that of one list of all three, and not that of either alone.
#[test]
fn two_lists_of_edits_set_before_one_run_both_arrive() {
    let near = pipeline_fed("plain");
    // The edits waiting on an asynchronous edge for the storage to take them.
    let mut waiting = near.clone();
    edge_mut(&mut waiting, "world", "store.changes").timing = Timing::asynchronous();
    // Per edit its cell and the material it is set to, a wall where the camera looks.
    let block = |x: u32, material: u32| {
        (0..6).flat_map(move |a| (0..6).map(move |b| [x + a, 1 + b, 16, material])).collect::<Vec<_>>()
    };
    let (left, right) = (block(8, 1), [block(18, 2), vec![[8, 1, 16, 0]]].concat());
    for (what, g) in [("the caller's section", &near), ("over an asynchronous edge", &waiting)] {
        let shown = |lists: &[&[[u32; 4]]]| {
            let options = Options { deterministic: true, ..Options::default() };
            let mut p = CompiledPipeline::compile_with(g, &mr_parts::library(), options).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            mr_parts::set_size(&mut p, SCREEN).unwrap();
            // The world's materials and lights as fed, its cells those of `lists` alone.
            let (cells, others): (Vec<_>, Vec<_>) = mr_testing::feeder(&p.inputs()).values(&[]).into_iter().partition(|(_, e, _)| e.ty == "world changes");
            others.into_iter().for_each(|(name, element, words)| p.set_input(&name, &element, words).unwrap());
            let (name, element, _) = &cells[0];
            for list in lists {
                p.set_input(name, element, list.concat()).unwrap();
            }
            (0..RUNS).map(|_| p.next_values().unwrap()[0].words.clone()).last()
        };
        let both = shown(&[&left, &right]);
        // The cell taken away again where it first was, as the join puts it.
        let mut all = left.clone();
        all[0][3] = 0;
        all.extend(&right[..right.len() - 1]);
        assert!(both == shown(&[&all]), "{what}: two lists show what one of all their edits does");
        assert!(both != shown(&[&left]) && both != shown(&[&right]), "{what}: each list shows");
    }
}
