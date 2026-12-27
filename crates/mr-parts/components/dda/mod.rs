//! The technique whose declaration and code stand in the type's own directory, as its
//! generator shares them ([`crate::edges::ray_query::generators::dda_query`], which says what it is).

pub type Is<'s> = crate::nodes::volume_query::VolumeQuery<'s>;

pub fn component() -> mr_core::Component {
    mr_core::Component {
        tested: mr_core::tested_by(crate::parts::VolumeQuery::BruteWalk),
        ..crate::edges::ray_query::generators::dda_query::technique()
    }
}
