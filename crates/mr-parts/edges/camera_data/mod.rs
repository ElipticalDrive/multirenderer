//! The camera data: where a viewer stands, the point it looks at (y up), the size of the
//! output rendered and the properties of the camera itself (its vertical field of view, its
//! lens shift and, for a camera of parallel rays, the view's height in cells), once a run.
//! A plain value set by the caller at an input node: the nodes reading it make of it what they
//! like (a camera makes rays of the pose). The grids a function runs over or writes are stated from its size by its shapes: [`pixels`] (one index per pixel,
//! row by row) and [`columns`] (one index per column).
//!
//! The view's number ([`NUMBER`]: which of the view's values this is, counted from the first, 1)
//! belongs to the view and is set with it from outside, once a run ([`crate::view_number`]); no
//! node counts runs for it. It is a part given on demand: held only where a reader states it reads
//! it ([`Port::reads`]), so the view of a pipeline none of whose nodes reads it does not change as
//! the runs go by.
//!
//! The view states its own moment and its camera's motion from there on ([`motion`]), always: whether
//! any node reads it changes nothing of the value, so one that does is put into a running pipeline
//! with all else standing. By it a reader puts the camera at another moment ([`View::camera_at`]), or tells whether the view goes on from one it read before ([`View::off`]).
//!
//! The view also holds the features requested with it ([`Parts::stated`](field@Parts::stated)):
//! those of [`VIEWED`] (each declared once, in [`crate::featured`], where every part may
//! name them), stated by knobs of the input node giving it (`input view : camera data lighting=1`),
//! each 0 (not requested, as where nothing is said) or 1. They change nothing of its value: a node taking its features from the view
//! ([`crate::featured::by_view`]) is made with those its view holds.
pub mod motion;
pub(crate) mod poses;

use mr_core::{ApiType, Category, DataCheck, Field, InputKnob, KnobDecl, Mode, Number, Parts, Port, Region, Role, Stored, Takes, TypePart, Value};

use crate::featured::{VIEWED, part};

/// The part of the view given on demand: the view's number.
pub(crate) const NUMBER: &str = "number";

/// The view's number as a part ([`NUMBER`]).
const NUMBERED: TypePart =
    TypePart { name: NUMBER, doc: "which of the view's values this is, counted from the first (1); 0 where no number was set", needs: &[] };

/// Its parts: the view's number, then each feature it can request ([`VIEWED`]), in that order.
const PARTS: &[TypePart] = &{
    let mut parts = [NUMBERED; VIEWED.len() + 1];
    let mut i = 0;
    while i < VIEWED.len() {
        parts[i + 1] = part(VIEWED[i]);
        i += 1;
    }
    parts
};

/// The features a view can request ([`VIEWED`]) by name: the full set, stated by knobs of its
/// input node.
const FEATURES: &[&str] = &{
    let mut names = [""; VIEWED.len()];
    let mut i = 0;
    while i < VIEWED.len() {
        names[i] = VIEWED[i].name;
        i += 1;
    }
    names
};

/// What a camera data edge carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// The output's width and height.
    pub w: u32,
    pub h: u32,
    /// The vertical field of view, degrees.
    pub fov: f32,
    /// The lens shift: the image moved up by this many half-heights (looking up or down with
    /// the eye kept level).
    pub shift: f32,
    /// The view's height in cells, for a camera whose rays do not spread (a field of view says
    /// nothing of it).
    pub height: f32,
    /// The view's number ([`NUMBER`]), where the value holds it; else 0.
    pub number: u32,
    /// Its moment and its camera's motion ([`motion`]).
    pub motion: motion::Motion,
}

impl View {
    /// The empty value of the type (its stored form read from no words): standing above the
    /// corner of the test world, looking at its middle, an output of no pixels, a field of view
    /// of 60 degrees, no lens shift, a height of 32 cells.
    pub(crate) const EMPTY: View = View { eye: [-10.0, 20.0, -10.0], target: [16.0, 4.0, 16.0], w: 0, h: 0, fov: 60.0, shift: 0.0, height: 32.0, number: 0, motion: motion::Motion { moment: 0, terms: [[0.0; 5]; motion::MOST] } };

    /// Its stored form: eye, then target, each x y z as `f32` bits, then width and height, then
    /// field of view, shift and height as `f32` bits, then its motion ([`motion::Motion`]).
    pub fn words(&self) -> Vec<u32> {
        let bits = |f: &[f32]| f.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
        [bits(&self.eye), bits(&self.target), vec![self.w, self.h], bits(&[self.fov, self.shift, self.height]), self.motion.words()].concat()
    }

    /// Its stored form holding the view's number: [`View::words`], then the number.
    fn words_numbered(&self) -> Vec<u32> {
        [self.words(), vec![self.number]].concat()
    }

