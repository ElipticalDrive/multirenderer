//! The yardsticks make the pixels of the pipeline they stand for, the spine shaded by material
//! and face (`plain`): the CPU loop those of it run on the CPU, the shader those of it run all on
//! the GPU, for two world sizes and two screens.
use mr_testing::pipeline;

use mr_core::CompiledPipeline;
use mr_parts::image::{Image, Rgb};
use mr_yardsticks::{GpuSpine, Grid, Pose, Screen, cpu_frame};

const TMAX: f32 = 1000.0;

/// The pipeline's pixels on its second frame of `screen` (its camera data's size), the world it
/// holds the test world of floor edge `size`, there whole.
fn pipeline_image(name: &str, size: i32, screen: Screen) -> Vec<[u8; 3]> {
    let (name, settings) = name.split_once(' ').unwrap_or((name, ""));
    let g = pipeline(&format!("{name} world={} world.size={size} {settings}", mr_testing::tests_world()));
    let mut p = mr_testing::running(CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}")));
    mr_parts::set_size(&mut p, [screen.w, screen.h]).unwrap();
    p.run_settled().unwrap();
    let out = p.run_settled().unwrap().into_iter().find(|o| o.name == "image").unwrap();
    mr_parts::show(&out, None).expect("shown").rgb
}

/// The 8-bit pixels of a frame of colours, row by row, as the program shows them.
fn image(colours: &[[f32; 3]]) -> Vec<[u8; 3]> {
    Image::of(colours.len() as u32, 1, colours.iter().map(|&c| Rgb(c))).rgb
}

/// The share of pixels equal.
fn matching(a: &[[u8; 3]], b: &[[u8; 3]]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b).filter(|(x, y)| x == y).count() as f64 / a.len() as f64
}

const CASES: [(i32, Screen); 2] = [
    (32, Screen { w: 160, h: 100 }),
    (77, Screen { w: 123, h: 61 }),
];

#[test]
fn cpu_loop_makes_the_spines_pixels() {
    for (size, screen) in CASES {
        let mut colours = vec![];
        cpu_frame(
            &Grid::world(size),
            Pose::default(),
            screen,
            TMAX,
            &mut colours,
        );
        let share = matching(&image(&colours), &pipeline_image("plain", size, screen));
        assert_eq!(share, 1.0, "size {size}: {:.3} % equal", 100.0 * share);
    }
}

#[test]
fn shader_makes_the_spines_pixels() {
    for (size, screen) in CASES {
        let spine = match GpuSpine::new(&Grid::world(size), Pose::default(), screen, TMAX) {
            Ok(s) => s,
            Err(e) => return eprintln!("skipped: {e}"),
        };
        let mut colours = vec![];
        spine.frame(&mut colours);
        let share = matching(&image(&colours), &pipeline_image("plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", size, screen));
        assert_eq!(share, 1.0, "size {size}: {:.3} % equal", 100.0 * share);
    }
}
