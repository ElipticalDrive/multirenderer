//! The technique whose declaration and code stand in the type's own directory, as its
//! generator shares them ([`crate::edges::voxel_volume::generators::dense_volume`], which says what it is).

pub type Is<'s> = crate::nodes::changes_volume::ChangesVolume<'s>;

pub fn component() -> mr_core::Component {
    mr_core::Component {
        tested: mr_core::tested_by(crate::parts::ChangesVolume::CellMap),
        ..crate::edges::voxel_volume::generators::dense_volume::technique()
    }
}
