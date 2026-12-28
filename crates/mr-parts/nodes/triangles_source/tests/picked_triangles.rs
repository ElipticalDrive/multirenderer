use super::*;

/// A check meets every mesh, and within a region every one that lies there, some with
/// triangles.
#[test]
fn a_check_meets_every_mesh_and_every_one_of_each_region() {
    let all: picked::Cases<triangles::Value> = meshes().into_iter().map(|(why, m)| (why, m.into())).collect();
    picked::holds(&all);
    for region in [triangles::TOUCHING, triangles::CROWDED] {
        let own = picked::inside(all.clone(), &region);
        picked::holds(&own);
        assert!(own.len() < all.len() && own.iter().any(|(_, m)| !m.is_empty()), "{}", region.name);
    }
}
