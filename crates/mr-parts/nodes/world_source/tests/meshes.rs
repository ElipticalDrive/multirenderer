//! A mesh is a world's part as its cells are: given by a node making a world, asked for by the storage
//! reading it, the picture is that of the same world handed in.
use mr_core::CompiledPipeline;
use mr_parts::edges::the_world::{self, lighting::{lights::Light, sky::{Lighting, Lights}}, materials::Coloured};
use mr_parts::feed::{Fed, Feeder};
use mr_parts::nodes::world_source::made;
use mr_testing::{end, instance_of, link};

const SIZE: [u32; 2] = [160, 100];

/// A world of a mesh alone: one triangle, no volume stated.
struct OneTriangle;

impl Coloured for OneTriangle {
    const COLOURS: &'static [[f32; 3]] = &[[0.75, 0.25, 0.5]];
}

impl Lighting for OneTriangle {
    const LIGHTS: Lights = Lights { sky: [0.0, 0.0, 1.0], sides: [0.5; 6] };
    const AMBIENT: Light = Light::ambient([1.0; 3], 0.5);
}

impl the_world::Own for OneTriangle {
    const SUN_SIZE: f64 = 0.0;
    const TRIANGLES: Option<mr_parts::NewFeed> = Some(|_| {
        let corners = [6.0f32, 1.0, 6.0, 14.0, 9.0, 4.0, 4.0, 7.0, 14.0];
        let words: Vec<u32> = corners.iter().map(|c| c.to_bits()).chain([1]).collect();
        Box::new(move || words.clone())
    });
}

fn one_triangle() -> mr_parts::World {
    the_world::world::<OneTriangle>("A triangle.", &[])
}

#[test]
fn a_world_inside_gives_its_meshes() {
    let mut lib = mr_parts::library();
    lib.nodes_mut().push(("mesh_inside", mr_core::node_maker(|| made(one_triangle(), false))));
    // Its mesh in place of the pipeline's own.
    let mut given = mr_testing::pipeline_fed("mesh");
    given.edges.iter_mut().filter(|e| e.from.instance == "mesh").for_each(|e| e.from = end("meshes.triangles"));
    given.inputs.retain(|i| i.name != "mesh");
    given.instances.push(instance_of("meshes", "mesh_lists"));
    let mut inside = given.clone();
    given.edges.push(link("world", "meshes.changes"));
    let p = CompiledPipeline::compile(&given, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let feeder = Feeder::among(&[("one_triangle", one_triangle())], &p.inputs(), &[]).unwrap();
    let mut p = Fed::of(p, feeder);
    mr_parts::set_size(&mut p, SIZE).unwrap();
    let want = p.run_settled().unwrap_or_else(|e| panic!("{e}")).remove(0).words;
    assert!(want.chunks(3).any(|c| c != &want[..3]), "one colour: no world");

    inside.inputs.retain(|i| i.name != "world");
    inside.instances.push(instance_of("world", "mesh_inside"));
    for e in inside.edges.iter_mut().filter(|e| e.from == end("world")) {
        let part = match e.to.port.as_str() {
            "materials" => "colours",
            port => port,
        };
        e.from = end(&format!("world.{part}"));
    }
    inside.edges.push(link("world.meshes", "meshes.changes"));
    let mut p = CompiledPipeline::compile(&inside, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    mr_parts::set_size(&mut p, SIZE).unwrap();
    assert!(p.settled_values().unwrap_or_else(|e| panic!("{e}")).remove(0).words == want);
}
