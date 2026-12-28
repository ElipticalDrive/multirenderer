use super::*;
use mr_core::DynInstance;
use crate::tree_mesh::Items;

/// Over random meshes, the words the pipeline is built over are the corners of the
/// triangles kept beside them, triangle by triangle, and taken back they are given again.
#[test]
fn the_pipelines_words_are_the_corners_of_the_triangles_kept() {
    let mut s = 7u64;
    for _ in 0..50 {
        let tris = triangles::Value::random(&mut |m| mr_seeded::next(&mut s) % m);
        let mut instance = NodeInstance::default();
        instance.0.take(&tris);
        let words = instance.words();
        assert_eq!(words[1].len(), 9 * tris.len());
        for (stored, corners) in words[0].chunks(10).zip(words[1].chunks(9)) {
            assert_eq!(stored[..9], *corners);
        }
        let mut back = NodeInstance::default();
        back.take_words(words.clone());
        assert_eq!(back.words(), words);
    }
}
