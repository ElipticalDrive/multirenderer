//! A generator of camera data for the checks of nodes that follow the camera's motion
//! ([`camera_data::motion`]): an output of `w` by `h`, and each run, by chance, the camera of the run
//! before flown on (five in eight: by up to a unit, turning by up to a fifth of a radian, within 4 to
//! 30 thousandths of a second, its motion told), standing still, moved so but told none, or set
//! elsewhere (each one in eight): at a random place within `distance` cells of the origin along each
//! axis, looking level or up or down by up to a radian. The first run is of one place, whatever the
//! seed: a check settling a history over runs that stand still at the next seed's first is so given a
//! camera that stands. The view's number is random too, given where a reader reads it. `seed` chooses
//! them.
use crate::edges::camera_data::{self, View, motion};
use crate::nodes::view_source::Out;
use crate::random::{self, hash};
use crate::setting;
use mr_core::Node;

struct NodeInstance {
    seed: u32,
    distance: f32,
    /// The output's size, the same every run.
    size: [u32; 2],
    run: u32,
    /// The camera's place, its angles about the upright axis and up.
    eye: [f32; 3],
    turned: [f32; 2],
    /// The view of the run before.
    last: Option<View>,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The run's view.
    #[function(gives = Out::view)]
    fn view(&mut self) -> View {
        let s = random::of_run(self.seed, self.run);
        let r = |i: u32| 2.0 * random::unit(hash(s ^ i)) - 1.0;
        let does = if self.run == 0 { 5 } else { hash(s) % 8 };
        self.run += 1;
        if does == 7 {
            self.eye = [r(1), r(2), r(3)].map(|c| c * self.distance);
            self.turned = [r(4) * std::f32::consts::PI, r(5)];
        } else if does != 5 {
            self.eye = [0, 1, 2].map(|k| self.eye[k] + 0.5 * r(1 + k as u32));
            self.turned = [self.turned[0] + 0.2 * r(4), (self.turned[1] + 0.2 * r(5)).clamp(-1.0, 1.0)];
        }
        let ([yaw, pitch], e) = (self.turned, self.eye);
        let target = [e[0] + yaw.cos() * pitch.cos(), e[1] + pitch.sin(), e[2] + yaw.sin() * pitch.cos()];
        let mut view = View { eye: e, target, w: self.size[0], h: self.size[1], number: hash(s ^ 8), ..View::EMPTY };
        let passed = 17_000 + (13_000.0 * r(6)) as i32;
        view.motion = motion::Motion::led(&view, self.last.as_slice(), passed as u32, 1, does == 7);
        if does == 6 {
            view.motion.terms = motion::Motion::default().terms;
        }
        self.last = Some(view);
        view
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![camera_data::port(Out::view).gives(camera_data::NUMBER).within(camera_data::ODD, &[("w", 33.0), ("h", 33.0)])],
        knobs: vec![
            setting::seed(1.0, "which ways and places"),
            setting::share("distance", 30.0, (1.0, 1024.0), "a camera set elsewhere is within this many cells of the origin along each axis"),
            setting::size("w", 33.0, (1.0, 4096.0), "the output's width"),
            setting::size("h", 31.0, (1.0, 4096.0), "the output's height"),
        ],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, distance: k.get("distance") as f32, size: [k.get("w") as u32, k.get("h") as u32], run: 0, eye: [-8.5, 6.25, -9.75], turned: [0.7, -0.4], last: None })),
        )
    })
}
