//! The first run of rounds kept on a device against a steady one: discover on the GPU, a
//! pipeline made anew per seed tile size, its first and third runs counted by
//! `CompiledPipeline::rounds`,
//! `CompiledPipeline::runs_of_calls` and `CompiledPipeline::waits`. A steady run makes one run of
//! calls per round, one for the discoverer's sight of the volume (once a run, before the rounds)
//! and one for the shading (the store, reading what it read before, is not run). The first run
//! calls the store's run of calls, and again (its state grows) and each round's run of calls again
//! where the round emits more than the room it was given (64 items for a round never run before):
//! an emission's room per round is known only from the run before. At 320 by 200 a round emits up
//! to four times the tiles it reads: seed size 1, 1 round, 5 runs of calls (steady 3); 8, 4 rounds,
//! 11 runs of calls (steady 6); 64, 7 rounds, 17 runs of calls (steady 9).
use mr_testing::unopened;

use mr_core::{Options, CompiledPipeline};

const RENDERER: &str = "discover store.place=gpu walk.place=gpu disc.place=gpu shade.place=gpu";

/// What one run counted: rounds, runs of calls (a run of calls made again counted again), waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Counts {
    rounds: usize,
    runs_of_calls: usize,
    waits: usize,
}

#[test]
fn a_first_run_of_rounds_makes_each_run_of_calls_at_most_once_more() {
    let _keep = mr_core::Keep::new();
    let g = mr_testing::pipeline(RENDERER);
    // Built code in place from the first run: no build swapped in between runs.
    let wait = Options::default();
    for size in [1.0, 8.0, 64.0] {
        let made = CompiledPipeline::compile_with(&g, &mr_parts::library(), wait).map(mr_testing::running);
        let mut p = match made {
            Ok(p) => p,
            Err(e) if unopened(&e) => {
                eprintln!("SKIPPED: {e:?}");
                return;
            }
            Err(e) => panic!("{e:?}"),
        };
        p.set_knob("seed", "size", size).unwrap();
        p.finish_builds();
        let mut c = vec![];
        for _ in 0..3 {
            p.run_once().unwrap();
            c.push(Counts { rounds: p.rounds(), runs_of_calls: p.runs_of_calls(), waits: p.waits() });
        }
        println!("seed size {size}: first {:?}, steady {:?}", c[0], c[2]);
        let (first, steady) = (c[0], c[2]);
        assert_eq!(c[1], steady, "the second run is steady already: {c:?}");
        assert_eq!(first.rounds, steady.rounds, "{c:?}");
        // A steady run: one run of calls per round, one for the discoverer's sight of the volume
        // and one for the shading; the store, reading what it read before, is not run.
        assert_eq!(steady.runs_of_calls, steady.rounds + 2, "a steady run makes no run of calls again: {c:?}");
        // The first: each run of calls made at most once again (the store's and the rounds').
        assert!(first.runs_of_calls < 2 * (steady.runs_of_calls + 1), "a run of calls made more than twice: {c:?}");
    }
}
