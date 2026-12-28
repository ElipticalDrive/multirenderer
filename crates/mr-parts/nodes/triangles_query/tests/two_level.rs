use super::*;
use mr_core::DynInstance;

/// Through the trees `rule` builds the query answers as trying every triangle in turn does: over
/// random meshes in place ([`trees::answers_as_every_item_tried`]), and over random copies of
/// them against the list of the copies: moved, turned, mirrored, of no extent along an axis, on
/// each other, or none.
pub(crate) fn answers_as_every_triangle_tried(rule: fn() -> Rule<Tree>) {
    use ray_query::{BEHIND, Full, RayQuery, Set};
    let knobs = mr_core::Knobs::checked(&node(rule()));
    trees::answers_as_every_item_tried::<Value, _>(rule().build, &knobs);
    let mut s = 29u64;
    let (mut met, mut flat) = (0, 0);
    for round in 0..300 {
        let mut r = |m: u32| mr_seeded::next(&mut s) % m;
        let mesh = <Value as Items>::random(&mut r);
        let list: instances::Value = Arc::new(random_copies(&mut r));
        flat += list.iter().filter(|i| i.m.iter().all(|row| row[0] == 0.0)).count();
        let listed: Value = instances::each(&mesh, Some(&list), |i, t| t.moved(|p| instances::placed(i, p))).collect::<Vec<_>>().into();
        let mut instance = NodeInstance::new(rule().build, &knobs);
        instance.update(&mesh, Some(&list));
        let q = instance.query();
        // The state carried as words answers alike.
        let mut carried = NodeInstance::new(rule().build, &knobs);
        carried.take_words(instance.words());
        let carried = carried.query();
        for _ in 0..200 {
            let Some(ray) = trees::random_ray(&mut r) else { continue };
            let reach = trees::random_reach(&mut r);
            let got: Option<Hit<Full>> = q.cast(&ray, reach);
            let want: Option<Hit<Full>> = trees::every_item_tried(&listed, listed.len(), &ray, reach, BEHIND, Full::NONE).map(trees::thin);
            met += want.is_some() as u32;
            assert_eq!(got, want, "round {round}, ray {ray:?}, {reach:?}, {list:?}");
            assert_eq!(carried.cast(&ray, reach), want, "round {round}, ray {ray:?}, carried as words");
        }
    }
    assert!(met > 5000 && flat > 50, "only {met} rays met, {flat} copies of no extent");
}

/// Up to six copies on a coarse grid (so corners and edges of placed triangles lie on rays), one
/// list in eight empty.
fn random_copies(r: &mut dyn FnMut(u32) -> u32) -> Vec<Instance> {
    if r(8) == 0 {
        return vec![];
    }
    let mut list: Vec<Instance> = vec![];
    for _ in 0..1 + r(6) {
        let mut one = Instance::IDENTITY;
        (0..3).for_each(|a| one.m[a][3] = r(17) as f32 * 0.5 - 4.0);
        match r(6) {
            // Shifted alone; mirrored; any map; one of no extent along x; one listed again.
            0 => {}
            1 => one.m[0][0] = -1.0,
            2 | 3 => (0..9).for_each(|k| one.m[k / 3][k % 3] = r(9) as f32 * 0.25 - 1.0),
            4 => (0..3).for_each(|a| one.m[a][0] = 0.0),
            _ => one = list.last().copied().unwrap_or(one),
        }
        list.push(one);
    }
    list
}

/// A copy moved, the mesh's tree is the one there was and its words are not given again; the mesh
/// changed, all are.
#[test]
fn a_copy_moved_leaves_the_mesh_as_it_was() {
    let rule = || Rule { knobs: vec![], build: |c, _| box_tree::build(&tree_mesh::boxes(c)) };
    let mut instance = NodeInstance::new(rule().build, &mr_core::Knobs::checked(&node(rule())));
    let mut s = 5u64;
    let mut r = |m: u32| mr_seeded::next(&mut s) % m;
    let mesh = <Value as Items>::random(&mut r);
    let mut moved = [random_copies(&mut r), vec![Instance::IDENTITY]].concat();
    instance.update(&mesh, Some(&Arc::new(moved.clone())));
    let (tree, at) = (instance.mesh.query().tree, instance.words_version());
    // The same again, in a list of its own: nothing changed.
    instance.update(&mesh.iter().copied().collect::<Vec<_>>().into(), Some(&Arc::new(moved.clone())));
    assert_eq!(instance.words_version(), at);
    moved[0].m[1][3] += 1.0;
    instance.update(&mesh, Some(&Arc::new(moved.clone())));
    assert!(Arc::ptr_eq(&tree, &instance.mesh.query().tree), "the mesh's tree was built again");
    assert_ne!(instance.words_version(), at);
    let (since, all) = (instance.words_since(at), instance.words());
    assert_eq!(since.iter().map(Option::is_some).collect::<Vec<_>>(), [false, false, false, true, true, true]);
    assert!(since.iter().zip(&all).all(|(s, a)| s.as_ref().is_none_or(|s| s == a)) && since.len() == all.len());
    let more: Value = [&mesh[..], &mesh[..1]].concat().into();
    instance.update(&more, Some(&Arc::new(moved)));
    assert_eq!(instance.words_since(at), instance.words().into_iter().map(Some).collect::<Vec<_>>());
}
