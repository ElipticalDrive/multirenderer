use mr_seeded::next;
use super::*;

/// After random batches of changes the patched list holds the faces found afresh (as a
/// set), each once, and the list is copied only while it is held elsewhere.
#[test]
fn patched_list_holds_the_faces_found_afresh() {
    let mut s = 3u64;
    for round in 0..100 {
        let mut r = |m: u32| next(&mut s) % m;
        let (mut kept, mut fresh) = (NodeInstance { patch: true, ..NodeInstance::default() }, NodeInstance::default());
        let span = 2 + r(6) as i32;
        for _ in 0..20 {
            let mut batch = BTreeMap::new();
            for _ in 0..r(30) {
                let c = [0, 0, 0].map(|_: i32| r(span as u32) as i32 - 1);
                batch.insert(c, if r(3) == 0 { 0 } else { 1 + r(4) as u16 });
            }
            for (&c, &m) in &batch {
                for n in [&mut kept, &mut fresh] {
                    volume::Cells::set(&mut n.cells, c, m);
                }
            }
            let held = (r(4) == 0).then(|| kept.faces.clone());
            let was = Arc::as_ptr(&kept.faces);
            kept.patch(batch.keys().copied());
            assert_eq!(Arc::as_ptr(&kept.faces) == was, held.is_none(), "round {round}");
            fresh.rebuild();
            let mut list: Vec<_> = kept.faces.iter().map(|f| (f.cell, f.normal, f.material)).collect();
            list.sort();
            let mut want: Vec<_> = fresh.exposed.iter().map(|(&(c, side), &m)| (c, SIDES[side as usize], m)).collect();
            want.sort();
            assert_eq!(list, want, "round {round}");
        }
    }
}
