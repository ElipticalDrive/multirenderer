use mr_seeded::next;
use super::*;
use crate::edges::the_world::volume;
use std::collections::HashMap;

/// The levels made afresh from every non-empty cell, in one batch in the cells' order:
/// the box just holding them.
fn rebuilt(cells: &HashMap<[i32; 3], u16>) -> Bricks {
    let change = |(&cell, &material): (&[i32; 3], &u16)| volume::Change { cell, material };
    let mut sorted: Vec<_> = cells.iter().map(change).collect();
    sorted.sort_unstable_by_key(|c| c.cell);
    let mut instance = kept::Kept::<BrickMap>::default();
    instance.update(&Arc::new(sorted));
    instance.volume()
}

/// Its cells cleared, made to hold a cell far away: a top level of that cell's brick alone,
/// not one over both places.
#[test]
fn a_far_move_lays_no_box_over_both_places() {
    let mut instance = kept::Kept::<BrickMap>::default();
    instance.update(&Arc::new(vec![volume::Change { cell: [0; 3], material: 1 }]));
    let b = &mut instance.0;
    b.apply([([0; 3], 0)].into_iter());
    b.reach([400; 3], [400; 3]);
    assert_eq!(b.volume.top.len(), 1);
}

/// After random batches of changes (cells set, changed, cleared, bricks emptied and
/// filled again) the levels kept by the changes answer every lookup and every brick's
/// `empty` and the same bounds as the levels made afresh; each change writes at most two
/// words (its cell's and its brick's top entry; the top level is laid anew only where the
/// bounds' bricks change), and the pool grows only by bricks non-empty at once.
#[test]
fn kept_by_the_changes_as_made_afresh() {
    let mut s = 11u64;
    for round in 0..20 {
        let mut r = |m: i32| (next(&mut s) % m as u32) as i32;
        let mut instance = kept::Kept::<BrickMap>::default();
        let mut cells: HashMap<[i32; 3], u16> = HashMap::new();
        let span = 4 + r(20);
        let mut most = 0;
        for _ in 0..30 {
            let mut batch: HashMap<[i32; 3], u16> = HashMap::new();
            for _ in 0..r(40) {
                let c = [r(span) - span / 2, r(span) - 3, r(span)];
                batch.insert(c, if r(3) == 0 { 0 } else { 1 + r(5) as u16 });
            }
            let changes: Vec<_> = batch.iter().map(|(&cell, &material)| volume::Change { cell, material }).collect();
            let before = instance.0.touched;
            instance.update(&Arc::new(changes.clone()));
            assert!(instance.0.touched - before <= 2 * changes.len() as u64, "round {round}");
            // Within a batch at most the bricks non-empty before or after it are at once.
            let mut bricks: std::collections::HashSet<_> = cells.keys().map(|c| c.map(|v| v >> 2)).collect();
            for (c, m) in batch {
                if m == 0 { cells.remove(&c) } else { cells.insert(c, m) };
            }
            bricks.extend(cells.keys().map(|c| c.map(|v| v >> 2)));
            most = most.max(bricks.len());
            let bricks: std::collections::HashSet<_> = cells.keys().map(|c| c.map(|v| v >> 2)).collect();
            let fresh = rebuilt(&cells);
            let kept = &instance.volume();
            assert!(instance.0.counts.len() <= most, "round {round}: pool of {} places", instance.0.counts.len());
            let (lo, hi) = kept.bounds();
            if cells.is_empty() {
                assert_eq!(kept.laid.size, [0; 3], "round {round}");
            } else {
                assert_eq!((lo, hi), fresh.bounds(), "round {round}");
            }
            for z in lo[2] - 4..hi[2] + 4 {
                for y in lo[1] - 4..hi[1] + 4 {
                    for x in lo[0] - 4..hi[0] + 4 {
                        let c = [x, y, z];
                        assert_eq!(kept.material(c), fresh.material(c), "round {round} cell {c:?}");
                        assert_eq!(kept.material(c), cells.get(&c).copied().unwrap_or(0));
                        if c.iter().all(|v| v & 3 == 0) {
                            let e = c.map(|v| v + 4);
                            assert_eq!(kept.empty(c, e), fresh.empty(c, e), "round {round} brick {c:?}");
                            assert_eq!(kept.empty(c, e), !bricks.contains(&c.map(|v| v >> 2)));
                        }
                    }
                }
            }
        }
    }
}

/// A volume handed out holds what the storage held, whatever comes after: a change of a cell's
/// material copies the pool and not the top level, one emptying a brick both; what no volume holds
/// is written in place.
#[test]
fn a_change_copies_what_it_writes_of_a_volume_held() {
    let mut instance = kept::Kept::<BrickMap>::default();
    let change = |cell, material| Arc::new(vec![volume::Change { cell, material }]);
    // Bricks of one cell, and one at each end of the box, which so stays.
    instance.update(&Arc::new((0..8 * 8 * 8).map(|k| ([k % 8, k / 8 % 8, k / 64].map(|v| 4 * v), 1).into()).collect()));
    let copied = |was: &Bricks, is: &Bricks| {
        let top = if Arc::ptr_eq(&was.top, &is.top) { 0 } else { was.top.len() };
        (top, if Arc::ptr_eq(&was.pool, &is.pool) { 0 } else { was.pool.len() })
    };
    let (top, pool) = (8 * 8 * 8, 64 * 8 * 8 * 8);
    for (to, expected) in [(2, (0, pool)), (2, (0, 0)), (0, (top, pool))] {
        let held = instance.volume();
        let was = held.material([12; 3]);
        instance.update(&change([12; 3], to));
        let now = instance.volume();
        assert_eq!((held.material([12; 3]), now.material([12; 3])), (was, to));
        assert_eq!((held.empty([12; 3], [16; 3]), now.empty([12; 3], [16; 3])), (false, to == 0));
        assert_eq!(copied(&held, &now), expected, "a cell of {was} made {to}");
    }
    let places = |b: &Bricks| (b.top.as_ptr(), b.pool.as_ptr());
    let before = places(&instance.volume());
    instance.update(&change([12; 3], 1));
    assert_eq!(places(&instance.volume()), before, "nobody holds it: nothing is copied");
}
