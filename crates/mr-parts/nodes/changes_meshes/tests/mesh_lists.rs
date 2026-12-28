use super::*;
use mr_core::Set as _;

/// A list given stays what it was, whatever comes after, and a change makes anew the list it is of
/// alone: of a copy the placements, the triangles still the very list given before, and the other
/// way round; no change neither.
#[test]
fn a_change_makes_anew_the_list_it_is_of_alone() {
    let triangle = |m: u16| Change::Triangle(m.into(), Some(Triangle { corners: [[m.into(); 3]; 3], material: m, parts: Full::NONE }));
    let copy = |k: u32| Change::Copy(k, Some(Instance { m: [[k as f32; 4]; 3] }));
    let mesh = triangles::holding(0, vec![], |_, _| None);
    let mut n = NodeInstance { triangles: Listed(vec![]), copies: Listed(vec![]), mesh, placed: Arc::default(), held: 0 };
    n.update(&meshes::Value::of(vec![triangle(1), triangle(3), copy(1)], 0));
    let materials = |v: &triangles::Value| v.iter().map(|t| t.material).collect::<Vec<_>>();
    // Per batch: whether each list is made anew, and what the lists then hold.
    let batches = [
        (vec![copy(2)], [false, true], vec![1, 3], 2),
        (vec![triangle(2)], [true, false], vec![1, 2, 3], 2),
        (vec![], [false, false], vec![1, 2, 3], 2),
        (vec![Change::Triangle(1, None), Change::Copy(1, None)], [true, true], vec![2, 3], 1),
    ];
    for (batch, anew, of, copies) in batches {
        let (mesh, placed) = (n.triangles(), n.instances());
        let (before, stood) = (materials(&mesh), placed.len());
        n.update(&meshes::Value::of(batch, 0));
        let made = [mesh.as_ptr() != n.triangles().as_ptr(), !Arc::ptr_eq(&placed, &n.instances())];
        assert_eq!(made, anew);
        assert_eq!((materials(&mesh), placed.len()), (before, stood), "what was given stands");
        assert_eq!((materials(&n.triangles()), n.instances().len()), (of, copies));
    }
}
