//! The world is one input node of a pipeline, its parts given where a node reads them: in a
//! shipped pipeline, a part no node reads (lighting where the view requests none, pictures
//! without textures) is no input of the pipeline's code, so it is neither fed, stored nor bound.
use mr_core::{BuiltPipeline, InputElement, CompiledPipeline};
use mr_parts::{Fed, World, feed::Feeder, parts::{ChangesMeshes, ChangesVolume}};
use mr_testing::{built, end, pipeline, set_field};

#[path = "sources/planted_world.rs"]
mod planted_world;
use planted_world::{mesh_alone, with_lamp};
use crate::planted_meshes::{PIXELS, both_shown, copies_and_ground, goes_to, ground, matters, placed, walked};

/// The parts of its world, each an input ([`mr_testing::by_parts`]), a pipeline of `g` is given.
fn parts_read(g: &BuiltPipeline) -> Vec<String> {
    inputs(&mr_testing::by_parts(g))
}

/// The inputs a pipeline of `g` is given.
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
    let (lit, unlit) = (parts_read(&lit), parts_read(&unlit));
    assert!(lit.iter().any(|n| n == "world_sky"), "{lit:?}");
    assert!(unlit.iter().all(|n| !["world_sky", "world_lights"].contains(&n.as_str())), "{unlit:?}");
    assert!(unlit.iter().any(|n| n == mr_testing::CELLS) && unlit.iter().any(|n| n == "world_colours"), "{unlit:?}");
}

