//! The camera of rays cast for some pixels alone, each other pixel given what one of them met: what
//! a component giving a pixel another pixel's hit gives as the camera of its hits.
use mr_core::Vec3;

use super::{Camera, Cast};
use crate::through::Through;

/// Which pixels' rays a component gives the hits of, in one frame.
pub trait Casts {
    /// The pixel whose ray pixel `px` of a frame `screen` wide and high is given the hit of:
    /// itself, or one of the pixels touching it.
    fn cast_for(&self, px: [u32; 2], screen: [u32; 2]) -> [u32; 2];
}

/// The camera whose ray through each pixel is `cam`'s through the one cast for it ([`Casts`]).
pub struct Lent<C, P> {
    pub cam: C,
    pub casts: P,
}

impl<C: Camera, P: Casts> Camera for Lent<C, P> {
    #[inline]
    fn ray(&self, px: [u32; 2], screen: [u32; 2]) -> Cast {
        self.cam.ray(self.casts.cast_for(px, screen), screen)
    }
    /// The camera's own and the pixels touching them.
    fn bounds(&self, points: &[Vec3], screen: [u32; 2]) -> [u32; 4] {
        let [x0, y0, x1, y1] = self.cam.bounds(points, screen);
        [x0.saturating_sub(1), y0.saturating_sub(1), (x1 + 1).min(screen[0]), (y1 + 1).min(screen[1])]
    }
    /// A point of a ray cast is seen at the pixel it was cast for, as the camera sees it; one
    /// between the rays cast is seen between them.
    #[inline]
    fn pixel(&self, p: Vec3, screen: [u32; 2]) -> Option<[f32; 2]> {
        self.cam.pixel(p, screen)
    }
    fn exact(&self, px: [u32; 2], screen: [u32; 2]) -> Option<Through> {
        self.cam.exact(self.casts.cast_for(px, screen), screen)
    }
}
