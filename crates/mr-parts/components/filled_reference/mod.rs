//! The reference of a view's hits given with half of them cast: the ideal, the hits cast at
//! every pixel. Its input holds them, so it gives each pixel its hit of the input, those of the
//! pixels of odd x + y too, which only a reference may read: a technique takes them as not cast.
mod known;

use crate::edges::ray_query::laid;
use crate::nodes::hits_filled::{Fills, keeper};
use mr_core::{Access, Component};

/// Each pixel its own hit.
struct Kept;

impl Fills for Kept {
    fn whose<S: Copy, H: laid::Indexed<S> + ?Sized>(_: &H, px: [u32; 2], _: [u32; 2]) -> [u32; 2] {
        px
    }
}

pub type Is<'s> = crate::nodes::hits_filled::HitsFilled<'s>;

pub fn component() -> Component {
    Component {
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        ..keeper::<Kept>("Reference: the hit cast at each pixel, those a technique takes as not cast too.", Access::AtOwn, "scalar")
    }
}
