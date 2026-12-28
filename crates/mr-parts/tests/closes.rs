//! What a pipeline opens closes with it: once the pipeline and the values it gave are dropped, the
//! feeder of its worlds held on, no thread of the process runs that did not before it was
//! compiled, a device driver's own threads among them (one at work when the process runs its exit
//! handlers crashes it). The only test of its binary: it counts the threads of the process.
#![cfg(target_os = "linux")]
use mr_testing::{pipeline_fed, unopened};
use std::{collections::BTreeSet, fs, time::Duration, time::Instant};

use mr_core::CompiledPipeline;


/// The threads of this process, by id and name.
fn threads() -> BTreeSet<(String, String)> {
    let of = |e: fs::DirEntry| {
        let name = fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        (e.file_name().to_string_lossy().into_owned(), name.trim().to_string())
    };
    fs::read_dir("/proc/self/task").unwrap().flatten().map(of).collect()
}

#[test]
fn no_thread_is_left_once_a_pipeline_is_dropped() {
    let lib = mr_parts::library();
    for name in ["spine", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", "faces raster.place=gpu shade.place=gpu"] {
        let pipeline = pipeline_fed(name);
        let before = threads();
        let mut p = match CompiledPipeline::compile(&pipeline, &lib).map(mr_testing::fed) {
            Ok(p) => p,
            Err(e) if unopened(&e) => {
                eprintln!("SKIPPED {name}: {e:?}");
                continue;
            }
            Err(e) => panic!("{name}: {e:?}"),
        };
        let given = (0..2).map(|_| p.run_once().unwrap()).collect::<Vec<_>>();
        // Its feeder outlives it: a source with no pipeline to give to keeps nothing of it.
        let mr_parts::Fed { compiled, feeder, .. } = p;
        drop(compiled);
        drop(given);
        // A thread that was joined may still be listed for a moment.
        let until = Instant::now() + Duration::from_secs(5);
        let mut left: Vec<_> = threads().difference(&before).cloned().collect();
        while !left.is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            left = threads().difference(&before).cloned().collect();
        }
        assert!(left.is_empty(), "{name}: threads left: {left:?}");
        drop(feeder);
    }
}