/// The world's media stand beside its materials: held where the view requests media, lit or not, and
/// not held where it does not.
#[test]
fn media_are_held_with_the_materials_where_they_are_read() {
    let of = |lighting: f64, media: f64| {
        let mut g = pipeline("spine-lit-medium");
        [("lighting", lighting), ("media", media)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
        parts_read(&g)
    };
    let holds = |of: &[String], part: &str| of.iter().any(|n| n.starts_with(part));
    for (lighting, media) in [(0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (1.0, 0.0)] {
        let of = of(lighting, media);
        assert_eq!(holds(&of, "world_media"), media == 1.0, "{of:?}");
        assert_eq!(holds(&of, "world_lights"), lighting == 1.0, "{of:?}");
    }
}

#[test]
fn a_pipeline_without_textures_holds_no_pictures() {
    let textured = pipeline("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    assert_ne!(textured, plain);
    let (textured, plain) = (parts_read(&textured), parts_read(&plain));
    assert!(textured.iter().any(|n| n == PICTURES), "{textured:?}");
    assert!(plain.iter().all(|n| n != PICTURES), "{plain:?}");
    let spine = parts_read(&pipeline("spine"));
    assert!(spine.iter().all(|n| !n.contains("pictures")), "{spine:?}");
}

/// What [`shown`] gives: the run, or why it failed; and what is warned.
type Shown = (Result<Vec<u32>, mr_core::Failure>, Vec<(String, String)>);

/// The run of `g` given its world by its parts, the one at `input` as `change` makes it.
fn shown(g: &BuiltPipeline, input: &str, change: impl Fn(&mut Vec<u32>)) -> Shown {
    let g = &mr_testing::by_parts(g);
    let mut p = CompiledPipeline::compile(g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    mr_parts::set_size(&mut p, [16, 12]).unwrap();
    let mut changed = false;
    for name in p.inputs().into_iter().map(|i| i.0).filter(|n| n.starts_with("world_")) {
        let (element, mut words) = (p.input_element(&name).unwrap().clone(), mr_testing::values_of(&name, 0.0)());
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

const PICTURES: &str = "world_pictures";
const LIGHTS: &str = "world_lights";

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
        (mr_testing::CELLS, "store", "material 70000", &|w| w[3] = 70000),
        (mr_testing::CELLS, "store", "is set twice", &|w| w.extend_from_within(..4)),
        ("world_colours", "shade", "`g` of item 0 is NaN", &|w| w[1] = f32::NAN.to_bits()),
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
    assert!(warned.iter().any(|(n, w)| n == "direct" && w.contains("names texture 999 of")), "{warned:?}");
}

/// A world lacking what a requested feature needs is said by its reader, which goes on with what it
/// says; one holding more than is read is given without it, and nothing is said.
#[test]
fn a_world_lacking_what_is_requested_is_said_and_one_with_more_is_not() {
    let textured = pipeline("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    let (run, warned) = shown(&textured, PICTURES, |w| *w = vec![0; 5]);
    let without = shown(&plain, mr_testing::CELLS, |_| {});
    assert_eq!(run, without.0, "each material's colour");
    assert!(warned.len() == 1 && warned[0].0 == "shade" && warned[0].1.contains("maps no texture"), "{warned:?}");
    let (run, warned) = shown(&textured, LIGHTS, Vec::clear);
    assert!(run.is_ok() && warned.len() == 1 && warned[0].1.contains("it holds nothing"), "{warned:?}");
    // The world of textures, given to a view asking for none.
    let lib = mr_parts::library();
    let plain = mr_testing::holding(&plain, &lib, mr_testing::pictured_by_side());
    let mut p = mr_testing::running(CompiledPipeline::compile(&plain, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    mr_parts::set_size(&mut p, [16, 12]).unwrap();
    assert!(!p.run_once().unwrap()[0].words.is_empty());
    assert_eq!(p.warned(), []);
}

/// A view looking at its own eye has no direction: said as the run begins, when all its fields
/// are set, not at one of them on the way to another place.
#[test]
fn a_view_is_looked_at_once_all_its_fields_are_set() {
    let g = pipeline("spine");
    let mut p = CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    mr_parts::set_size(&mut p, [16, 12]).unwrap();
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
        let lights = g.edges.iter().map(|e| &e.from).find(|from| **from == end("day.lights")).expect("the light is read").clone();
        g.edges.iter_mut().filter(|e| e.from == lights).for_each(|e| e.from = end("lamp.more"));
        g.instances.push(mr_testing::instance_of("lamp", "lamp"));
        g.edges.push(mr_testing::link(&lights.to_string(), "lamp.lights"));
    }
    g
}

/// The settled picture of `p`, its world made inside.
fn settled(p: CompiledPipeline) -> Vec<f32> {
    let mut p = mr_testing::running(p);
    mr_parts::set_size(&mut p, [64, 40]).unwrap();
    p.run_settled().unwrap_or_else(|e| panic!("{e}"))[0].words.iter().map(|w| f32::from_bits(*w)).collect()
}

/// The settled picture of `g`, its world made by a node of `world`; black where nothing of it is shown.
fn picture(g: &BuiltPipeline, world: World) -> Vec<f32> {
    let mut lib = mr_parts::library();
    let g = mr_testing::planting(g, &mut lib, world);
    let mut p = CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    mr_parts::set_size(&mut p, [64, 40]).unwrap();
    p.settled_values().unwrap_or_else(|e| panic!("{e}"))[0].words.iter().map(|w| f32::from_bits(*w)).collect()
}

/// Lighting is wired by itself: a node giving lights, one of them none of the world's, feeds every
/// reader of a world's lights, no world of its own beside it, and the picture is lit by that light
/// too: nowhere darker, somewhere brighter. What reads more of the world than such a node gives is
/// refused, naming both.
#[test]
fn a_node_giving_lights_alone_lights_the_picture() {
    let lib = with_lamp();
    let [plain, more] = [false, true].map(|lamp| settled(CompiledPipeline::compile(&spine_lit(lamp), &lib).unwrap_or_else(|e| panic!("{e:?}"))));
    assert_eq!(plain.len(), more.len());
    assert!(plain.iter().zip(&more).all(|(a, b)| b >= a), "darker by a light more");
    let brighter = plain.iter().zip(&more).filter(|(a, b)| **b > **a + 0.01).count();
    assert!(brighter > plain.len() / 50, "{brighter} of {} brighter", plain.len());

    let mut wrong = spine_lit(true);
    wrong.edges.iter_mut().filter(|e| e.to.port == "sky").for_each(|e| e.from = end("lamp.more"));
    let refused = CompiledPipeline::compile(&wrong, &lib).map(|_| ()).expect_err("a sky read of lights");
    assert!(refused.iter().any(|r| r.at.starts_with("shade.sky") && r.reason.contains("sky") && r.reason.contains("lamp.more")), "{refused:?}");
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

    let of_cells = mr_testing::world_of(mr_testing::tests_world(), None);
    for (name, world, mesh) in [("a mesh alone", mesh_alone(), true), ("cells alone", of_cells, false)] {
        let shown = |mesh, cells| picture(&both_shown(mesh, cells), world.clone());
        let (joined, one, other) = (shown(true, true), shown(mesh, !mesh), shown(!mesh, mesh));
        assert!(joined == one, "{}: joined with nothing it is another picture", name);
        assert!(one != other, "{}: nothing is seen of it", name);
    }
}

/// `g`, the pipeline `mesh`, showing its world's mesh, given at `meshes`, in place of its own input node's.
fn of_the_worlds_mesh(g: &mut BuiltPipeline, meshes: &str) {
    g.edges.iter_mut().filter(|e| e.from.instance == "mesh").for_each(|e| e.from = end("meshes.triangles"));
    g.inputs.retain(|i| i.name != "mesh");
    g.instances.push(mr_testing::instance_of("meshes", "mesh_lists"));
    g.edges.push(mr_testing::link(meshes, "meshes.changes"));
}

/// `g`, its world [`mesh_alone`]'s, what it says of its meshes the input [`MESHES`] where anything reads
/// them; run settled at its first value.
fn of_mesh_alone(g: &BuiltPipeline) -> mr_testing::Running {
    let mut lib = mr_parts::library();
    let mut g = mr_testing::planting(g, &mut lib, mesh_alone());
    let read = g.edges.iter().any(|e| e.from == end("world.meshes"));
    if read {
        g.edges.iter_mut().filter(|e| e.from == end("world.meshes")).for_each(|e| e.from = end(MESHES));
        g.inputs.push(mr_testing::input_instance(MESHES, "mesh changes", &[]));
    }
    let mut p = mr_testing::running(CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    if read {
        let world = mesh_alone();
        let mesh = (world.feed)("meshes").expect("its mesh")(&world.defaults())();
        p.set_input(MESHES, &InputElement::of("mesh changes", &[]), mesh).unwrap();
    }
    mr_parts::set_size(&mut p, [64, 40]).unwrap();
    p.run_settled().unwrap_or_else(|e| panic!("{e}"));
    p
}

const MESHES: &str = "world_meshes";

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
        [("textures", asked), ("mesh_textures", asked)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
        of_the_worlds_mesh(&mut g, "world.meshes");
        if g.edges.iter().all(|e| e.to.to_string() != "shade.pictures") {
            g.edges.push(mr_testing::link("world.pictures", "shade.pictures"));
        }
        g
    };
    let shown = |asked: f64, own: Option<&[u32]>| {
        let mut fed = of_mesh_alone(&of(asked));
        let mut run = fed.run_settled().unwrap_or_else(|e| panic!("{e}"))[0].words.to_vec();
        if let Some(words) = own {
            // After the world's, in the place of its triangle.
            fed.set_input(MESHES, &InputElement::of("mesh changes", &["coordinates"]), words.to_vec()).unwrap();
            run = fed.compiled.settled_values().unwrap()[0].words.to_vec();
        }
        (run, fed.warned())
    };
    let (plain, said) = shown(0.0, None);
    assert_eq!(said, []);
    let (run, said) = shown(1.0, None);
    assert!(run == plain, "another picture than its material's colour");
    assert!(said.len() == 1 && said[0].0 == "meshes", "{said:?}");
    assert!(["plain colour", MESHES, "states no texture coordinates"].iter().all(|w| said[0].1.contains(w)), "{said:?}");
    let corners = [6.0f32, 1.0, 6.0, 14.0, 9.0, 4.0, 4.0, 7.0, 14.0].map(f32::to_bits);
    let at = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0].map(f32::to_bits);
    let own = change_of(&corners.into_iter().chain([1, 1]).chain(at).collect::<Vec<u32>>());
    let (run, ..) = shown(1.0, Some(&own));
    assert!(run != plain, "its texture is seen");
}

/// `g`, its world an input whole in place of the nodes making it and its day: the checks of a mesh
/// against the materials ([`mr_core::Meets`]) stand between the parts of one such input.
fn of_a_whole_world(g: &BuiltPipeline) -> BuiltPipeline {
    let (mut g, making) = (g.clone(), [mr_testing::WORLD, "day"]);
    g.instances.retain(|n| !making.contains(&n.id.as_str()));
    g.edges.retain(|e| !making.contains(&e.to.instance.as_str()));
    g.edges.iter_mut().filter(|e| making.contains(&e.from.instance.as_str())).for_each(|e| e.from = end(mr_testing::WORLD));
    g.inputs.push(mr_testing::input_instance(mr_testing::WORLD, "world", &[]));
    g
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
            let mut g = of_a_whole_world(&pipeline("mesh"));
            let world = mr_testing::WORLD;
            [("textures", asked), ("mesh_textures", asked)].iter().for_each(|(f, v)| set_field(&mut g, "view", f, Some(*v)));
            if !own {
                of_the_worlds_mesh(&mut g, world);
            }
            if g.edges.iter().all(|e| e.to.to_string() != "shade.pictures") {
                g.edges.push(mr_testing::link(world, "shade.pictures"));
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

/// Where the pieces stand, copies in the world `k` = 0 and triangles in the other of
/// [`copies_and_ground`], that a pipeline of [`walked`] gave as held (`given`); and where those
/// stand that lie in the box `at` as of value `value` of the world.
fn lying(k: usize, value: u32, (lo, hi): mr_parts::boxes::Cuboid, given: &[mr_core::compile::Output]) -> [Vec<Vec<f32>>; 2] {
    // What each piece's bounds meet; none lies within a margin of the box's sides.
    let meets = |least: [f32; 3], past: [f32; 3]| (0..3).all(|a| least[a] < hi[a] as f32 && past[a] > lo[a] as f32);
    let lie = |words: &[u32], size: usize, at: &[usize]| words.chunks_exact(size).map(|w| at.iter().map(|&i| f32::from_bits(w[i])).collect()).collect();
    if k == 0 {
        let lying = placed(value).into_iter().filter(|at| meets(at.map(|c| c + 0.25), at.map(|c| c + 2.75)));
        return [lie(&given[2].words, 12, &[3, 7, 11]), lying.map(Vec::from).collect()];
    }
    let lying = ground(value).into_iter().filter(|c| {
        let of = |of: fn(f32, f32) -> f32| [0, 1, 2].map(|a| [c[a], c[3 + a], c[6 + a]].into_iter().reduce(of).unwrap());
        meets(of(f32::min), of(f32::max))
    });
    [lie(&given[1].words, 17, &[0, 1, 2, 3, 4, 5, 6, 7, 8]), lying.map(Vec::from).collect()]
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
                if step == 5 {
                    // Nothing is wanted but where nothing is: nothing held before is there again.
                    let element = parted.input_element("matters").unwrap().clone();
                    parted.set_input("matters", &element, matters(100, [9000; 3], [9001; 3])).unwrap();
                    parted.restart().unwrap_or_else(|e| panic!("{what}: {e}"));
                    let begun = parted.compiled.settled_values().unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert!(begun[1].words.is_empty() && begun[2].words.is_empty(), "{what}: something held before is there");
                }
                let at = goes_to(&mut parted, step);
                goes_to(&mut whole, step);
                let [all, some] = [&mut whole, &mut parted].map(|p| p.run_settled().unwrap_or_else(|e| panic!("{what}: {e}")));
                assert!(all[0].words == some[0].words, "{what}: another picture than of the whole world");
                pictures.insert(some[0].words.to_vec());
                let [held, lying] = lying(k, step + 1, at, &some);
                assert_eq!(held, lying, "{what}: the pieces held");
                if k == 0 {
                    assert_eq!(some[1].words, all[1].words, "{what}: the mesh, whole");
                } else {
                    assert_eq!(some[2].words.len(), 12, "{what}: its one placement");
                }
                assert!(some[1].words.len() + some[2].words.len() < (all[1].words.len() + all[2].words.len()) / 10, "{what}: little of it is held");
            }
            assert!(pictures.len() > 6, "world {k}: every step sees another picture");
        }
    }
}

/// Right after a restart the source may give what was wanted before it, the new wish not heard yet:
/// more than is wanted, and nothing wrong. The storage then holds what lies in the box wanted
/// before, as the world stands at that very run and not as it was when the pipeline began over; and
/// from the run on in which the new wish is answered what lies in the new box, nothing of the other.
/// Every section runs once a run, so the restart falls between the two each time.
#[test]
fn right_after_a_restart_a_storage_holds_the_world_as_it_stands() {
    let lib = mr_parts::library();
    for (k, world) in copies_and_ground().into_iter().enumerate() {
        for storage in ["mesh_lists", "mesh_map"] {
            let what = format!("world {k}, {storage}");
            let options = mr_core::Options { deterministic: true, ..Default::default() };
            let p = mr_testing::made(&walked(storage, true, false), &lib, options).expect("natively");
            let feeder = Feeder::among(&[("planted", world.clone())], &p.inputs(), &[]).unwrap();
            let (mut p, mut value) = (Fed::of(p, feeder), 0);
            mr_parts::set_size(&mut p, PIXELS).unwrap();
            // Runs until the storage holds what lies in the box of `step`: how many runs before held
            // what lies in the box `before`, all else but nothing at all being wrong.
            let mut until = |p: &mut Fed, step: u32, before: Option<mr_parts::boxes::Cuboid>| {
                let (at, mut old) = (goes_to(p, step), 0);
                for _ in 0..3000 {
                    value += 1;
                    let given = p.run_once().unwrap_or_else(|e| panic!("{what}, value {value}: {e}"));
                    let [held, wanted] = lying(k, value, at, &given);
                    assert!(!wanted.is_empty());
                    if held == wanted {
                        return (at, old);
                    }
                    match before.map(|b| lying(k, value, b, &given)) {
                        Some([held, right]) => assert_eq!(held, right, "{what}, value {value}: held of the wish before"),
                        None => assert!(held.is_empty(), "{what}, value {value}: held before anything is given"),
                    }
                    old += 1;
                    std::thread::yield_now();
                }
                panic!("{what}: never given");
            };
            let (first, _) = until(&mut p, 1, None);
            p.restart().unwrap();
            let (second, old) = until(&mut p, 6, Some(first));
            assert!(old > 0, "{what}: the wish before was answered first");
            assert!((0..3).any(|a| first.1[a] < second.0[a]), "the boxes lie apart");
        }
    }
}
