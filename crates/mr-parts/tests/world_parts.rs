//! The world is one input node of a pipeline, its parts given where a node reads them: in a
//! shipped pipeline, a part no node reads (lighting where the view requests none, pictures
//! without textures) is no input of the pipeline's code, so it is neither fed, stored nor bound.
use mr_core::{BuiltPipeline, InputElement, Library, CompiledPipeline};
use mr_parts::{Fed, World, feed::Feeder, parts::{ChangesMeshes, ChangesVolume}};
use mr_testing::{built, end, sized, pipeline, set_field};

#[path = "sources/planted_world.rs"]
mod planted_world;
use planted_world::{In, Out, Planted, copies_and_ground, ground, mesh_alone, placed, with_lamp};

/// The inputs a pipeline of `g` is fed.
fn inputs(g: &BuiltPipeline) -> Vec<String> {
    let lib = mr_parts::library();
    let p = CompiledPipeline::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    p.inputs().into_iter().map(|(n, _)| n).collect()
}

/// Neither is it fed what only the nodes read that lighting alone reads: those finding the share of
/// each light, how open the sky is and the light arriving from other surfaces.
#[test]
fn a_pipeline_reading_no_lighting_is_fed_none() {
    let lit = pipeline("spine");
    let mut unlit = lit.clone();
    set_field(&mut unlit, "view", "lighting", Some(0.0));
    assert_ne!(lit, unlit);
    let (lit, unlit) = (inputs(&lit), inputs(&unlit));
    assert!(lit.iter().any(|n| n == "world.lighting.sky"), "{lit:?}");
    assert!(unlit.iter().all(|n| !n.starts_with("world.lighting")), "{unlit:?}");
    assert!(unlit.iter().any(|n| n == "world.volume") && unlit.iter().any(|n| n == "world.materials.colours"), "{unlit:?}");
}

