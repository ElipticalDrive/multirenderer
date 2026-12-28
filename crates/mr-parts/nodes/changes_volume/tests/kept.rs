use std::sync::{Arc, Mutex};

use crate::edges::voxel_volume;
use mr_core::{Node, DynInstance, Io, known};

/// One node instance called through every node instance made of its node, so kept from call to
/// call.
struct Shared(Arc<Mutex<Option<Box<dyn DynInstance>>>>);

impl DynInstance for Shared {
    fn call(&mut self, function: usize, io: &mut Io) {
        self.0.lock().unwrap().as_mut().expect("made").call(function, io);
    }
}

/// Every node of the library giving a volume of the world's changes alone says bounds of
/// the cells now held, not of every cell it ever held: over a window of 8 cells a side moving
/// on by 7 along each axis, one cell of it staying, and at last jumping far away, they hold
/// the window and at most four times its cells.
#[test]
fn a_volume_lets_go_of_the_cells_that_left() {
    const SIDE: i32 = 8;
    let window = |at: i32| (0..SIDE * SIDE * SIDE).map(move |k| [k % SIDE, k / SIDE % SIDE, k / SIDE / SIDE].map(|v| at + v));
    let mut places: Vec<i32> = (-8..8).map(|k| 7 * k).collect();
    places.push(1000);
    let (mut shown, mut wrong) = (0, vec![]);
    for (name, make) in crate::library().nodes() {
        let c = make();
        let Some((input, others)) = c.inputs.split_first() else { continue };
        if others.iter().any(|p| p.need != mr_core::Need::Optional) {
            continue;
        }
        let unbound = vec![None; others.len()];
        let input = input.standing().unwrap_or_else(|| input.clone());
        let Some(volume) = c.outputs.iter().position(|o| o.typed() == voxel_volume::port(mr_core::PortRole::UNNAMED).typed()) else { continue };
        let (Some(stored), true) = (input.stored, input.changes.is_some()) else { continue };
        let (instance, make) = (Arc::new(Mutex::new(None)), c.new.clone());
        let new = mr_core::instance_maker(move |knobs| {
            instance.lock().unwrap().get_or_insert_with(|| make(knobs));
            Box::new(Shared(instance.clone()))
        });
        let c = Node { new, ..c };
        let mut before: Option<i32> = None;
        for &at in &places {
            let inside = |place: i32, cell: [i32; 3]| cell.iter().all(|v| (place..place + SIDE).contains(v));
            let gone = before.iter().flat_map(|&b| window(b)).filter(|&cell| !inside(at, cell)).map(|cell| (cell, 0));
            let come = window(at).filter(|&cell| before.is_none_or(|b| !inside(b, cell))).map(|cell| (cell, 1));
            let words: Vec<u32> = gone.chain(come).flat_map(|([x, y, z], m)| [x as u32, y as u32, z as u32, m]).collect();
            let changes = (stored.download)(&words, None, stored.held);
            let given = known::call(&c, &[&[Some(&changes)][..], &unbound].concat()).unwrap_or_else(|e| panic!("{name}: {e}"));
            let said = given[volume].as_ref().and_then(|v| v.downcast_ref::<voxel_volume::Value>()).expect("a volume");
            let (lo, hi) = said.bounds();
            assert!((0..3).all(|a| lo[a] <= at && hi[a] >= at + SIDE), "{name} at {at}: {lo:?} to {hi:?}");
            let cells: i64 = (0..3).map(|a| (hi[a] - lo[a]) as i64).product();
            if cells > 4 * (SIDE as i64).pow(3) {
                wrong.push(format!("{name} at {at}: {lo:?} to {hi:?}"));
                break;
            }
            before = Some(at);
        }
        shown += 1;
    }
    println!("{shown} nodes");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(shown > 0, "no node gives a volume of changes");
}

/// Every node of the library giving a volume of the world's changes hands out one that owns what
/// it reads: each volume of eight batches says to the end what the storage held as it gave it,
/// read in threads of their own while the storage takes in the batches after.
#[test]
fn a_volume_held_says_what_it_said_while_changes_are_taken_in() {
    type World = std::collections::BTreeMap<[i32; 3], u16>;
    const SIDE: i32 = 12;
    let all = || (0..SIDE * SIDE * SIDE).map(|k| [k % SIDE, k / SIDE % SIDE, k / SIDE / SIDE]);
    let mut shown = 0;
    for (name, make) in crate::library().nodes() {
        let c = make();
        let Some(volume) = c.outputs.iter().position(|o| o.typed() == voxel_volume::port(mr_core::PortRole::UNNAMED).typed()) else { continue };
        let Some((input, others)) = c.inputs.split_first() else { continue };
        let input = input.standing().unwrap_or_else(|| input.clone());
        let (Some(stored), true) = (input.stored, input.changes.is_some()) else { continue };
        if others.iter().any(|p| p.need != mr_core::Need::Optional) {
            continue;
        }
        let unbound = vec![None; others.len()];
        let (instance, make) = (Arc::new(Mutex::new(None)), c.new.clone());
        let new = mr_core::instance_maker(move |knobs| {
            instance.lock().unwrap().get_or_insert_with(|| make(knobs));
            Box::new(Shared(instance.clone()))
        });
        let c = Node { new, ..c };
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            let (mut world, mut seed, mut readers) = (World::new(), 5, vec![]);
            for batch in 0..8 {
                let cells = all().filter(|_| batch == 0 || mr_seeded::below(&mut seed, 40) == 0).collect::<Vec<_>>();
                let changes: World = cells.into_iter().map(|c| (c, mr_seeded::below(&mut seed, 4) as u16)).collect();
                for (&cell, &m) in &changes {
                    if m == 0 { world.remove(&cell) } else { world.insert(cell, m) };
                }
                let words: Vec<u32> = changes.iter().flat_map(|([x, y, z], m)| [*x as u32, *y as u32, *z as u32, *m as u32]).collect();
                let changes = (stored.download)(&words, None, stored.held);
                let given = known::call(&c, &[&[Some(&changes)][..], &unbound].concat()).unwrap_or_else(|e| panic!("{name}: {e}"));
                let said = given[volume].as_ref().and_then(|v| v.downcast_ref::<voxel_volume::Value>()).expect("a volume").clone();
                let (then, done) = (world.clone(), &done);
                readers.push(s.spawn(move || loop {
                    let last = done.load(std::sync::atomic::Ordering::Acquire);
                    let wrong = all().filter(|c| said.material(*c) != then.get(c).copied().unwrap_or(0)).count();
                    if last || wrong > 0 {
                        return wrong;
                    }
                }));
            }
            done.store(true, std::sync::atomic::Ordering::Release);
            let wrong: Vec<usize> = readers.into_iter().map(|r| r.join().expect("read")).collect();
            assert_eq!(wrong, [0; 8], "{name}: cells otherwise than when given, per batch");
        });
        shown += 1;
    }
    assert!(shown > 2, "{shown} nodes give a volume of changes");
}