    /// From its stored form, with or without the view's number (0 without); no words:
    /// [`View::EMPTY`].
    pub fn of(words: &[u32]) -> View {
        if words.len() < WORDS {
            return View::EMPTY;
        }
        let f = |i: usize| f32::from_bits(words[i]);
        let number = words.get(WORDS).copied().unwrap_or(0);
        let motion = motion::Motion::of(&words[PLACE..WORDS]);
        View { eye: [f(0), f(1), f(2)], target: [f(3), f(4), f(5)], w: words[6], h: words[7], fov: f(8), shift: f(9), height: f(10), number, motion }
    }
}

const TYPES: &[ApiType] = &[ApiType {
    api: "wgsl",
    name: "View",
    decls: concat!("struct View { x: f32, y: f32, z: f32, tx: f32, ty: f32, tz: f32, w: u32, h: u32, fov: f32, shift: f32, height: f32", motion::fields_wgsl!(), " }\n"),
}];

const NUMBERED_TYPES: &[ApiType] = &[ApiType {
    api: "wgsl",
    name: "ViewNumbered",
    decls: concat!("struct ViewNumbered { x: f32, y: f32, z: f32, tx: f32, ty: f32, tz: f32, w: u32, h: u32, fov: f32, shift: f32, height: f32", motion::fields_wgsl!(), ", number: u32 }\n"),
}];

/// Its fields, but for its motion's and its number.
const PLACED: [Field; PLACE] = [
    Field { name: "x", word: 0, number: Number::F32 },
    Field { name: "y", word: 1, number: Number::F32 },
    Field { name: "z", word: 2, number: Number::F32 },
    Field { name: "tx", word: 3, number: Number::F32 },
    Field { name: "ty", word: 4, number: Number::F32 },
    Field { name: "tz", word: 5, number: Number::F32 },
    Field { name: "w", word: 6, number: Number::U32 },
    Field { name: "h", word: 7, number: Number::U32 },
    Field { name: "fov", word: 8, number: Number::F32 },
    Field { name: "shift", word: 9, number: Number::F32 },
    Field { name: "height", word: 10, number: Number::F32 },
];

/// Its fields holding its number: [`PLACED`], then its motion's ([`motion::fields`]), then the number.
const NUMBERED_FIELDS: &[Field] = &{
    let mut all = [Field { name: NUMBER, word: WORDS, number: Number::U32 }; WORDS + 1];
    let moves = motion::fields(PLACE);
    let mut i = 0;
    while i < WORDS {
        all[i] = if i < PLACE { PLACED[i] } else { moves[i - PLACE] };
        i += 1;
    }
    all
};

/// Its fields holding none.
const FIELDS: &[Field] = NUMBERED_FIELDS.split_at(WORDS).0;

/// The words of its stored form before its motion's.
const PLACE: usize = 11;

/// The words of its stored form.
const WORDS: usize = PLACE + motion::WORDS;

fn upload(v: &Value) -> Vec<u32> {
    v.downcast_ref::<View>().expect("camera data").words()
}

fn upload_numbered(v: &Value) -> Vec<u32> {
    v.downcast_ref::<View>().expect("camera data").words_numbered()
}

fn download(words: &[u32], _: Option<Value>, _: mr_core::PartBits) -> Value {
    Box::new(View::of(words))
}

/// The grid of one index per pixel of the output, row by row from the top left.
pub const PIXELS: mr_core::Shape = mr_core::Shape::new("pixels", |words| {
    let v = View::of(words);
    [v.w, v.h]
});

/// A port carrying camera data: one element of its words (fields `x y z` the eye, `tx ty tz`
/// the target, `w h` the output's size, `fov` the vertical field of view in degrees, `shift`
/// the lens shift, `height` the view's height in cells, then its [`motion`]); in WGSL a `View` with
/// those fields. Where it holds the view's number ([`NUMBER`], asked by `.reads(NUMBER)` on a
/// reader's input), that comes last (field `number`), in WGSL a `ViewNumbered`.
pub fn port(role: impl Role) -> Port {
    Port { name: role.name(), ..variant(0) }.generators(&["picked_pose", "random_pose"])
}

/// What a view needs to be one: finite numbers, and a point looked at that is not the eye, which
/// gives no direction to look in.
const CHECKS: Option<&[DataCheck]> = Some(&[DataCheck::FINITE, DataCheck::of::<View>("looking", |_, words| {
    let v = View::of(words);
    (v.eye == v.target).then(|| format!("the point looked at is the eye itself, {:?}", v.eye))
})]);

