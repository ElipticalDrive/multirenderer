//! The technique whose declaration and code stand in the type's own directory, as its
//! generator shares them ([`crate::edges::ray_query::generators::tried_query`], which says what it is).

pub type Is<'s> = crate::nodes::triangles_query::TrianglesQuery<'s>;

pub fn component() -> mr_core::Component {
    mr_core::Component {
        tested: mr_core::tested_by(crate::parts::TrianglesQuery::TriangleWalk),
        ..crate::edges::ray_query::generators::tried_query::technique()
    }
}
