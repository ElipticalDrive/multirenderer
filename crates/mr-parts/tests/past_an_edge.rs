//! A ray going on behind a surface it sees through is asked for from a distance along it, never from
//! the point there: that point, rounded, may lie across an edge the ray has not reached, in a cell
//! it never meets. By one ray worked by hand, given to every pixel by a camera of its own, on the CPU
//! and on the GPU, through every walk of a stored volume and through the references.
//!
//! The ray starts at (-1 - 7u, 1 - 1025/2^24, -1 - 2u), u = 1/4096, of direction (1, 2^-15, 1). It
//! enters the pane, the cell at the origin, at t = 1 + 7u and leaves it upwards in z at t = 2 + 2u.
//! Asked again from 1/1024 behind that, t = 2 + 6u, y is 1 - 2^-26 there, which no f32 holds: the
//! point rounds to y = 1, into the block at (0, 1, 1). But the ray crosses x = 1 at t = 2 + 7u, and
//! y = 1 only at t = 2 + 8u, so it passes that block by, on to the wall at z = 5, met at t = 6 + 2u.
use mr_core::{Component, DynNode, Io, Library, Program};

/// The camera of that ray alone: a node of an orthographic camera whose view is of no height, given
/// what it holds (eye, forward, right, up, half the height, shift) and never aimed anew.
struct One(Box<dyn DynNode>);

impl DynNode for One {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f > 0 {
            self.0.call(f, io);
        }
    }
    fn words_version(&self) -> u64 {
        self.0.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
}

/// How long the ray is outside the pane before the wall, in units of its direction: up to it, and
/// from where it leaves it.
const OUTSIDE: f64 = (1.0 + 7.0 / 4096.0) + 4.0;

/// The library, its orthographic camera that of the one ray.
fn library() -> Library {
    let mut lib = mr_parts::library();
    let camera = &mut lib.components_mut().iter_mut().find(|(n, _)| *n == "orthographic_camera").expect("listed").1;
    let c = camera();
    let new = c.new.clone();
    let one = Component {
        new: mr_core::node_maker(move |k| {
            const U: f32 = 1.0 / 4096.0;
            let (origin, dir) = ([-1.0 - 7.0 * U, 1.0 - 1025.0 / 16777216.0, -1.0 - 2.0 * U], [1.0, 1.0 / 32768.0, 1.0]);
            let mut node = new(k);
            node.take_words(vec![[origin, dir, [0.0; 3], [0.0; 3]].concat().into_iter().chain([0.0; 2]).map(f32::to_bits).collect()]);
            Box::new(One(node))
        }),
        // Not its scalar code, made for its own node.
        code: c.code.iter().copied().filter(|(api, _)| *api != "scalar").collect(),
        ..c
    };
    *camera = mr_core::component_maker(move || one.clone());
    lib
}

/// The wall of material 2 the ray meets at z = 5, and where `BESIDE` the pane, of material 1, letting
/// all light through, and the block of material 3 the ray passes by.
fn feed<const BESIDE: bool>(path: &str) -> Option<mr_parts::NewFeed> {
    match path {
        "geometry" => Some(|_| {
            let wall = (3..7).flat_map(|x| (-1..3).map(move |y| [x as u32, y as u32, 5, 2]));
            let beside = [[0, 0, 0, 1], [0, 1, 1, 3]].into_iter().filter(|_| BESIDE);
            let mut cells = Some(wall.chain(beside).flatten().collect::<Vec<u32>>());
            Box::new(move || cells.take().unwrap_or_default())
        }),
        "materials.transmission" => Some(|_| Box::new(|| vec![1.0f32.to_bits()])),
        // Taking away 1/8 of the light per unit of distance around the cells, nothing in them; it
        // scatters none; no light, phase, height or refraction.
        "lighting.media" => Some(|_| Box::new(|| {
            [0.125, 0.125, 0.125, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0f32].map(f32::to_bits).to_vec()
        })),
        _ => {
            let worlds = mr_parts::worlds();
            (worlds.iter().find(|w| w.0 == mr_testing::pictured_by_side()).expect("the world").1.feed)(path)
        }
    }
}

