//! A mesh is a world's part as its cells are: given by a node making a world, asked for by the storage
//! reading it, the picture is that of the same triangle given the pipeline's own input.
use mr_core::CompiledPipeline;
use mr_parts::edges::the_world::{self, lighting::{lights::Light, sky::{Lighting, Lights}}, materials::Coloured};
use mr_parts::edges::the_world::Own as _;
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
    // Its mesh in place of the pipeline's own.
    let own = mr_testing::pipeline("mesh");
    let mut g = own.clone();
    g.edges.iter_mut().filter(|e| e.from.instance == "mesh").for_each(|e| e.from = end("meshes.triangles"));
    g.inputs.retain(|i| i.name != "mesh");
    g.instances.push(instance_of("meshes", "mesh_lists"));
    g.edges.push(link("world.meshes", "meshes.changes"));
    let shown = |g: &mr_core::BuiltPipeline, lib: &mr_core::Library, mesh: Option<Vec<u32>>| {
        let mut p = CompiledPipeline::compile(g, lib).unwrap_or_else(|e| panic!("{e:?}"));
        mesh.into_iter().for_each(|words| mr_testing::give(&mut p, "mesh", words));
        mr_testing::outputs_at(&mut p, SIZE).unwrap_or_else(|e| panic!("{e}")).remove(0).words
    };
    let inside = mr_testing::planting(&g, &mut lib, one_triangle());
    let given = mr_testing::holding(&own, &lib, "planted_world");
    let triangle = OneTriangle::TRIANGLES.expect("stated")(&[])();
    assert!(shown(&inside, &lib, None) == shown(&given, &lib, Some(triangle)));
}