/// The world's media stand beside its materials: held where the view requests media, lit or not, and
/// not held where it does not.
#[test]
fn media_are_held_with_the_materials_where_they_are_read() {
    let of = |lighting: f64, media: f64| {
        let mut g = pipeline("spine-lit-medium");
        [("lighting", lighting), ("media", media)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
        inputs(&g)
    };
    let holds = |of: &[String], part: &str| of.iter().any(|n| n.starts_with(part));
    for (lighting, media) in [(0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (1.0, 0.0)] {
        let of = of(lighting, media);
        assert_eq!(holds(&of, "world.materials.media"), media == 1.0, "{of:?}");
        assert_eq!(holds(&of, "world.lighting"), lighting == 1.0, "{of:?}");
    }
}

#[test]
fn a_pipeline_without_textures_holds_no_pictures() {
    let textured = pipeline("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    assert_ne!(textured, plain);
    let (textured, plain) = (inputs(&textured), inputs(&plain));
    assert!(textured.iter().any(|n| n == "world.materials.pictures"), "{textured:?}");
    assert!(plain.iter().all(|n| n != "world.materials.pictures"), "{plain:?}");
    let spine = inputs(&pipeline("spine"));
    assert!(spine.iter().all(|n| !n.contains("pictures")), "{spine:?}");
}

/// What [`shown`] gives: the run, or why it failed; and what is warned.
type Shown = (Result<Vec<u32>, mr_core::Failure>, Vec<(String, String)>);

/// The run of `g` given the world whose member `input` is as `change` makes it.
fn shown(g: &BuiltPipeline, input: &str, change: impl Fn(&mut Vec<u32>)) -> Shown {
    let mut p = CompiledPipeline::compile(g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut changed = false;
    for (name, element, mut words) in sized(g, [16, 12]) {
        if name == input {
            changed = true;
            change(&mut words);
        }
        // One that fails the pipeline is seen in its run.
        let _ = p.set_input(&name, &element, words);
    }
    assert!(changed, "no input `{input}`");
    let run = p.settled_values().map(|o| o[0].words.to_vec());
    (run, p.warned())
}

const PICTURES: &str = "world.materials.pictures";
const LIGHTS: &str = "world.lighting.lights";

/// Every material's side `side` of the textures stored as `words` names texture `named` (from 1 on,
/// 0 none), at the corners 0: the table of the sides, as the type lays it out, a word how many
/// materials and per side ten, the first the name.
fn name_on(words: &mut [u32], side: usize, named: u32) {
    const SIDE: usize = 10;
    let materials = words[0] as usize;
    for m in 0..materials {
        words[1 + SIDE * (6 * m + side)..][..SIDE].copy_from_slice(&[named, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// Where the first texel of the map stands in the textures stored as `words`: after the sides, how
/// many textures and each one's place, and the map's size.
fn first_texel(words: &[u32]) -> usize {
    let count = 1 + 60 * words[0] as usize;
    count + 1 + 4 * words[count] as usize + 2
}

/// A world whose data is broken: the reader that cannot go on fails the run, named with its input
/// and what is wrong; one that can says so, and shows what it says it goes on with.
#[test]
fn broken_data_is_said_by_what_reads_it() {
    let textured = pipeline("textured.rs");
    // The member broken, who reads it, what is said, and how it is broken.
    type Broken<'a> = (&'a str, &'a str, &'a str, &'a dyn Fn(&mut Vec<u32>));
    let stops: [Broken; 6] = [
        ("world.volume", "store", "material 70000", &|w| w[3] = 70000),
        ("world.volume", "store", "is set twice", &|w| w.extend_from_within(..4)),
        ("world.materials.colours", "shade", "`g` of item 0 is NaN", &|w| w[1] = f32::NAN.to_bits()),
        (LIGHTS, "shade", "light 0 is of kind 9", &|w| w[0] = 9),
        (PICTURES, "shade", "words end before", &|w| w.truncate(w.len() / 2)),
        (PICTURES, "shade", "texel 0 of the map", &|w| { let at = first_texel(w); w[at] = f32::INFINITY.to_bits() }),
    ];
    for (input, instance, said, change) in stops {
        let (run, _) = shown(&textured, input, change);
        let f = run.expect_err(said);
        assert!(f.at == instance && f.reason.starts_with("refused: ") && f.reason.contains(input) && f.reason.contains(said), "{f}");
    }
    let none_there = shown(&textured, PICTURES, |w| name_on(w, 2, 0));
    let (run, warned) = shown(&textured, PICTURES, |w| name_on(w, 2, 99));
    assert_eq!(run, none_there.0, "the colour in place of a texture not there");
    assert!(warned.len() == 1 && warned[0].0 == "shade" && warned[0].1.contains("names texture 98 of"), "{warned:?}");
    assert_eq!(none_there.1, []);
}

/// A light naming a texture the map has not shines alike every way, and its reader says so
/// whichever of the two came first.
#[test]
fn a_light_naming_a_texture_that_is_not_there_is_said() {
    let mut g = pipeline("spine");
    set_field(&mut g, "view", "light_textures", Some(1.0));
    let light = |texture: u32| move |w: &mut Vec<u32>| {
        const WORDS: usize = 19;
        let l = w.chunks_mut(WORDS).find(|l| l[0] != 3).expect("a light with a direction");
        l[15] = texture;
        l[16..19].copy_from_slice(&[0.0f32, 1.0, 0.0].map(f32::to_bits));
    };
    let (plain, warned) = shown(&g, LIGHTS, light(0));
    assert_eq!(warned, []);
    let (run, warned) = shown(&g, LIGHTS, light(1000));
    assert_eq!(run, plain);
    assert!(warned.iter().any(|(n, w)| n == "shade" && w.contains("names texture 999 of")), "{warned:?}");
}

/// A world lacking what a requested feature needs is said by its reader, which goes on with what it
/// says; one holding more than is read is given without it, and nothing is said.
#[test]
fn a_world_lacking_what_is_requested_is_said_and_one_with_more_is_not() {
    let textured = pipeline("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    let (run, warned) = shown(&textured, PICTURES, |w| *w = vec![0; 5]);
    let without = shown(&plain, "world.volume", |_| {});
    assert_eq!(run, without.0, "each material's colour");
    assert!(warned.len() == 1 && warned[0].0 == "shade" && warned[0].1.contains("maps no texture"), "{warned:?}");
    let (run, warned) = shown(&textured, LIGHTS, Vec::clear);
    assert!(run.is_ok() && warned.len() == 1 && warned[0].1.contains("it holds nothing"), "{warned:?}");
    // The world of textures, given to a view asking for none.
    let compiled = CompiledPipeline::compile(&plain, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut fed = mr_parts::Fed::with(compiled, mr_testing::pictured_by_side()).unwrap();
    mr_parts::set_size(&mut fed, [16, 12]).unwrap();
    assert!(!fed.run_once().unwrap()[0].words.is_empty());
    assert_eq!(fed.warned(), []);
}

/// A view looking at its own eye has no direction: said as the run begins, when all its fields
/// are set, not at one of them on the way to another place.
#[test]
fn a_view_is_looked_at_once_all_its_fields_are_set() {
    let g = pipeline("spine");
    let mut p = CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    for (name, element, words) in sized(&g, [16, 12]) {
        p.set_input(&name, &element, words).unwrap();
    }
    let mut at = |fields: [(&str, f64); 6]| {
        fields.iter().for_each(|(f, v)| p.set_input_field("view", f, *v).unwrap());
        p.next_values().map(|_| ())
    };
    at([("x", 1.0), ("y", 2.0), ("z", 3.0), ("tx", 5.0), ("ty", 6.0), ("tz", 7.0)]).unwrap();
    at([("x", 5.0), ("y", 6.0), ("z", 7.0), ("tx", 1.0), ("ty", 2.0), ("tz", 3.0)]).unwrap();
    let f = at([("x", 1.0), ("y", 2.0), ("z", 3.0), ("tx", 1.0), ("ty", 2.0), ("tz", 3.0)]).unwrap_err();
    assert!(f.reason.starts_with("refused: ") && f.reason.contains("is the eye itself"), "{f}");
}

/// The spine, what of it reads `lights` reading the node instance `lamp`'s if `lamp`.
fn spine_lit(lamp: bool) -> BuiltPipeline {
    let mut g = pipeline("spine");
    if lamp {
        let world = mr_testing::world(&g).to_string();
        let own = built(|s| {
            let instance = s.add(Planted::Lamp).named("lamp");
            instance.read(In::lights, s.input("world").named(&world));
            s.output(instance.out(Out::more)).named("lights");
        });
        g.edges.iter_mut().filter(|e| e.to.port == "lights").for_each(|e| e.from = end("lamp.more"));
        g.instances.extend(own.instances);
        g.edges.extend(own.edges);
    }
    g
}

/// The settled picture of `g`, of `lib`, fed world `world`.
fn picture(g: &BuiltPipeline, lib: &Library, world: (&'static str, World)) -> Vec<f32> {
    let compiled = CompiledPipeline::compile(g, lib).unwrap_or_else(|e| panic!("{e:?}"));
    let feeder = Feeder::among(&[world], &compiled.inputs(), &[]).unwrap();
    let mut fed = Fed::of(compiled, feeder);
    mr_parts::set_size(&mut fed, [64, 40]).unwrap();
    fed.run_settled().unwrap_or_else(|e| panic!("{e}"))[0].words.iter().map(|w| f32::from_bits(*w)).collect()
}

fn tests_world() -> (&'static str, World) {
    mr_parts::worlds().into_iter().find(|w| w.0 == mr_testing::tests_world()).expect("the tests' world")
}

/// Lighting is wired by itself: a node giving lights, one of them none of the world's, feeds every
/// reader of a world's lights, no world of its own beside it, and the picture is lit by that light
/// too: nowhere darker, somewhere brighter. What reads more of the world than such a node gives is
/// refused, naming both.
#[test]
fn a_node_giving_lights_alone_lights_the_picture() {
    let lib = with_lamp();
    let [plain, more] = [false, true].map(|lamp| picture(&spine_lit(lamp), &lib, tests_world()));
    assert_eq!(plain.len(), more.len());
    assert!(plain.iter().zip(&more).all(|(a, b)| b >= a), "darker by a light more");
    let brighter = plain.iter().zip(&more).filter(|(a, b)| **b > **a + 0.01).count();
    assert!(brighter > plain.len() / 50, "{brighter} of {} brighter", plain.len());

    let mut wrong = spine_lit(true);
    wrong.edges.iter_mut().filter(|e| e.to.port == "sky").for_each(|e| e.from = end("lamp.more"));
    let refused = CompiledPipeline::compile(&wrong, &lib).map(|_| ()).expect_err("a sky read of lights");
    assert!(refused.iter().any(|r| r.at.starts_with("shade.sky") && r.reason.contains("sky") && r.reason.contains("lamp.more")), "{refused:?}");
}

/// The voxels of the world and its mesh joined, each storage wired from the one world input; with
/// `mesh` alone the mesh's query, with `cells` alone the cells'.
fn both_shown(mesh: bool, cells: bool) -> BuiltPipeline {
    use mr_parts::parts::{ChangesMeshes, ChangesVolume, QueryHits, QueryPair, Shading, TrianglesQuery, ViewCamera, VolumeQuery};
    built(|s| {
        let view = s.input("camera data").named("view").field("w", 64).field("h", 40);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let prim = s.add(QueryHits::Primary).named("prim");
        prim.camera(cam.camera);
        prim.view(view);
        let of_cells = cells.then(|| {
            let (store, walk) = (s.add(ChangesVolume::DenseGrid).named("store"), s.add(VolumeQuery::Dda).named("walk"));
            store.changes(world);
            walk.volume(store.volume);
            walk.query
        });
        let of_mesh = mesh.then(|| {
            let (meshes, tris) = (s.add(ChangesMeshes::MeshLists).named("meshes"), s.add(TrianglesQuery::TriangleBvh).named("tris"));
            meshes.changes(world);
            tris.triangles(meshes.triangles);
            tris.instances(meshes.instances);
            tris.query
        });
        match (of_cells, of_mesh) {
            (Some(a), Some(b)) => {
                let join = s.add(QueryPair::QueryJoin).named("join");
                join.instance().read_each(In::query, [a, b]);
                prim.query(join.query);
            }
            (a, b) => _ = prim.query(a.or(b).expect("one of them")),
        }
        let shade = s.add(Shading::FaceShade).named("shade");
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        s.output(shade.colour).named("image");
    })
}

/// A world's volume and its meshes are asked for each by its own storage and held by it alone, and
/// a world holding one of them holds the other empty: joined, the picture is that of the one it
/// holds, whichever that is.
#[test]
fn volume_and_meshes_are_each_held_by_itself_and_empty_where_a_world_has_none() {
    let of = |mesh, cells| inputs(&both_shown(mesh, cells)).into_iter().filter(|n| n.starts_with("world.volume") || n.starts_with("world.meshes")).collect::<Vec<_>>();
    assert_eq!(of(false, true), ["world.volume"]);
    assert_eq!(of(true, false), ["world.meshes"]);
    assert_eq!(of(true, true).len(), 2);

    let lib = mr_parts::library();
    for (world, mesh) in [(("mesh_alone", mesh_alone()), true), (tests_world(), false)] {
        let shown = |mesh, cells| picture(&both_shown(mesh, cells), &lib, world.clone());
        let (joined, one, other) = (shown(true, true), shown(mesh, !mesh), shown(!mesh, mesh));
        assert!(joined == one, "{}: joined with nothing it is another picture", world.0);
        assert!(one != other, "{}: nothing is seen of it", world.0);
    }
}

/// `g`, the pipeline `mesh`, showing its world's mesh in place of its own input node's.
fn of_the_worlds_mesh(g: &mut BuiltPipeline) {
    let world = mr_testing::world(g).to_string();
    g.edges.iter_mut().filter(|e| e.from.instance == "mesh").for_each(|e| e.from = end("meshes.triangles"));
    g.inputs.retain(|i| i.name != "mesh");
    g.instances.push(mr_testing::instance_of("meshes", "mesh_lists"));
    g.edges.push(mr_testing::link(&world, "meshes.changes"));
}

/// The words of a triangle with its coordinates, as the change setting triangle 0 of a world's mesh to
/// it.
fn change_of(triangle: &[u32]) -> Vec<u32> {
    [&[0, 0, 1], &triangle[..9], &[0; 3], &triangle[9..]].concat()
}

/// A mesh stating no texture coordinates has no texture: where textures on meshes are requested it
/// is drawn in its material's plain colour, as where no texture is, and the storage that would give
/// them says so once, naming it. One stating them is drawn by them.
#[test]
fn a_mesh_without_texture_coordinates_is_drawn_plain_and_said() {
    let of = |asked: f64| {
        let mut g = pipeline("mesh");
        let world = mr_testing::world(&g).to_string();
        [("textures", asked), ("mesh_textures", asked)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
        of_the_worlds_mesh(&mut g);
        if g.edges.iter().all(|e| e.to.to_string() != "shade.pictures") {
            g.edges.push(mr_testing::link(&world, "shade.pictures"));
        }
        (g, format!("{world}.meshes"))
    };
    let lib = mr_parts::library();
    let shown = |asked: f64, own: Option<&[u32]>| {
        let (g, mesh) = of(asked);
        let p = CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        let feeder = Feeder::among(&[("mesh_alone", mesh_alone())], &p.inputs(), &[]).unwrap();
        let mut fed = Fed::of(p, feeder);
        mr_parts::set_size(&mut fed, [64, 40]).unwrap();
        let mut run = fed.run_settled().unwrap_or_else(|e| panic!("{e}"))[0].words.to_vec();
        if let Some(words) = own {
            // After the world's, in the place of its triangle.
            fed.set_input(&mesh, &InputElement::of("mesh changes", &["coordinates"]), words.to_vec()).unwrap();
            run = fed.compiled.settled_values().unwrap()[0].words.to_vec();
        }
        (run, fed.warned(), mesh)
    };
    let (plain, said, _) = shown(0.0, None);
    assert_eq!(said, []);
    let (run, said, mesh) = shown(1.0, None);
    assert!(run == plain, "another picture than its material's colour");
    assert!(said.len() == 1 && said[0].0 == "meshes", "{said:?}");
    assert!(["plain colour", &mesh, "states no texture coordinates"].iter().all(|w| said[0].1.contains(w)), "{said:?}");
    let corners = [6.0f32, 1.0, 6.0, 14.0, 9.0, 4.0, 4.0, 7.0, 14.0].map(f32::to_bits);
    let at = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0].map(f32::to_bits);
    let own = change_of(&corners.into_iter().chain([1, 1]).chain(at).collect::<Vec<u32>>());
    let (run, ..) = shown(1.0, Some(&own));
    assert!(run != plain, "its texture is seen");
}

/// A triangle naming a texture past the last of the world's map, or a material past the last of its
/// colours, is said once, at the mesh, naming the triangle and what is lacking, whether the mesh is
/// the world's or an input node's own; it is drawn in its material's plain colour, that of the last
/// material where its own has none. One naming what there is says nothing, and so does one naming a
/// texture where none are requested. Set right again, nothing stands of an input node's own.
#[test]
fn a_triangle_naming_what_the_materials_lack_is_drawn_plain_and_said_once() {
    let lib = mr_parts::library();
    // The world states one colour, and so one texture made of it.
    let (last, there) = (1, 1);
    let corners = [6.0f32, 1.0, 6.0, 14.0, 9.0, 4.0, 4.0, 7.0, 14.0].map(f32::to_bits);
    let at = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0].map(f32::to_bits);
    let triangle = |material: u32, texture: u32| corners.into_iter().chain([material, texture]).chain(at).collect::<Vec<u32>>();
    for own in [false, true] {
        let fed = |asked: f64| {
            let mut g = pipeline("mesh");
            let world = mr_testing::world(&g).to_string();
            [("textures", asked), ("mesh_textures", asked)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
            if !own {
                of_the_worlds_mesh(&mut g);
            }
            if g.edges.iter().all(|e| e.to.to_string() != "shade.pictures") {
                g.edges.push(mr_testing::link(&world, "shade.pictures"));
            }
            let p = CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
            let feeder = Feeder::among(&[("mesh_alone", mesh_alone())], &p.inputs(), &[]).unwrap();
            let mut fed = Fed::of(p, feeder);
            mr_parts::set_size(&mut fed, [64, 40]).unwrap();
            fed.run_settled().unwrap_or_else(|e| panic!("{e}"));
            (fed, if own { "mesh".to_string() } else { format!("{world}.meshes") }, format!("{world}.materials"))
        };
        let (mut with, mesh, materials) = fed(1.0);
        let (mut without, ..) = fed(0.0);
        let shown = |fed: &mut Fed, words: Vec<u32>| {
            let (ty, words) = if own { ("triangles", words) } else { ("mesh changes", change_of(&words)) };
            // What is said of a change stays: what it brought is what was not said before.
            let before = if own { vec![] } else { fed.warned() };
            fed.set_input(&mesh, &InputElement::of(ty, &["coordinates"]), words).unwrap();
            let run = fed.compiled.settled_values().unwrap()[0].words.to_vec();
            (run, fed.warned().into_iter().filter(|w| !before.contains(w)).collect::<Vec<_>>())
        };
        let (textured, said) = shown(&mut with, triangle(1, there));
        assert_eq!(said, [], "own {own}: the last texture");
        let (plain, said) = shown(&mut with, triangle(1, 0));
        // The world's own mesh stated none either, which was said.
        assert_eq!(said.len(), usize::from(own), "own {own}: no coordinates alone: {said:?}");
        assert!(textured != plain, "own {own}: its texture is seen");

        let (run, said) = shown(&mut with, triangle(1, there + 1));
        assert!(run == plain, "own {own}: another picture than its material's colour");
        assert!(said.len() == 1 && said[0].0 == mesh, "own {own}: {said:?}");
        let words = ["plain colour", &mesh, "triangle 0", &format!("texture {there} of {there}"), &format!("{materials}.pictures")];
        assert!(words.iter().all(|w| said[0].1.contains(w)), "own {own}: {said:?}");
        assert_eq!(shown(&mut without, triangle(1, there + 1)).1, [], "own {own}: no textures requested");

        let (of_last, said) = shown(&mut without, triangle(last, 0));
        assert_eq!(said, [], "own {own}: the last material");
        let (run, said) = shown(&mut without, triangle(last + 1, 0));
        assert!(run == of_last, "own {own}: another colour than the last material's");
        assert!(said.len() == 1 && said[0].0 == mesh, "own {own}: {said:?}");
        let words = ["last material's colour", &mesh, "triangle 0", &format!("material {} of {last}", last + 1), &format!("{materials}.colours")];
        assert!(words.iter().all(|w| said[0].1.contains(w)), "own {own}: {said:?}");
        assert_eq!(shown(&mut without, triangle(last, 0)).1, [], "own {own}: set right again");
    }
}

/// What a world's source tells of its cells reaches one storage and what it tells of its meshes
/// another, each named by its member, though both are of one type: each storage, natively and on
/// the GPU, is asked by what it is told and gives of the cells it holds those in the box named to
/// it. The pipeline written out says so too.
#[test]
fn each_reader_is_told_of_the_member_it_names() {
    let lib = mr_parts::library();
    for gpu in [false, true] {
        let mut g = built(|s| {
            let world = s.input("world").named("world");
            for member in ["volume", "meshes"] {
                let store = s.add(ChangesVolume::BrickMap).named(&format!("by_{member}"));
                store.changes(world);
                store.asked(world.told_of(member));
                s.output(store.held).named(member);
            }
            let lists = s.add(ChangesMeshes::MeshLists).named("lists");
            lists.changes(world);
            s.output(lists.triangles).named("triangles");
        });
        assert!(["volume", "meshes"].iter().all(|m| g.to_string().contains(&format!(".told_of({m:?})"))), "{g}");
        if gpu {
            mr_testing::on_gpu(&mut g, |n| n.id.starts_with("by_"));
        }
        let Some(mut p) = mr_testing::made(&g, &lib, mr_core::Options::default()) else {
            assert!(gpu, "a device natively");
            eprintln!("SKIPPED: no GPU can be opened here");
            continue;
        };
        let inputs = p.inputs();
        let set = |p: &mut CompiledPipeline, name: &str, words: Vec<u32>| {
            let ty = &inputs.iter().find(|i| i.0 == name).unwrap_or_else(|| panic!("no input {name}: {inputs:?}")).1;
            p.set_input(name, &InputElement::of(ty, &[]), words).unwrap();
        };
        // A cell at 0 and one at 5, of materials 1 and 2.
        for (member, x) in [("volume", 0), ("meshes", 5)] {
            set(&mut p, &mr_core::asking::told(&format!("world.{member}")), planted_world::wants(1, [x, 0, 0], [x + 1, 1, 1]));
        }
        // What is told of a value comes with it.
        set(&mut p, "world.volume", vec![0, 0, 0, 1, 5, 0, 0, 2]);
        set(&mut p, "world.meshes", change_of(&[0; 10]));
        let out = p.settled_values().unwrap_or_else(|e| panic!("gpu {gpu}: {e}"));
        let gave = |name: &str| out.iter().find(|o| o.name == name).map(|o| o.words.to_vec());
        assert_eq!((gave("volume"), gave("meshes")), (Some(vec![0, 0, 0, 1]), Some(vec![5, 0, 0, 2])), "gpu {gpu}");
        assert_eq!(gave("triangles").map(|t| t.len()), Some(17), "gpu {gpu}: the mesh's one triangle");
    }
}

/// Of a world several members are answered back: to be told of none by name is refused, naming
/// them, and so is one that is not there, at the end that says it; the others stand.
#[test]
fn a_member_told_of_is_named_where_there_are_several() {
    let told = |of: Option<&str>| {
        let g = built(|s| {
            let world = s.input("world").named("world");
            let store = s.add(ChangesVolume::BrickMap).named("store");
            store.changes(world);
            store.asked(of.map_or(world.told(), |m| world.told_of(m)));
            s.output(store.held).named("held");
        });
        let refused = CompiledPipeline::compile(&g, &mr_parts::library()).err().unwrap_or_default();
        refused.into_iter().map(|e| (e.why, e.at.to_string(), e.reason)).collect::<Vec<_>>()
    };
    assert_eq!(told(Some("volume")), []);
    for (of, why, at) in [(None, mr_core::Why::Conflict, "world.told"), (Some("lighting"), mr_core::Why::Unknown, "world.told.lighting")] {
        let refused = told(of);
        assert!(matches!(&refused[..], [(w, a, said)] if *w == why && a == at && said.contains("`volume`, `meshes`")), "{of:?}: {refused:?}");
    }
}

/// How far the view of [`walked`] reaches, and the pixels it has.
const REACH: i32 = 14;
const PIXELS: [u32; 2] = [48, 30];

/// The world's mesh seen from near, its storage the node `storage`; where `parts` it wants what the
/// input node `matters` names. What the storage holds is given too.
fn walked(storage: &str, parts: bool, gpu: bool) -> BuiltPipeline {
    let mut g = both_shown(true, false);
    for (field, value) in [("fov", 70.0), ("view_reach", f64::from(REACH))] {
        set_field(&mut g, "view", field, Some(value));
    }
    let meshes = mr_testing::instance_mut(&mut g, "meshes");
    *meshes = mr_testing::instance_of("meshes", storage);
    if parts {
        meshes.knobs.push(("strategy".into(), 1.0));
        g.inputs.push(mr_testing::input_instance("matters", "world state", &[]));
        g.edges.push(mr_testing::link("matters", "meshes.heuristic"));
    }
    mr_testing::show(&mut g, "triangles", "meshes.triangles");
    mr_testing::show(&mut g, "instances", "meshes.instances");
    if gpu {
        // The query is asked in the code of the hits.
        mr_testing::on_gpu(&mut g, |n| ["cam", "prim", "shade"].contains(&n.id.as_str()));
    }
    g
}

/// A view going through a world of copies of a mesh, and through one of a large mesh standing once,
/// both going on meanwhile, sees with the pieces lying in a box about it what it sees with the whole
/// world: natively and on the GPU, by every storage. Its storage holds at each step what lies in the
/// box, and nothing of the boxes before; so too where the pipeline is started over on the way, its
/// storage then beginning as at its first run.
#[test]
fn a_view_going_through_a_world_in_parts_sees_the_whole_world() {
    let lib = mr_parts::library();
    for (k, world) in copies_and_ground().into_iter().enumerate() {
        for (storage, gpu) in [("mesh_lists", false), ("mesh_map", false), ("mesh_lists", true)] {
            let made = |parts: bool| {
                let p = mr_testing::made(&walked(storage, parts, gpu), &lib, mr_core::Options::default())?;
                let feeder = Feeder::among(&[("planted", world.clone())], &p.inputs(), &[]).unwrap();
                let mut fed = Fed::of(p, feeder);
                mr_parts::set_size(&mut fed, PIXELS).unwrap();
                Some(fed)
            };
            let (Some(mut whole), Some(mut parted)) = (made(false), made(true)) else {
                assert!(gpu, "a device natively");
                continue;
            };
            let mut pictures = std::collections::BTreeSet::new();
            for step in 0..8u32 {
                let what = format!("world {k}, {storage}, gpu {gpu}, step {step}");
                let eye = [9 * step as i32 - 30, 4, 5 * step as i32 - 20];
                let (lo, hi) = (eye.map(|c| c - REACH - 1), eye.map(|c| c + REACH + 1));
                let matters = parted.input_element("matters").unwrap().clone();
                if step == 5 {
                    // Nothing is wanted but where nothing is: nothing held before is there again.
                    parted.set_input("matters", &matters, planted_world::matters(100, [9000; 3], [9001; 3])).unwrap();
                    parted.restart().unwrap_or_else(|e| panic!("{what}: {e}"));
                    let begun = parted.compiled.settled_values().unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert!(begun[1].words.is_empty() && begun[2].words.is_empty(), "{what}: something held before is there");
                }
                parted.set_input("matters", &matters, planted_world::matters(step + 1, lo, hi)).unwrap();
                let [all, some] = [&mut whole, &mut parted].map(|p| {
                    let to = [eye[0] + 6, eye[1] - 3, eye[2] + 5];
                    for (field, v) in ["x", "y", "z", "tx", "ty", "tz"].into_iter().zip(eye.into_iter().chain(to)) {
                        p.set_input_field("view", field, f64::from(v)).unwrap();
                    }
                    p.run_settled().unwrap_or_else(|e| panic!("{what}: {e}"))
                });
                assert!(all[0].words == some[0].words, "{what}: another picture than of the whole world");
                pictures.insert(some[0].words.to_vec());
                // What each piece's bounds meet; none lies within a margin of the box's sides.
                let meets = |least: [f32; 3], past: [f32; 3]| (0..3).all(|a| least[a] < hi[a] as f32 && past[a] > lo[a] as f32);
                let value = step + 1;
                let held = [&some[1], &some[2]].map(|o| o.words.to_vec());
                let lie = |size: usize, held: &[u32], at: &[usize]| held.chunks_exact(size).map(|w| at.iter().map(|&i| f32::from_bits(w[i])).collect::<Vec<_>>()).collect::<Vec<_>>();
                if k == 0 {
                    let lying = placed(value).into_iter().filter(|at| meets(at.map(|c| c + 0.25), at.map(|c| c + 2.75)));
                    assert_eq!(lie(12, &held[1], &[3, 7, 11]), lying.map(Vec::from).collect::<Vec<_>>(), "{what}: the copies held");
                    assert_eq!(held[0], all[1].words.to_vec(), "{what}: the mesh, whole");
                } else {
                    let lying = ground(value).into_iter().filter(|c| {
                        let of = |of: fn(f32, f32) -> f32| [0, 1, 2].map(|a| [c[a], c[3 + a], c[6 + a]].into_iter().reduce(of).unwrap());
                        meets(of(f32::min), of(f32::max))
                    });
                    assert_eq!(lie(17, &held[0], &[0, 1, 2, 3, 4, 5, 6, 7, 8]), lying.map(Vec::from).collect::<Vec<_>>(), "{what}: the triangles held");
                    assert_eq!(held[1].len(), 12, "{what}: its one placement");
                }
                assert!(some[1].words.len() + some[2].words.len() < (all[1].words.len() + all[2].words.len()) / 10, "{what}: little of it is held");
            }
            assert!(pictures.len() > 6, "world {k}: every step sees another picture");
        }
    }
}