/// The colour of the ray's pixel by `walk`, `shade` and `seen`, through the media where `media`, the
/// media on the GPU where `gpu`; None where no device opens.
fn colour(beside: bool, media: bool, [walk, shade, seen]: [&str; 3], gpu: bool) -> Option<[f32; 3]> {
    let mut g = mr_testing::structure("spine-lit-medium view.transparency=1 view.lighting=0");
    mr_testing::set_field(&mut g, "view", "media", Some(f64::from(u8::from(media))));
    let more = [("walk.query", "shade.query"), ("world", "shade.transmission"), ("world", "share.transmission")];
    g.edges.extend(more.map(|(from, to)| mr_testing::link(from, to)));
    for (id, name) in [("cam", "orthographic_camera"), ("walk", walk), ("shade", shade), ("seen", seen)] {
        mr_testing::node_mut(&mut g, id).component = name.into();
    }
    if gpu {
        mr_testing::on_gpu(&mut g, |n| n.id == "seen");
    }
    let mut all = mr_parts::worlds();
    all.retain(|w| w.0 == mr_testing::pictured_by_side());
    all[0].1.feed = if beside { feed::<true> } else { feed::<false> };
    let options = mr_core::Options { builds: mr_core::Builds::Wait, ..Default::default() };
    let p = match Program::compile_with(&g, &library(), options) {
        Err(e) if mr_testing::unopened(&e) => return None,
        p => p.unwrap_or_else(|e| panic!("{walk}, {shade}, {seen}: {e:?}")),
    };
    let chosen: Vec<_> = p.inputs().iter().map(|i| (i.0.clone(), all[0].0.to_string())).collect();
    let feeder = mr_parts::Feeder::among(&all, &p.inputs(), &chosen).unwrap_or_else(|e| panic!("{e}"));
    let mut p = mr_parts::Fed::of(p, feeder);
    mr_parts::set_size(&mut p, [1, 1]).unwrap();
    let words = p.frame().unwrap_or_else(|e| panic!("{e}")).into_iter().find(|o| o.name == "image").expect("image").words;
    Some([0, 1, 2].map(|k| f32::from_bits(words[k])))
}

/// The wall is seen through the pane as if neither it nor the block were there, and through the media
/// exp(-1/8 of the way outside the pane) of that, counted in units of the ray's direction as every
/// distance along it is.
#[test]
fn a_ray_seen_through_a_pane_passes_the_block_past_the_edge() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made = lib.made();
    let ty = made.type_name(made.part("dda").expect("listed")).expect("typed");
    let walks = made.of_type(ty).filter(|p| p.meaning == Some(mr_core::Meaning::Compared) && p.component.loss != mr_core::Loss::Design);
    let mut ways: Vec<_> = walks.flat_map(|p| [false, true].map(|gpu| ([p.name, "lit_shade", "through_media"], gpu))).collect();
    assert!(ways.len() > 6, "{ways:?}");
    ways.push((["dda", "lit_reference", "through_media_reference"], false));
    let kept = (-OUTSIDE / 8.0).exp() as f32;
    let mut wrong = vec![];
    for (parts, gpu) in ways {
        let of = |beside, media| colour(beside, media, parts, gpu);
        let (Some(wall), Some(plain), Some(got)) = (of(false, false), of(true, false), of(true, true)) else {
            eprintln!("no device, skipped");
            continue;
        };
        assert!(wall.iter().any(|c| *c > 0.0), "{parts:?}: nothing seen");
        let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1.0e-5);
        if !close(plain, wall) || !close(got, wall.map(|c| c * kept)) {
            wrong.push(format!("{parts:?}, gpu {gpu}: {plain:?}, not {wall:?}; through the media {got:?}, not {kept} of it"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
