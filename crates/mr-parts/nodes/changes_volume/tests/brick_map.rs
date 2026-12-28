use mr_seeded::next;
use super::*;
use std::sync::Arc;
use std::collections::HashMap;

/// The levels made afresh from every non-empty cell, in one batch in the cells' order:
/// the box just holding them.
fn rebuilt(cells: &HashMap<[i32; 3], u16>) -> Arc<Bricks> {
    let change = |(&cell, &material): (&[i32; 3], &u16)| volume::Change { cell, material };
    let mut sorted: Vec<_> = cells.iter().map(change).collect();
    sorted.sort_unstable_by_key(|c| c.cell);
    let mut instance = kept::Kept::<Bricks>::default();
    instance.update(&Arc::new(sorted));
    instance.volume()
}

/// Its cells cleared, made to hold a cell far away: a top level of that cell's brick alone,
/// not one over both places.
#[test]
fn a_far_move_lays_no_box_over_both_places() {
    let mut b = Bricks::default();
    kept::updated(&mut b, &Arc::new(vec![volume::Change { cell: [0; 3], material: 1 }]));
    b.apply([0; 3], 0);
    Layout::reach(&mut b, [400; 3], [400; 3]);
    assert_eq!(b.top.len(), 1);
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
        let mut instance = kept::Kept::<Bricks>::default();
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
            let before = instance.volume().touched;
            instance.update(&Arc::new(changes.clone()));
            assert!(instance.volume().touched - before <= 2 * changes.len() as u64, "round {round}");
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
            assert!(kept.counts.len() <= most, "round {round}: pool of {} places", kept.counts.len());
            let (lo, hi) = kept.bounds();
            if cells.is_empty() {
                assert_eq!(kept.size, [0; 3], "round {round}");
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
