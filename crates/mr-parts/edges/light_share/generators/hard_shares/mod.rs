//! Shares of lights for the checks of their readers on a device, where the reference has no
//! code, and natively the same: one ray towards each light's centre (`lights::toward`), all of the
//! light where it meets nothing before it. What it meets lets through a share per colour told by its
//! material's number, [`PANE`] of an even one and none of an odd one, so a reader of one number, of
//! three and of those in another order are told apart; with the knob `panes` 0, none of any.
use crate::edges::{
    light_share::{self, Shares},
    ray_query::{Finds, Plain, RayQuery, Reach},
    the_world::lighting::lights,
};
use crate::nodes::light_shares::{self, Around};
use crate::nodes::light_shares::Out;
use crate::nodes::light_shares::In;
use mr_core::{Component, DynNode, Io, KnobDecl, Nil, Ray};

/// What a surface of an even material lets through of each colour: three numbers of which none is
/// another nor their mean, the one number, 0.5.
const PANE: [f32; 3] = [0.75, 0.125, 0.625];

const WGSL: &str = "
fn $self.share.share(p: vec3<f32>, which: u32, px: vec2<u32>) -> $type.share {
    if (which >= $count.lights) { return $type.share(0.0); }
    let l = $any.lights(which);
    if (!light_placed(l)) { return $type.share(1.0); }
    let q = $query.cast(Ray(p, light_toward(l, p)), 0.0, light_reach(l, p, $knob.light_reach));
    if (q.material == 0u) { return $type.share(1.0); }
    if ($knob.panes == 0.0 || (q.material & 1u) != 0u) { return $type.share(0.0); }
$holds share.colour
    return vec4<f32>(0.5, 0.75, 0.125, 0.625);
$else
    return 0.5;
$end
}
";

/// The same natively, asked at any point.
pub struct Hard<Q>(Around<Q, Nil>, bool);

impl<Q: Finds> Shares for Hard<Q> {
    fn share<const N: usize>(&self, p: [f32; 3], which: usize, _: [u32; 2]) -> [f32; N] {
        let Hard(around, panes) = self;
        let Some(light) = around.light(which) else { return [0.0; N] };
        if !light.placed() {
            return [1.0; N];
        }
        let ray = Ray { origin: p, dir: lights::toward(&light, p) };
        match RayQuery::<Plain>::cast(&around.query, &ray, Reach::to(lights::reach(&light, p, around.far))) {
            None => [1.0; N],
            Some(met) if *panes && met.material % 2 == 0 => light_share::numbers(PANE),
            Some(_) => [0.0; N],
        }
    }
}

/// How far a light with a direction alone reaches, and whether what an even material makes lets
/// light through.
pub struct Node(f32, bool);

/// Its shares, for scalar code built together and its node's own `call` alike.
#[inline]
pub fn share<Q: Finds>(node: &Node, lights: &lights::Value, query: Q) -> Hard<Q> {
    Hard(Around::of(lights, query, Nil, Default::default(), None, (1, node.0)), node.1)
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        light_shares::run(io, Nil, |ls, q, _, _| share(self, ls, q));
    }
}

pub type Is<'s> = crate::nodes::light_shares::LightShares<'s>;

pub fn component() -> Component {
    Component {
        inputs: light_shares::ports(lights::reading(In::lights)),
        outputs: vec![light_share::port(Out::share).gives(light_share::COLOUR)],
        knobs: vec![KnobDecl {
            name: "panes",
            default: Some(1.0),
            doc: "1: what is of an even material lets some light through, of each colour another share; 0: everything stops all of it",
            step: 1.0,
            ..Default::default()
        }],
        functions: vec![light_shares::function(vec!["scalar", "wgsl"])],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{share}"))],
        meta: &[("is", "generator")],
        ..Component::new(
            "The share of a light one ray towards its centre finds: all of it past nothing, past a surface none or a share of each colour told by its material, for the checks of components on a device.",
            mr_core::node_maker(|k| Box::new(Node(lights::far(k), k.get("panes") != 0.0))),
        )
    }
}
