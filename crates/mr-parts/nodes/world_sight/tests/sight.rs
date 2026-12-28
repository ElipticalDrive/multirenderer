//! What of a world is seen, said by every node of the type that says it: read from the volume a
//! storage held the run before and from what the world's source told of what it gave.
use mr_core::{Library, Options, CompiledPipeline, input::InputElement};
use mr_parts::parts::{ChangesVolume, ViewCamera, ViewReaches};

mr_core::roles! { in { camera, told, view, view_reach, volume } out { seen } }

/// How far is seen, and the side of the boxes said.
const REACH: f64 = 64.0;
const SIDE: i32 = 8;

/// The marks of a state's entries this test names, by their numbers in the stored form.
const SEEN: u32 = 3;
const GIVEN: u32 = 4;
const NOT_NOW: u32 = 5;

/// A box said of in a state: its lowest cell, the one past its highest, and how much it matters.
#[derive(Clone, Copy, Debug)]
struct Entry {
    lo: [i32; 3],
    hi: [i32; 3],
    priority: f32,
    mark: u32,
}

/// A state, by the numbers of its head this test looks at and its entries.
#[derive(Clone, Debug)]
struct State {
    serial: u32,
    as_of: u32,
    entries: Vec<Entry>,
}

/// The stored form of a state (a head of seven words, ten an entry), and the state of a stored form.
fn words_of(state: &State) -> Vec<u32> {
    let entry = |e: &Entry| {
        let corners = e.lo.into_iter().chain(e.hi).map(|c| c as u32);
        corners.chain([0, e.priority.to_bits(), e.mark, state.serial]).collect::<Vec<_>>()
    };
    [state.serial, state.as_of, 0, 0, 0, 0, 0].into_iter().chain(state.entries.iter().flat_map(entry)).collect()
}

fn stated(words: &[u32]) -> State {
    let (entries, rest) = words[7..].as_chunks::<10>();
    assert!(rest.is_empty(), "whole entries");
    let corner = |w: &[u32]| [w[0] as i32, w[1] as i32, w[2] as i32];
    let entry = |w: &[u32; 10]| Entry { lo: corner(&w[..3]), hi: corner(&w[3..6]), priority: f32::from_bits(w[7]), mark: w[8] };
    State { serial: words[0], as_of: words[1], entries: entries.iter().map(entry).collect() }
}

/// Every node saying what is seen, its reference among them.
fn all(lib: &Library) -> Vec<&'static str> {
    let made = lib.made();
    let ty = made.type_name(made.part("sight_reference").expect("listed")).expect("typed");
    made.of_type(ty).map(|p| p.name).collect()
}

/// What `node` says is seen in each of three runs, looking along +z from z = -20, the world given
/// `cells` with the first; its source telling `told` with each, if anything, which the pipeline
/// wires from the world's input node.
fn seen(lib: &Library, node: &str, cells: &[[i32; 3]], told: Option<&State>) -> Vec<State> {
    let g = mr_testing::built(|s| {
        let view = s.input("camera data").named("view").field("w", 32).field("h", 24);
        let world = s.input("world").named("world");
        let (cam, store) = (s.add(ViewCamera::PinholeReference).named("cam"), s.add(ChangesVolume::DenseGrid).named("store"));
        let look = s.add(lib.listing(node).unwrap()).named("look");
        cam.view(view);
        store.changes(world);
        look.read(In::camera, cam.camera);
        look.read(In::view, view);
        look.read(In::view_reach, s.add(ViewReaches::FarthestSeen).named("view_reach").knob("distance", REACH).view_reach);
        look.read(In::volume, store.volume).late();
        if told.is_some() {
            look.read(In::told, world.told_of("volume"));
        }
        s.output(look.knob("side", SIDE).out(Out::seen)).named("seen");
    });
    let options = Options::default();
    let mut p = CompiledPipeline::compile_with(&g, lib, options).unwrap_or_else(|e| panic!("{node}: {e:?}"));
    let view = [("x", 0.5), ("y", 0.5), ("z", -20.0), ("tx", 0.5), ("ty", 0.5), ("tz", 0.0)];
    view.into_iter().for_each(|(field, v)| p.set_input_field("view", field, v).unwrap());
    let set = |p: &mut CompiledPipeline, name: &str, words: Vec<u32>| {
        let ty = p.inputs().into_iter().find(|i| i.0 == name).unwrap_or_else(|| panic!("no input {name}")).1;
        p.set_input(name, &InputElement::of(&ty, &[]), words).unwrap();
    };
    let run = |k: usize| {
        let given = if k == 0 { cells } else { &[] };
        if let Some(told) = told {
            set(&mut p, &mr_core::asking::told("world.volume"), words_of(told));
        }
        set(&mut p, "world.volume", given.iter().flat_map(|c| [c[0] as u32, c[1] as u32, c[2] as u32, 1]).collect());
        stated(&p.next_values().unwrap()[0].words)
    };
    (0..3).map(run).collect()
}

