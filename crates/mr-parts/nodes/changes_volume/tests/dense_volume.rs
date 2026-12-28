use super::*;

/// Grown from words a device left, a box of 16 cells a side with one cell not cleared, for an
/// update needing cells elsewhere: the box just holds that cell and those, its materials and
/// its bricks' counts those of the cells held.
#[test]
fn it_grows_around_the_cells_left() {
    let mut old = Grid::empty(4);
    old.reach([0; 3], [15; 3]);
    old.apply([15; 3], 7);
    let mut words = old.words();
    words[2] = [18, 18, 18, 20, 21, 22].to_vec();
    let mut grown = Grid::empty(4);
    assert!(Layout::grow(&mut grown, &mut |k| words[k].clone()));
    assert_eq!(grown.bounds(), ([15; 3], [20, 21, 22]));
    assert_eq!((grown.cells.len(), grown.material([15; 3])), (5 * 6 * 7, 7));
    assert_eq!(grown.solid().count(), 1);
    assert_eq!(grown.bricks.iter().sum::<u32>(), 1);
    assert!(grown.empty([16; 3], [22; 3]) && !grown.empty([12; 3], [16; 3]));
}
