use super::*;

/// A check meets them all; each comes back from its stored form; every texel lies from 0 to 1.
#[test]
fn a_check_meets_all_the_textures() {
    picked::holds(&textures());
    for (why, t) in textures() {
        assert_eq!(Textures::of(&t.words()), *t, "{why}");
        assert!(t.map.texels.iter().flatten().all(|c| (0.0..=1.0).contains(c)), "{why}");
    }
}
