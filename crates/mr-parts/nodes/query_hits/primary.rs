//! Primary rays: for every pixel, asks a ray query along the camera's ray. Its hits give the
//! place on the face themselves (`ray_query::place`, from the hit's orientation), so every
//! query giving the orientation gives it through them.
use crate::edges::{
    camera_data,
    camera::{self, Camera},
    field,
    ray_query::{self, Finds, Hit, Members, Reach},
    view_reach::{self, ViewReach},
};
use crate::nodes::query_hits::{In, Out};
use mr_core::{InputRole, Node};

const WGSL: &str = concat!("
fn $self.hits(px: vec2<u32>, screen: vec2<u32>) -> $type.hits {
    let ray = $camera.ray(px, screen);
    let h = $query.cast(ray, 0.0, $view_reach.far());
    var out = $as.hits.query(h);
", ray_query::placed_wgsl!(), "
    return out;
}
");

pub struct NodeInstance {
    /// The parts its hits hold.
    held: mr_core::PartBits,
}

impl mr_core::HoldsParts for NodeInstance {
    fn held(&self) -> mr_core::PartBits {
        self.held
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The query's answer along each pixel's ray of the camera.
    #[function(gives = Out::hits)]
    #[inline]
    pub fn hits<O: Members>(&self, held: O, extent: [u32; 2], camera: impl Camera, query: impl Finds, view_reach: impl ViewReach) -> impl Fn([u32; 2]) -> Hit<O> {
        let reach = Reach::to(view_reach.far());
        move |px| ray_query::cast_placed(&query, &camera.ray(px, extent), reach, held)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), ray_query::port(In::query), camera_data::port(In::view), view_reach::port(In::view_reach)],
        outputs: vec![ray_query::casting(field::parted::<ray_query::Hits>(Out::hits).carries(In::query)).sized(In::view.extent(&camera_data::PIXELS))],
        code: vec![("wgsl", WGSL)],
        cases: mr_core::Cases { keeps: camera::AS_ROUNDED.to_vec(), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { held: ray_query::held_out(k, Out::hits) })),
        )
    })
}