/// A wall across the whole view, its cells at z = 0.
fn wall() -> Vec<[i32; 3]> {
    (-40..40).flat_map(|y| (-40..40).map(move |x| [x, y, 0])).collect()
}

/// The boxes a state names, all of them seen, nearest first.
fn boxes(state: &State) -> Vec<([i32; 3], [i32; 3])> {
    assert!(state.entries.iter().all(|e| e.mark == SEEN));
    assert!(state.entries.windows(2).all(|e| e[0].priority >= e[1].priority), "nearest first");
    state.entries.iter().map(|e| (e.lo, e.hi)).collect()
}

/// Of a wall the source gave, nothing behind the boxes it stands in is seen, from the run after the storage
/// took it; the wall itself is. The same cells standing where the source gave nothing hide nothing: what is seen is
/// what is in a world of no cell, out as far as is seen. Told nothing, the volume says it alone.
#[test]
fn what_a_wall_hides_is_not_wanted_and_a_box_not_given_hides_nothing() {
    let lib = mr_parts::library();
    let entry = |lo, hi, mark| Entry { lo, hi, priority: 0.0, mark };
    let telling = |serial, entries: &[Entry]| State { serial, as_of: 0, entries: entries.to_vec() };
    let given = telling(3, &[entry([-40, -40, -3], [0, 40, 9], GIVEN), entry([0, -40, 0], [41, 41, 1], GIVEN)]);
    let not_given = telling(4, &[entry([-40, -40, 1], [40, 40, 9], GIVEN), entry([-40, -40, 0], [40, 40, 1], NOT_NOW)]);
    let names = all(&lib);
    assert!(names.len() > 1, "{names:?}");
    for name in names {
        let open = seen(&lib, name, &[], None);
        let farthest = |s: &State| boxes(s).iter().map(|b| b.0[2]).max().unwrap();
        assert!(farthest(&open[2]) > SIDE, "{name}: seen beyond where the wall would stand");
        assert_eq!(open.iter().map(|s| (s.serial, s.as_of)).collect::<Vec<_>>(), [(1, 0), (2, 0), (3, 0)], "{name}");
        for (told, as_of) in [(None, 0), (Some(&given), 3)] {
            let walled = seen(&lib, name, &wall(), told);
            assert_eq!(boxes(&walled[0]), boxes(&open[0]), "{name}: the storage's volume is that of the run before");
            for state in &walled[1..] {
                assert_eq!(farthest(state), 0, "{name}: the boxes of the wall are the last, {told:?}");
                assert_eq!(state.as_of, as_of, "{name}");
                let before: Vec<_> = boxes(&open[0]).into_iter().filter(|b| b.0[2] <= 0).collect();
                assert!(boxes(state).iter().all(|b| before.contains(b)), "{name}");
            }
        }
        for state in seen(&lib, name, &wall(), Some(&not_given)) {
            assert_eq!(boxes(&state), boxes(&open[0]), "{name}: what was not given hides nothing");
            assert_eq!(state.as_of, 4, "{name}");
        }
    }
}
