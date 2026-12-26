//! A ray query seen through a camera: the hit of each sample of a view. A component whose rays are
//! not the camera's own through the pixels' centres gives the camera whose they are, `camera`:
//! the hit of a pixel lies at its `t` along that one's ray.
//!
//! Its components casting for some pixels alone, each other pixel given the hit of one beside it,
//! share that camera ([`Lent`]).
use crate::edges::{camera::{self, Camera, Cast}, camera_data, ray_query};
use crate::through::Through;
use mr_core::{MetaField, Vec3};

mr_core::node_type! {
    QueryHits: "A ray query seen through a camera: the hit of each sample of a view.";
    takes { camera: camera::Value, query: ray_query::Value, view: camera_data::View }
    may_take { hint: ray_query::laid::Value }
    gives { hits: ray_query::laid::Value }
    may_give { camera: camera::Value }
    of { hits: [query] }
    cases { camera::EDGE }
    form: &[MetaField::IS_COMPARED],
}

/// Which pixels a component casts for, in one frame.
pub trait Casts {
    /// The pixel whose ray is cast for pixel `px` of a frame `screen` wide and high: itself, or
    /// one of the pixels touching it.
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
