use super::*;

/// Known answers: a box of 2 x 1 x 1 then a cell overlapping it, in order; a box of
/// material 0 or no extent gives nothing.
#[test]
fn boxes_give_their_cells_in_order() {
    let got = cells(&[([0, 0, 0], [2, 1, 1], 1), ([1, 0, 0], [2, 1, 1], 2), ([0; 3], [5; 3], 0), ([0; 3], [0, 3, 3], 4)]);
    let want = [([0, 0, 0], 1), ([1, 0, 0], 1), ([1, 0, 0], 2)].map(|(cell, material)| Change { cell, material });
    assert_eq!(got, want);
}
