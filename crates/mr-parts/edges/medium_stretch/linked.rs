//! A feature that changes nothing, by the media told (`told_stretch`), which tell the same
//! whatever lets light through: what the check of a technique says of it.
use mr_core::known::{Expect, Frame, Known};
use mr_core::{Component, DynNode, Io, Ray};
use mr_parts::edges::medium_stretch::{Seen, Stretches, Value, put};

use crate::features::told_of;

mr_core::roles! { out { stretch } }

/// Media doing nothing to the light.
struct Clear;

impl Stretches for Clear {
    fn seen(&self, _: &Ray, _: f32, _: f32, _: usize, _: [u32; 2]) -> Seen {
        Seen::CLEAR
    }
}

impl DynNode for Clear {
    fn call(&mut self, _: usize, io: &mut Io) {
        put(io, Out::stretch, Clear);
    }
}

/// Known answers of the media told, by hand from what they say of themselves: a ray along +z from
/// the middle of a cell's side, over 1 of medium 0 at pixel 0, and over 128 of medium 1 at pixel 3.
fn answers() -> Vec<Known> {
    let known = |name, length: f32, which: usize, x: u32, kept: [f32; 3], added: [f32; 3]| {
        let expect = Expect::asked(move |v: &Value| {
            let got = v.seen(&Ray { origin: [0.5, 0.5, 0.0], dir: [0.0, 0.0, 1.0] }, 0.0, length, which, [x, 0]);
            let right = (got.kept, got.added) == (kept, added);
            (!right).then(|| format!("{got:?}, not {kept:?} and {added:?}")).into_iter().collect()
        });
        Known { name, at: vec![], frames: vec![Frame { inputs: (0..6).map(|_| None).collect(), expect: vec![Some(expect)] }] }
    };
    // What the direction and the origin's distance from the middle of its cell add along z.
    let (l, z) = (1.0 / 128.0, 0.0625 + 0.015625);
    vec![
        known("a short stretch", 1.0, 0, 0, [1.0 - l / 2.0, 1.0 - l / 4.0, 1.0 - l * 0.75], [l / 8.0, l / 8.0, l / 8.0 + z]),
        known("a long one", 128.0, 1, 3, [31.0 / 64.0, 47.0 / 64.0, 15.0 / 64.0], [11.0 / 64.0, 11.0 / 64.0, 11.0 / 64.0 + z]),
    ]
}

/// A feature no input can show, since it changes nothing, is stated so by the code of each API:
/// what it chooses by the feature is empty. With code there instead the check fails, at that API
/// alone; and so it does where the statement is false.
#[test]
fn a_feature_changing_nothing_is_stated_by_the_code_alone() {
    const EMPTY: &str = "$with transparency\n$end\n";
    let mut lib = mr_parts::library();
    // Reads the sky's light with what lets light through too, where it tells the same, and says
    // so; its reference as it is.
    let mut told = lib.component("told_stretch").unwrap();
    let through = lib.component("lit_shade").unwrap().inputs.iter().flat_map(mr_core::Port::features).find(|f| f.name == "transparency").unwrap();
    let truth = Component { meta: &[("is", "reference"), ("scattering", "told")], known: mr_core::known_maker(answers), ..told.clone() };
    mr_testing::remade(&mut lib, "lit_medium_reference", mr_core::component_maker(move || truth.clone()));
    for input in &mut told.inputs {
        *input = match input.name {
            "sky" => input.clone().reads_with("lighting.sky", through),
            "view" => input.clone().reads("transparency"),
            _ => continue,
        };
    }
    for (_, text) in &mut told.code {
        *text = format!("{EMPTY}{text}").leak();
    }
    let with = |code: Vec<(&'static str, &'static str)>, new: Option<mr_core::MakeNode>| {
        let c = Component { code, new: new.unwrap_or(told.new.clone()), meta: &[("is", "technique"), ("scattering", "told")], ..told.clone() };
        let mut lib = lib.clone();
        lib.components_mut().push(("planted_stretch", mr_core::component_maker(move || c.clone())));
        lib
    };
    let planted = |code, new| {
        let said = told_of(&with(code, new), "planted_stretch", 2, &["transparency"]);
        println!("{said:#?}");
        said
    };
    assert!(told.code.iter().all(|(_, text)| text.matches(EMPTY).count() == 1), "{:?}", told.code);
    assert_eq!(planted(told.code.clone(), None), Vec::<String>::new());
    // The same code whichever way it is chosen, or a line that does nothing: no statement.
    let chosen = |api: &str, text: &str| match api {
        "scalar" => format!("$with transparency\n{0}\n$else\n{0}\n$end\n", text.replace(EMPTY, "")),
        _ => text.replace(EMPTY, "$with transparency\nconst planted = 0u;\n$end\n"),
    };
    let usual = mr_core::check::check(&with(told.code.clone(), None), "planted_stretch", &mr_core::check::Sampling { seeds: vec![1], frames: 2, ways: 4 });
    let reached = |api: &str| usual.iter().any(|s| s.placement.starts_with(&format!("{api} on ")) && s.outcome.is_ok());
    assert!(reached("scalar"));
    for (at, (api, _)) in told.code.iter().enumerate() {
        let mut code = told.code.clone();
        code[at].1 = chosen(api, code[at].1).leak();
        let said = planted(code, None);
        assert!(said.len() == usize::from(reached(api)) && said.iter().all(|l| l.starts_with(mr_core::guard::NOT_SHOWN) && l.contains(&format!("({api} on "))), "{said:#?}");
    }
    // Made without the feature, natively another node.
    let own = told.new.clone();
    let changing = mr_core::node_maker(move |k| if k.with("transparency") { own(k) } else { Box::new(Clear) });
    let said = planted(told.code.clone(), Some(changing));
    assert!(said.len() == 1 && said[0].starts_with(mr_core::guard::MISSTATED) && said[0].contains("(scalar on "), "{said:#?}");
}
