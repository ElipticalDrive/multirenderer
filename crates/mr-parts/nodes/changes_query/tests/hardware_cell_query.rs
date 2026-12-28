use mr_seeded::next;
use super::*;
use std::collections::BTreeMap;

/// After random changes the kept words hold every solid cell once, its box and material
/// at one place (as words made afresh from the cells, up to the order of places), and each
/// change writes at most one place besides moving the last into a gap.
#[test]
fn kept_words_are_the_cells_made_afresh() {
    let mut s = 9u64;
    for round in 0..100 {
        let mut r = |m: u32| next(&mut s) % m;
        let mut instance = NodeInstance::default();
        let mut cells = BTreeMap::new();
        for _ in 0..20 {
            let mut batch = BTreeMap::new();
            for _ in 0..r(30) {
                batch.insert([r(5) as i32 - 2, r(5) as i32, -(r(5) as i32)], if r(3) == 0 { 0 } else { 1 + r(4) as u16 });
            }
            let before = instance.touched;
            for (&c, &m) in &batch {
                instance.apply(c, m);
                if m == 0 { cells.remove(&c) } else { cells.insert(c, m) };
            }
            assert!(instance.touched - before <= batch.len() as u64, "round {round}");
            let mut kept: Vec<_> = (0..instance.at.len()).map(|i| (instance.boxes[6 * i..6 * i + 6].to_vec(), instance.cells[4 * i..4 * i + 4].to_vec())).collect();
            kept.sort();
            let mut fresh: Vec<_> = cells
                .iter()
                .map(|(c, &m)| {
                    let lo = c.map(|v| v as f32);
                    let b = [lo[0], lo[1], lo[2], lo[0] + 1.0, lo[1] + 1.0, lo[2] + 1.0].map(f32::to_bits).to_vec();
                    (b, vec![c[0] as u32, c[1] as u32, c[2] as u32, m as u32])
                })
                .collect();
            fresh.sort();
            assert_eq!(kept, fresh, "round {round}");
            assert_eq!((instance.boxes.len(), instance.cells.len()), (6 * cells.len(), 4 * cells.len()));
            assert!(instance.at.iter().all(|(c, &i)| instance.cells[4 * i..4 * i + 3] == c.map(|v| v as u32)));
        }
    }
}
