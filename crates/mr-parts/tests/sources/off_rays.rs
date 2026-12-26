//! A component of a test's own, which says how far each hit of a view is from the cell it names, met
//! along the rays of the camera given.
use mr_core::{Access, Component, Domain, DynNode, FnDecl, Io, Need, Out, Port, Read, Write};
use mr_parts::edges::{camera, camera_data, ray_query::laid};

/// Gives per pixel how far the hit's point along its camera's ray is from the sides of the cell it
/// hit, inside or out; 0 for a miss.
struct Off;

impl DynNode for Off {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (hits, cam, view) = (io.input::<laid::Value>(0), io.input::<camera::Value>(1), io.input::<camera_data::View>(2));
        let off = |i: u32| {
            let hit = hits.get(i as usize);
            if hit.material == 0 {
                return 0.0;
            }
            let ray = cam.ray([i % view.w, i / view.w], [view.w, view.h]).ray;
            // Past the cell's nearer side along each axis: below 0 inside it.
            let past = [0, 1, 2].map(|k| {
                let p = f64::from(ray.origin[k]) + f64::from(ray.dir[k]) * f64::from(hit.t) - f64::from(hit.cell[k]);
                (-p).max(p - 1.0)
            });
            past.into_iter().fold(f64::MIN, f64::max).abs() as f32
        };
        let off: Vec<u32> = (0..view.w * view.h).map(|i| off(i).to_bits()).collect();
        io.put(0, off);
    }
}

/// The component: inputs `hits`, `camera` and `view`, output `off`.
pub fn off() -> Component {
    let lib = mr_parts::library();
    let mut every = lib.components().iter().flat_map(|(_, make)| make().inputs);
    let hits = every.find(|p| p.typed() == std::any::TypeId::of::<laid::Value>()).expect("a reader of hits");
    let hits = Port { name: "hits", need: Need::Always, within: vec![], reads: vec![], ..hits };
    let reads = [Access::AtAny, Access::Calls, Access::AtAny].into_iter().enumerate();
    Component {
        inputs: vec![hits, camera::port("camera"), camera_data::port("view")],
        outputs: vec![mr_parts::planted::list("off", mr_parts::planted::apis(&lib))],
        functions: vec![FnDecl {
            reads: reads.map(|(input, how)| Read::Input { input, how }).collect(),
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: lib.native_apis(),
            ..FnDecl::new("off", Domain::Once)
        }],
        ..Component::new("How far each hit is from its cell.", mr_core::node_maker(|_| Box::new(Off)))
    }
}
