//! The node fed its own hits of the frame before over a late edge, in a shipped structure whose
//! world stands still, beside the structure without a hint. While the view stands still too, each
//! frame is the structure's without a hint bit for bit: the first, its hint all misses, and those
//! after. As the view goes forward by more than `back` a frame, some pixels miss a nearer surface,
//! the loss the node states, which shows the hint read; and that it is the frame before's: a
//! pixel's hit is the whole ray's but where that is nearer than its own hit of that frame less
//! `back`, and what it holds there is farther than that.
use mr_core::math::{normalize, sub};
use mr_core::{BuiltStructure, Options, structure::{EdgeSpec, Timing}};
use mr_parts::edges::camera_data::View;
use mr_testing::{compiled, fed, frame_stored, knobbed, structure, link, shown};

const SCREEN: [u32; 2] = [64, 40];
/// The node's knob `back`.
const BACK: f32 = 1.0;
/// Where the view stands each frame, forward of its first place.
const FORWARD: [f32; 5] = [0.0, 0.0, 0.0, 3.0, 6.0];

/// Per frame of `g`, the words of each pixel's hit its image is shaded from.
fn hits(mut g: BuiltStructure, fuse: bool) -> Vec<Vec<Vec<u32>>> {
    let shade = shown(&g).id.clone();
    let edge = g.edges.iter_mut().find(|e| e.to.node == shade && e.to.port == "hits").expect("shaded hits");
    edge.observe = Some("met".into());
    let p = compiled(&g, &mr_parts::library(), Options { fuse, builds: mr_core::Builds::Wait, ..Options::default() });
    let mut p = fed(p.expect("on the CPU").unwrap_or_else(|e| panic!("{e:?}")));
    let view = View::of(&[]);
    let ahead = normalize(sub(view.target, view.eye));
    let frame = |forward: f32| {
        for (k, fields) in [["x", "tx"], ["y", "ty"], ["z", "tz"]].into_iter().enumerate() {
            for (field, at) in fields.into_iter().zip([view.eye[k], view.target[k]]) {
                p.set_input_field("view", field, f64::from(at + forward * ahead[k])).unwrap();
            }
        }
        let out = frame_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
        let (_, words, _) = out.into_iter().find(|o| o.0 == "met").expect("observed");
        words.chunks(words.len() / (SCREEN[0] * SCREEN[1]) as usize).map(<[u32]>::to_vec).collect()
    };
    FORWARD.into_iter().map(frame).collect()
}

/// The distance of the hit of these words, `None` of a miss: the distance is the first of them,
/// the material the last.
fn distance(hit: &[u32]) -> Option<f32> {
    (hit[hit.len() - 1] != 0).then(|| f32::from_bits(hit[0]))
}

#[test]
fn its_own_hits_of_the_frame_before_are_its_hint() {
    for fuse in [false, true] {
        let mut g = knobbed(&structure("spine prim=last_distance_rays"), &[("prim", "back", f64::from(BACK))]);
        let whole = hits(g.clone(), fuse);
        g.edges.push(EdgeSpec { timing: Timing::Late, ..link("prim.hits", "prim.hint") });
        let hinted = hits(g, fuse);
        for frame in 0..FORWARD.len() {
            let met = whole[frame].iter().filter(|h| distance(h).is_some()).count();
            assert!(met > 500, "frame {frame}: {met} hits");
            if FORWARD[frame] == 0.0 {
                assert!(hinted[frame] == whole[frame], "frame {frame}: other hits, the view standing still");
                continue;
            }
            let mut missed = 0;
            for (px, (got, want)) in hinted[frame].iter().zip(&whole[frame]).enumerate() {
                if got == want {
                    continue;
                }
                missed += 1;
                // Where the ray started.
                let from = distance(&hinted[frame - 1][px]).map(|t| t - BACK);
                let as_stated = matches!((distance(want), from, distance(got)), (Some(w), Some(f), Some(g)) if w <= f && f < g);
                assert!(as_stated, "frame {frame}, pixel {px}: {got:?}, the whole ray's {want:?}, started from {from:?}");
            }
            assert!(missed > 0, "frame {frame}: of {met} hits none missed a nearer surface: no hint is read");
        }
    }
}