/// The port of the type holding the parts `held` names (bit 0: [`NUMBER`]; the features, the bits
/// after it, change nothing of the value).
fn variant(held: mr_core::PartBits) -> Port {
    let stored = match held & 1 {
        0 => Stored { types: TYPES, fields: FIELDS, input_knobs: KNOBS, checks: CHECKS, ..Stored::new(WORDS, upload, download) },
        _ => Stored { types: NUMBERED_TYPES, fields: NUMBERED_FIELDS, input_knobs: KNOBS, checks: CHECKS, ..Stored::new(WORDS + 1, upload_numbered, download) },
    };
    Port::of::<View>("view").modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back().category(Category::new(
        "camera data",
        "Where a viewer stands, the point it looks at, the size of the output and the lens.",
    )).code("scalar", concat!("mr_parts::narrowing::{Unchanged::<", module_path!(), "::View>::narrow, Unchanged::<", module_path!(), "::View>::to}")).stored(stored).numbered(NUMBER).parts(Parts { parts: PARTS, variant: mr_core::variant(variant), stated: FEATURES, members: false, input_knobs: &[] })
}

/// The knobs of an input node of camera data (`input view : camera data level=1`): `level`
/// lets a node accepting only level views be used on any view through it; `headroom` and
/// `precision` state the form of the colour the pipeline gives out and need recompilation;
/// `white` is the user's offset from the default white point, read by the pipeline's mapping;
/// `faintest_light`, needing recompilation, is how faint a light still counts, `view_reach`,
/// `light_reach` and `media_reach`, needing it too, how far the camera's ray, a light and a medium
/// reach, `anisotropy`, needing it too, how many samples a texture read takes at most, and
/// `motion_terms`, needing it too, how many terms of the camera's motion are followed.
const KNOBS: &[InputKnob] = &[LEVEL, HEADROOM, PRECISION, WHITE, FAINTEST_LIGHT, view_reach(1000.0), light_reach(1000.0), media_reach(128.0), ANISOTROPY, motion::TERMS];

/// The headroom of the colour form above full white, in whole bits; 0 (none): SDR. More than the
/// highest the colour's form holds is refused by it ([`HIGHEST`](crate::image::HIGHEST)).
const HEADROOM: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "headroom",
        default: Some(0.0),
        doc: "The bits above full white the colour given out holds; 0 (none): SDR.",
        range: Some((0.0, crate::image::HIGHEST as f64)),
        step: 1.0,
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: true,
    widens: true,
};

/// The precision of the colour form, in bits after the point: met or exceeded, never missed.
pub(crate) const PRECISION: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "precision",
        default: Some(crate::image::ASKED),
        doc: "The bits after the point the colour given out holds at least.",
        range: Some((8.0, 24.0)),
        step: 1.0,
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: true,
    widens: false,
};

/// The white point's offset from its default, [`WHITE_POINT`](crate::display::WHITE_POINT), in cd/m2: it scales nothing in
/// the pipeline; the pipeline's mapping to a display reads it. Its range is white at 80 cd/m2
/// (sRGB's) to 480.
pub(crate) const WHITE: InputKnob = InputKnob {
    knob: KnobDecl {
        name: crate::display::WHITE,
        default: Some(0.0),
        doc: "The offset of full white from 203 cd/m2, read by the mapping to a display.",
        range: Some((-123.0, 277.0)),
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: false,
    widens: false,
};

/// How faint a light still counts, in stops below white (n: strength 2^-n), a whole number:
/// read by every node lit by the world's lights (`lights::faintest`), the
/// references too.
pub(crate) const FAINTEST_LIGHT: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "faintest_light",
        default: Some(16.0),
        doc: "How many stops below white a light's strength at a point may lie and still count there.",
        range: Some((4.0, 24.0)),
        step: 1.0,
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: true,
    widens: true,
};

/// How far the camera's ray goes, in units of its direction, from the eye to all it meets, also behind
/// what lets light through: read by every node asking what a pixel sees and by the shading going on
/// behind it ([`far`]), the references too.
const fn view_reach(default: f64) -> InputKnob {
    reach("view_reach", default, "How far from the eye things are seen, also behind what lets light through; beyond it is the sky.")
}

/// How far the camera's ray goes, in units of its direction: the view's knob `view_reach` reaching a
/// node made with `k` (WGSL: `$knob.view_reach`).
pub(crate) fn far(k: &mr_core::Knobs) -> f32 {
    k.recompiled("view_reach").expect("a view reaches every node instance following the camera's rays") as f32
}

/// How far a thing may stand from a point and still hide a light with a direction from it, in units of
/// distance: read by every node casting rays towards the world's lights (`lights::far`), the
/// references too. A light with a place hides behind what stands before it, however far.
const fn light_reach(default: f64) -> InputKnob {
    reach("light_reach", default, "How far from a point a thing may stand and still shadow it from a light that has a direction alone, as the sun.")
}

