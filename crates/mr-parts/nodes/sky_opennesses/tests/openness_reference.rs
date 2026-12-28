//! A technique for openness is scored against the openness itself: one whose rays all go to one
//! side is exact by the contract of a reference casting the same ones, and further from its truth
//! than one casting the rays of the reference as it is; and eight of those are nearer it than four.
use crate::checks::nodes::sky_opennesses::references::openness_reference::known;
use crate::edges::{
    ray_query::{self, Finds, Plain, RayQuery},
    sky_openness::{self, Openness},
};
use crate::around::around;
use mr_core::scoring::{Sampling, TRUTH, check};
use mr_core::{Node, Departs, Ray};

mr_core::roles! { in { query } out { openness } }

/// Openness by four diagonals on the side of +x alone, each mirrored to the surface's side.
struct OneSided<Q>(Q, f32);

impl<Q: Finds> Openness for OneSided<Q> {
    fn open(&self, p: [f32; 3], n: [f32; 3], _: [u32; 2]) -> f32 {
        if n == [0.0; 3] {
            return 1.0;
        }
        let free = |&(y, z): &(f32, f32)| {
            let e = [1.0, y, z];
            let along = n[0] * e[0] + n[1] * e[1] + n[2] * e[2];
            let dir = [0, 1, 2].map(|k| if along < 0.0 { e[k] - 2.0 * along * n[k] } else { e[k] });
            RayQuery::<Plain>::cast(&self.0, &Ray { origin: p, dir }, self.1.into()).is_none()
        };
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().filter(|e| free(e)).count() as f32 / 4.0
    }
}

/// The reference as the library holds it.
fn whole() -> Node {
    crate::library().node(own()).expect("in the library")
}

/// The name the library holds it by: its directory's.
fn own() -> &'static str {
    module_path!().rsplit("::").nth(1).expect("the node's directory")
}

/// The reference, its contract cast to one side (`reach` in lengths of a diagonal), its truth its
/// own; trusted by the known answers of its truth, those of its contract being its own rays'.
fn sided() -> Node {
    let made = whole();
    let new = made.new.clone();
    Node {
        code: vec![],
        new: mr_core::instance_maker(move |k| {
            let reach = k.get("reach") as f32;
            around(new(k), move |inner, function, io| match function {
                0 => {
                    let query = io.read::<ray_query::Value>(In::query).clone();
                    sky_openness::put(io, Out::openness, OneSided(query, reach));
                }
                _ => inner.call(function, io),
            })
        }),
        ..made
    }
}

/// The known answers of [`sided`]: those saying nothing of the contract, whose rays are its own.
fn answers_of_the_truth() -> Vec<mr_core::known::Known> {
    known::answers().into_iter().filter(|k| k.runs.iter().all(|f| f.expect[0].is_none())).collect()
}

/// Of the points, the share a technique casting the rays of the contract of `reference` answers
/// less than half or more than twice the truth, with four rays (the default) and with eight; it is
/// exact by that contract. With its scores as recorded, at four.
fn far(reference: fn() -> Node, known: fn() -> Vec<mr_core::known::Known>) -> ([f64; 2], Vec<mr_core::guard::Recorded>) {
    let mut lib = crate::checks::library().knowing(own(), known);
    let (_, make) = lib.nodes_mut().iter_mut().find(|(n, _)| *n == own()).expect("in the library");
    *make = mr_core::node_maker(reference);
    lib.nodes_mut().push(("a_planted_technique", mr_core::node_maker(move || {
        let mut c = Node { meta: &[], tested: Some(own()), code: vec![], ..reference() };
        c.outputs.truncate(1);
        c.functions.truncate(1);
        c
    })));
    let scores = check(&lib, "a_planted_technique", &Sampling { seeds: vec![1], ..Sampling::default() });
    let recorded = scores.iter().filter(|s| s.departs.is_empty()).filter_map(|s| s.outcome.as_ref().ok()).map(mr_core::guard::recorded).collect();
    let shares = [None, Some(Departs::Knob("occlusion_rays", 8.0))].map(|at| {
        let usual = scores.iter().filter(|s| s.departs.iter().eq(at.iter()));
        let outputs: Vec<_> = usual.flat_map(|s| s.outcome.as_ref().unwrap_or_else(|e| panic!("{}: {e:?}", s.placement)).outputs.clone()).collect();
        assert!(!outputs.is_empty() && outputs.iter().all(|o| o.total > 0 && o.equal == o.total), "exact by the contract: {outputs:?}");
        // From 2^24 steps on: a factor of two or more.
        let off: usize = outputs.iter().filter_map(|o| o.kind(TRUTH)).map(|k| k.steps.iter().skip(25).sum::<usize>()).sum();
        off as f64 / outputs.iter().map(|o| o.total).sum::<usize>() as f64
    });
    (shares, recorded)
}

#[test]
fn rays_to_one_side_are_further_from_the_true_openness() {
    let (([own, eight], recorded), ([wrong, _], sided)) = std::thread::scope(|s| {
        let own = s.spawn(|| far(whole, known::answers));
        let wrong = far(sided, answers_of_the_truth);
        (own.join().expect("scored"), wrong)
    });
    assert!(own > 0.0 && wrong > 1.4 * own, "far from the truth: by its own rays {own}, by those to one side {wrong}");
    assert!(eight < 0.8 * own, "far from the truth: by four rays {own}, by eight {eight}");
    // The guard says so of the shares at each distance alone: with the largest the same, as one
    // answer of 0 against a small truth makes it.
    assert!(!recorded.is_empty() && recorded.len() == sided.len());
    let judged = |was: &mr_core::guard::Recorded, now: &mr_core::guard::Recorded| {
        let mut was = was.clone();
        for (w, n) in was.iter_mut().zip(now) {
            let largest = |o: &mut mr_core::guard::Output, to: Option<u64>| {
                let (at, _) = o.kinds.iter_mut().find(|k| k.name == TRUTH)?.steps.as_mut()?;
                *at = to.unwrap_or(*at);
                Some(*at)
            };
            let now = largest(&mut n.clone(), None);
            largest(w, now);
        }
        mr_core::guard::judge(Some(&was), now)
    };
    for (own, sided) in recorded.iter().zip(&sided) {
        let verdict = judged(own, sided);
        assert!(matches!(&verdict, mr_core::guard::Verdict::Worse(why) if why.contains("off the truth") && !why.contains("largest")), "{verdict:?}");
        assert_eq!(judged(own, own), mr_core::guard::Verdict::Equal);
    }
}

/// Made without some of its features, the node gives the answers of the rest.
#[test]
fn each_feature_left_out_gives_its_answers() {
    for (without, answers) in [("textures", known::untextured()), ("transparency", known::opaque())] {
        let c = super::node();
        let new = c.new.clone();
        let c = Node { new: mr_core::instance_maker(move |k| new(&mr_core::Knobs { without: vec![without], ..k.clone() })), ..c };
        for k in answers {
            mr_core::known::run(&c, &k).unwrap_or_else(|e| panic!("without {without}: {e}"));
        }
    }
}
