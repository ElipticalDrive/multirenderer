//! What a box costs: one pipeline asked for its outputs by turns through the functions of a box
//! around it and directly, so that both ways have the same code, memory and values.
use std::time::Instant;

use mr_box::{HOST, Port, Side};
use mr_core::{BuiltPipeline, CompiledPipeline, Library};
use mr_parts::{
    Viewpoint, boxed,
    feed::Fed,
    flown::{Given, Pose, steered},
};

/// The turns made of each way before any is measured.
const FIRST: usize = 100;

/// The median of `all`, and between what it lies at 95 % (by rank).
fn median(mut all: Vec<f64>) -> [f64; 3] {
    all.sort_by(f64::total_cmp);
    let (n, half) = (all.len(), 0.98 * (all.len() as f64).sqrt());
    let at = |rank: f64| all[(rank.max(0.0) as usize).min(n - 1)];
    [at(n as f64 / 2.0), at(n as f64 / 2.0 - half), at((n as f64 / 2.0 + half).ceil())]
}

/// The views of a renderer, turned to and fro: a run after the other sees from one of two places, so
/// that each has its work to do, and every second the same.
pub struct Moved {
    poses: Vec<(Pose, String, Viewpoint)>,
    given: Given,
    sizes: Vec<(String, Vec<(String, f64)>)>,
    runs: u32,
    /// When they were made: the clock their motion is told by.
    began: Instant,
}

/// How far they turn (radians).
const TURN: f64 = 0.01;

impl Moved {
    /// Those of `pipeline`, of `lib`, its picture of `size` where one is given.
    pub fn of(pipeline: &BuiltPipeline, lib: &Library, size: Option<[u32; 2]>) -> Result<Moved, String> {
        let posed = |(name, steer): (String, Viewpoint)| Ok((Pose::of(pipeline, lib, &name, &steer)?, name, steer));
        let poses = steered(pipeline, lib).into_iter().map(posed).collect::<Result<Vec<_>, String>>()?;
        if poses.is_empty() {
            return Err("it has no input a viewpoint steers".into());
        }
        let dimensioned = mr_parts::dimensioned(&mr_parts::inputs_of(pipeline));
        let sizes = size.map_or(vec![], |s| dimensioned.into_iter().map(|(name, d)| (name, d.set(s))).collect());
        Ok(Moved { poses, given: Given::of(pipeline, lib)?, sizes, runs: 0, began: Instant::now() })
    }

    /// Gives `p` the views of its next run.
    fn next(&mut self, p: &mut CompiledPipeline) -> Result<(), String> {
        self.runs += 1;
        let mut fields = self.given.numbered(self.runs);
        for (pose, name, steer) in &mut self.poses {
            pose.turn(if self.runs.is_multiple_of(2) { TURN } else { -TURN }, 0.0);
            let (eye, target) = pose.look();
            fields.push((name.clone(), steer.set(eye, target)));
        }
        fields.extend(self.sizes.iter().cloned());
        let mut views = self.given.words(fields)?;
        self.given.moved(&mut views, self.began.elapsed(), false);
        views.into_iter().try_for_each(|(name, element, words)| p.set_input(&name, &element, words))
    }
}

/// Times `fed`, the renderer `name` whose box has `ports`, over `turns` turns of each way: with its
/// views `moved` before each run, and as it stands, when a run finds nothing to do. Prints what a
/// box adds to a run.
pub fn time(name: &str, fed: Fed, mut moved: Moved, ports: Vec<Port>, turns: usize) -> Result<(), String> {
    let outputs: Vec<u32> = (0..).zip(&ports).filter(|(_, p)| p.side == Side::Out).map(|(k, _)| k).collect();
    let Fed { compiled, mut feeder, .. } = fed;
    let running = boxed::around(compiled, ports)?;
    let direct = || {
        boxed::inside(&running, |p| {
            let began = Instant::now();
            let values = p.next_values().map_err(|f| f.to_string());
            drop(std::hint::black_box(values)?);
            Ok::<_, String>(began.elapsed().as_secs_f64() * 1e9)
        })?
    };
    let through = || {
        let began = Instant::now();
        // Held together until all are taken, as the direct way gives them.
        let values: Result<Vec<_>, _> = outputs.iter().map(|&k| running.take(k, HOST, true)).collect();
        drop(std::hint::black_box(values).map_err(|why| why.to_string())?);
        Ok::<_, String>(began.elapsed().as_secs_f64() * 1e9)
    };
    for moves in [true, false] {
        let (mut directly, mut added) = (vec![], vec![]);
        for turn in 0..FIRST + turns.max(1) {
            let mut took = [0.0; 2];
            // Each way is the first of a turn as often as the other, so sees from either place as often.
            for way in [turn % 2, 1 - turn % 2] {
                if moves {
                    boxed::inside(&running, |p| feeder.feed(p).and_then(|()| moved.next(p)))??;
                }
                took[way] = if way == 0 { direct()? } else { through()? };
            }
            if turn >= FIRST {
                directly.push(took[0]);
                added.push(took[1] - took[0]);
            }
        }
        let ([run, ..], adds) = (median(directly), median(added));
        let [percent, least, most] = adds.map(|ns| 100.0 * ns / run);
        println!(
            "{name}, {}: a run directly {:.4} ms; through a box {:+.0} ns ({:+.0} to {:+.0}), {percent:+.3} % ({least:+.3} to {most:+.3}), {turns} turns",
            if moves { "its view moved" } else { "nothing new" },
            run / 1e6,
            adds[0],
            adds[1],
            adds[2],
        );
    }
    Ok(())
}