/// How far along the camera's ray the world's media are gathered, in units of distance: read by
/// every node following a ray through them (`ray_query::bodies::far`), the references too.
const fn media_reach(default: f64) -> InputKnob {
    reach("media_reach", default, "How far from the eye the world's media are seen; beyond it they take away and add no light.")
}

/// A knob of a distance, by its ratio, up to one no world made reaches.
const fn reach(name: &'static str, default: f64, doc: &'static str) -> InputKnob {
    InputKnob {
        knob: KnobDecl { name, default: Some(default), doc, range: Some((1.0, 65536.0)), spacing: mr_core::Spacing::Logarithmic, ..KnobDecl::NONE },
        apply: |_, _, _| {},
        member: "",
        recompiles: true,
        widens: false,
    }
}

/// The most samples a texture read takes along the long side of its footprint, 1 one sample: read by
/// the one read of pictures by their levels (`materials::levels`), the references' too.
pub(crate) const ANISOTROPY: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "anisotropy",
        default: Some(1.0),
        doc: "The most samples a texture read by mip levels takes along the long side of its footprint; 1: one sample.",
        range: Some((1.0, 16.0)),
        step: 1.0,
        spacing: mr_core::Spacing::Logarithmic,
        ..KnobDecl::NONE
    },
    apply: |_, _, _| {},
    member: "",
    recompiles: true,
    widens: false,
};

/// Level views: the eye kept, the target lifted or lowered to the eye's height, the looking up
/// or down moved into the lens shift (the point looked at stays in the middle of the output of
/// a view of no shift); a view looking straight up or down looks along z, tilted by 89 degrees
/// at most. A pinhole camera of a level view gives rays of each screen column in one vertical
/// plane.
pub const LEVEL: InputKnob = InputKnob {
    knob: KnobDecl {
        name: "level",
        default: Some(0.0),
        doc: "At 1, makes every view level: the eye's height kept, looking up or down by lens shift only.",
        modes: &[Mode { value: 0.0, name: "off" }, Mode { value: 1.0, name: "on" }],
        ..KnobDecl::NONE
    },
    apply: |words, _, knobs| {
        if knobs.iter().all(|&(n, v)| n != "level" || v == 0.0) {
            return;
        }
        let v = View::of(words);
        let l = level(&v);
        let bits = |f: f32| f.to_bits();
        [words[3], words[4], words[5], words[9]] = [bits(l.target[0]), bits(l.target[1]), bits(l.target[2]), bits(l.shift)];
        // A level view looks up or down by its shift: no term of its motion turns it there.
        (0..motion::MOST).for_each(|k| words[PLACE + motion::pitch(k)] = 0);
    },
    member: "",
    recompiles: false,
    widens: false,
};

/// `v` made level ([`LEVEL`]).
pub fn level(v: &View) -> View {
    let d = [0, 1, 2].map(|k| f64::from(v.target[k]) - f64::from(v.eye[k]));
    let flat = d[0].hypot(d[2]);
    let most = 89f64.to_radians();
    let pitch = d[1].atan2(flat).clamp(-most, most);
    if pitch == 0.0 && flat > 0.0 {
        return *v;
    }
    let half = (f64::from(v.fov).to_radians() / 2.0).tan();
    let target = match flat > 0.0 {
        true => [v.target[0], v.eye[1], v.target[2]],
        false => [v.eye[0], v.eye[1], v.eye[2] + 1.0],
    };
    View { target, shift: (f64::from(v.shift) + pitch.tan() / half) as f32, ..*v }
}

/// Outputs of an odd width and height: they have a middle column and a middle row of pixels.
pub(crate) const ODD: Region = Region {
    name: "odd",
    ty: std::any::TypeId::of::<View>,
    takes: Takes::Nothing,
    test: |v, _| v.downcast_ref::<View>().is_some_and(|v| v.w % 2 == 1 && v.h % 2 == 1),
};

/// The view's number is set as the view's field `number` where its value holds it, its motion told
/// from the views given before it ([`motion`]); a fly window
/// steers camera data as eye and target (its fields `x y z`, `tx ty tz`); the command line and a
/// window give the output's size as its fields `w h`.
pub fn edge_type() -> crate::EdgeType {
    let ty = std::any::TypeId::of::<View>();
    let look = |words: &[u32]| {
        let v = View::of(words);
        (v.eye.map(f64::from), v.target.map(f64::from))
    };
    crate::EdgeType {
        view_numbers: vec![crate::ViewNumber { ty, part: NUMBER, field: "number" }],
        viewpoints: vec![crate::Viewpoint { ty, fields: ["x", "y", "z", "tx", "ty", "tz"], of: look, motion: &motion::NAMES, terms: &motion::TERMS.knob, tell: motion::tell }],
        dimensions: vec![crate::Dimensions { ty, fields: ["w", "h"] }],
        ..crate::EdgeType::of(port)
    }
}
