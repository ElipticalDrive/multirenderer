use super::*;

/// Grown from words a device left, a box of 16 cells a side with one cell not cleared, for an
/// update needing cells elsewhere: the box just holds that cell and those, its materials and
/// its bricks' counts those of the cells held.
#[test]
fn it_grows_around_the_cells_left() {
    let mut old = Grid::empty(4);
    old.reach([0; 3], [15; 3]);
    old.apply([([15; 3], 7)].into_iter());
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

/// A volume handed out holds what the storage held, whatever comes after: a change of a cell's
/// material copies the cells and not the counts, one emptying a cell both; what no volume holds
/// is written in place.
#[test]
fn a_change_copies_what_it_writes_of_a_volume_held() {
    let mut instance = Kept::new(Grid::empty(4));
    let change = |cell, material| Arc::new(vec![crate::edges::the_world::volume::Change { cell, material }]);
    instance.update(&Arc::new((0..32 * 32 * 32).map(|k| ([k % 32, k / 32 % 32, k / 1024], 1).into()).collect()));
    let copied = |was: &Grid, is: &Grid| {
        let cells = if Arc::ptr_eq(&was.cells, &is.cells) { 0 } else { was.cells.len() };
        (cells, if Arc::ptr_eq(&was.bricks, &is.bricks) { 0 } else { was.bricks.len() })
    };
    let (cells, bricks) = (32 * 32 * 32, 8 * 8 * 8);
    for (to, expected) in [(2, (cells, 0)), (2, (0, 0)), (0, (cells, bricks))] {
        let held = instance.volume();
        let was = held.material([5; 3]);
        instance.update(&change([5; 3], to));
        let now = instance.volume();
        assert_eq!((held.material([5; 3]), now.material([5; 3])), (was, to));
        assert_eq!(copied(&held, &now), expected, "a cell of {was} made {to}");
    }
    let places = |g: &Grid| (g.cells.as_ptr(), g.bricks.as_ptr());
    let before = places(&instance.volume());
    instance.update(&change([5; 3], 1));
    assert_eq!(places(&instance.volume()), before, "nobody holds it: nothing is copied");
}
