//! Changes to the world's meshes this run, a part of the world ([`super`]): one mesh and the
//! placements of its copies, each triangle and each copy a piece with a number of its own, there from
//! now on or gone. What is held first arrives as changes from no mesh at all; a part of a world
//! arrives as its pieces set and leaves as they are gone. A piece appears at most once in one run's
//! set. Its values are changes ([`mr_core::Port::changes`]): those made since a reader's last run
//! join into one, each piece's last change kept. A storage of them gives what it holds as whole
//! lists, a mesh ([`triangles`]) and its placements ([`instances`]), each by number.
//!
//! Where a piece lies is its source's to know ([`pieces`]), not said with it.
pub mod instances;
pub mod pieces;
pub mod triangles;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use instances::Instance;
use mr_core::{
    Across, ApiType, Category, ChangesJoin, DataCheck, Element, ElementPart, Field, Number, PartBits, Parts, Port,
    Role, Set, Stored,
};
use triangles::{Coordinates, Full, PARTS, Triangle};

/// A piece of the world's meshes as it is from now on, by its number among those of its kind; none:
/// it is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// A triangle of the mesh; of its parts those its value holds count.
    Triangle(u32, Option<Triangle<Full>>),
    /// A placement of a copy of the mesh.
    Copy(u32, Option<Instance>),
}

/// The kinds of pieces, as the stored form names them.
pub(crate) const TRIANGLE: u32 = 0;
pub(crate) const COPY: u32 = 1;

impl Change {
    /// Which piece it is of: its kind and its number.
    pub fn id(&self) -> (u32, u32) {
        match *self {
            Change::Triangle(number, _) => (TRIANGLE, number),
            Change::Copy(number, _) => (COPY, number),
        }
    }

    fn write(&self, held: PartBits, out: &mut Vec<u32>) {
        let (kind, number) = self.id();
        let (there, mut numbers, mut material, mut parts) = (!matches!(self, Change::Triangle(_, None) | Change::Copy(_, None)), [0; 12], 0, Full::NONE);
        match self {
            Change::Triangle(_, Some(t)) => {
                numbers.iter_mut().zip(t.corners.iter().flatten()).for_each(|(n, c)| *n = c.to_bits());
                (material, parts) = (u32::from(t.material), t.parts);
            }
            Change::Copy(_, Some(by)) => numbers.iter_mut().zip(by.m.iter().flatten()).for_each(|(n, c)| *n = c.to_bits()),
            _ => {}
        }
        out.extend([kind, number, u32::from(there)].into_iter().chain(numbers).chain([material]));
        Full::write_held(held, &parts, out);
    }

    fn read(w: &[u32], held: PartBits) -> Change {
        let (number, there, n) = (w[1], w[2] != 0, |k: usize| f32::from_bits(w[3 + k]));
        let of_triangle = || Triangle {
            corners: std::array::from_fn(|c| std::array::from_fn(|a| n(3 * c + a))),
            material: w[MATERIAL] as u16,
            parts: Full::read_held(held, &w[WORDS..], Full::NONE),
        };
        match w[0] {
            TRIANGLE => Change::Triangle(number, there.then(of_triangle)),
            _ => Change::Copy(number, there.then(|| Element::read(&w[3..MATERIAL]))),
        }
    }
}

/// The words of a change holding no part, and which of them is the material.
pub(crate) const WORDS: usize = 16;
const MATERIAL: usize = WORDS - 1;

/// What an edge of mesh changes carries: this run's, each piece at most once, one type whatever
/// parts its triangles hold ([`triangles::Coordinates`]).
#[derive(Clone, Debug, Default)]
pub struct Value {
    changes: Arc<Vec<Change>>,
    /// The bits of the parts held.
    held: PartBits,
}

impl Value {
    /// The value of `changes`, their triangles holding the parts set in `held`.
    pub fn of(changes: Vec<Change>, held: PartBits) -> Value {
        Value { changes: Arc::new(changes), held }
    }
}

impl std::ops::Deref for Value {
    type Target = [Change];
    fn deref(&self) -> &[Change] {
        &self.changes
    }
}

/// The names of a change's numbers: a triangle's corners, three each, the last three none's; or a
/// copy's placement, row by row.
const NUMBERS: [&str; 12] = ["n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9", "n10", "n11"];

/// The declarations of the changes per set of parts held, by its bits.
static FORMS: LazyLock<Vec<(&'static [Field], &'static [ApiType])>> = LazyLock::new(|| (0..1 << PARTS.len()).map(form).collect());

fn form(held: PartBits) -> (&'static [Field], &'static [ApiType]) {
    let mut fields: Vec<(&'static str, Number)> = ["kind", "number", "there"].map(|n| (n, Number::U32)).to_vec();
    fields.extend(NUMBERS.map(|n| (n, Number::F32)));
    fields.push(("material", Number::U32));
    Full::fields_held(held, &mut fields);
    let wgsl = |n: Number| match n {
        Number::F32 => "f32",
        Number::I32 => "i32",
        Number::U32 => "u32",
    };
    let of_parts: String = PARTS.iter().enumerate().filter(|(k, _)| held >> k & 1 == 1).map(|(_, p)| format!("_{}", p.name)).collect();
    let name: &'static str = format!("MeshChange{of_parts}").leak();
    let members: Vec<String> = fields.iter().map(|(name, number)| format!("{name}: {}", wgsl(*number))).collect();
    let decls = format!("struct {name} {{ {} }}\n", members.join(", ")).leak();
    let fields: Vec<Field> = fields.into_iter().enumerate().map(|(word, (name, number))| Field { name, word, number }).collect();
    (fields.leak(), vec![ApiType { api: "wgsl", name, decls }].leak())
}

/// How changes join, per set of parts held, by its bits: a set more is refused here until it has one.
const JOINS: [ChangesJoin; 1 << PARTS.len()] = [joined::<WORDS>, joined::<{ WORDS + <Coordinates as ElementPart>::FIELDS.len() }>];

/// Changes made one after another as one: each piece's last change, where the piece first appeared.
fn joined<const N: usize>(values: &[&[u32]], into: &mut Vec<u32>) {
    let mut at = HashMap::new();
    for w in values.iter().flat_map(|v| v.as_chunks::<N>().0) {
        match at.entry([w[0], w[1]]) {
            std::collections::hash_map::Entry::Occupied(e) => into[*e.get()..][..N].copy_from_slice(w),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(into.len());
                into.extend_from_slice(w);
            }
        }
    }
}

/// What lies between the meshes two values make of none, holding no part, as a world gives them:
/// each piece that differs, as the later has it, gone where that has none.
pub(crate) fn between() -> crate::Between {
    crate::Between { ty: std::any::TypeId::of::<Value>(), changes: apart }
}

fn apart(from: &[u32], to: &[u32]) -> Vec<u32> {
    let pieces = |v: &[u32]| -> HashMap<[u32; 2], [u32; WORDS]> { v.as_chunks::<WORDS>().0.iter().map(|w| ([w[0], w[1]], *w)).collect() };
    let (before, after) = (pieces(from), pieces(to));
    let gone = from.as_chunks::<WORDS>().0.iter().filter(|w| w[2] != 0 && !after.contains_key(&w[..2]));
    let differs = |w: &&[u32; WORDS]| before.get(&w[..2]).map_or(w[2] != 0, |b| b != *w);
    let set = to.as_chunks::<WORDS>().0.iter().filter(differs);
    gone.flat_map(|w| gone_words([w[0], w[1]])).chain(set.flatten().copied()).collect()
}

/// The words, no part held, that say the piece `kind`, `number` gone.
pub(crate) fn gone_words([kind, number]: [u32; 2]) -> [u32; WORDS] {
    std::array::from_fn(|k| [kind, number].get(k).copied().unwrap_or(0))
}

/// The check that every change is of a kind there is, its material a number a triangle can hold, and
/// that no piece appears twice.
const PIECES: DataCheck = DataCheck::of::<Value>("pieces", |form, words| {
    let mut seen = HashSet::new();
    words.chunks_exact(form.words).enumerate().find_map(|(k, w)| {
        let (kind, number) = (w[0], w[1]);
        let name = if kind == TRIANGLE { "triangle" } else { "copy" };
        if kind > COPY || w[2] > 1 {
            return Some(format!("change {k} is of kind {kind}, there {}: neither goes past 1", w[2]));
        } else if w[MATERIAL] > u32::from(u16::MAX) {
            return Some(format!("{name} {number} is of material {}, past the last, {}", w[MATERIAL], u16::MAX));
        }
        (!seen.insert((kind, number))).then(|| format!("{name} {number} is set twice"))
    })
});

/// The check that some triangle that came states texture coordinates, where any came: asked by a
/// storage giving them ([`mr_core::Port::goes_on`]), as a mesh may state none.
pub(crate) const CORNERED: DataCheck = DataCheck::of::<Value>("mapped", |form, words| {
    let tex = form.fields.iter().find(|f| f.name == triangles::TEXTURE)?.word;
    let mut came = words.chunks_exact(form.words).filter(|w| w[0] == TRIANGLE && w[2] != 0).peekable();
    (came.peek().is_some() && came.all(|w| w[tex] == 0)).then(|| "the mesh states no texture coordinates".into())
});

fn upload(v: &mr_core::Value) -> Vec<u32> {
    let value = v.downcast_ref::<Value>().expect("mesh changes");
    let mut out = Vec::with_capacity(value.len() * FORMS[value.held as usize].0.len());
    value.iter().for_each(|c| c.write(value.held, &mut out));
    out
}

fn download(stored: &[u32], _: Option<mr_core::Value>, held: PartBits) -> mr_core::Value {
    let each = stored.chunks_exact(FORMS[held as usize].0.len());
    Box::new(Value::of(each.map(|w| Change::read(w, held)).collect(), held))
}

/// Change `c` as one of a value holding fewer parts, for built code: the same, as only the parts its
/// value holds count.
pub fn to(c: &Change) -> Change {
    *c
}

/// The changes `v` holding, of the parts they hold, those set in `held` alone, for built code whose
/// reader takes fewer: nothing copied.
pub fn narrow(v: &mr_core::Value, held: PartBits) -> mr_core::Value {
    let v = v.downcast_ref::<Value>().expect("mesh changes");
    Box::new(Value { changes: v.changes.clone(), held: v.held & held })
}

/// The port of the changes whose triangles hold the parts set in `held` ([`mr_core::Parts::variant`]).
fn variant(held: PartBits) -> Port {
    let (fields, types) = FORMS[held as usize];
    let port = Port::of::<Value>("")
        .code("scalar", concat!(module_path!(), "::{narrow, to}"))
        .stored(Stored { types, fields, held, may_lack: Full::BITS, checks: Some(&[DataCheck::FINITE, PIECES]), ..Stored::new(fields.len(), upload, download) })
        // Each change stands alone, saying nothing of another.
        .splits_as_stored(Across::Anywhere)
        .category(Category::new(
            "mesh changes",
            "This run's changes to the world's meshes, each one triangle or one placement of a copy by its number, there from now on or gone.",
        ))
        .parts(Parts { parts: PARTS, variant: mr_core::variant(variant), stated: &[], members: false, input_knobs: &[] });
    super::stated(port, Some(JOINS[held as usize]))
}

/// A port carrying mesh changes (as declared: holding no part). What its receivers say back is a
/// [`world_state`](super::world_state).
pub fn port(role: impl Role) -> Port {
    Port { name: role.name(), ..variant(0) }.generators(&["picked_meshes", "random_meshes"])
}

/// The mesh and the placements a world stating `W` of its own gives, as changes; asked of one stating
/// a mesh.
pub fn feed<W: super::Own>(values: &[f64]) -> crate::Feed {
    let triangles = W::TRIANGLES.expect("a world stating a mesh");
    pieces::changes(triangles(values), W::INSTANCES(values))
}

/// One copy of the mesh, where it is, each value.
pub fn in_place(_: &[f64]) -> crate::Feed {
    let mut words = vec![];
    Instance::IDENTITY.write(&mut words);
    Box::new(move || words.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mr_core::Members as _;

    /// Triangle `number` of `material`, its picture `picture`.
    fn triangle(number: u32, material: u16, picture: u32) -> Change {
        let corners = [[0.5, 1.0, 1.5], [2.0, 2.5, 3.0], [3.5, 4.0, 4.5]];
        let parts = Full::NONE.with::<Coordinates>(|| triangles::Cornered { picture, at: [[0.25, 0.5]; 3] });
        Change::Triangle(number, Some(Triangle { corners, material, parts }))
    }

    fn copy(number: u32, x: f32) -> Change {
        let mut by = Instance::IDENTITY;
        by.m[0][3] = x;
        Change::Copy(number, Some(by))
    }

    fn words(changes: &[Change], held: PartBits) -> Vec<u32> {
        upload(&(Box::new(Value::of(changes.to_vec(), held)) as mr_core::Value))
    }

    /// Whatever parts are held, the words give the changes back, those gone too.
    #[test]
    fn changes_come_back_from_their_words() {
        let all = [triangle(7, 3, 2), copy(7, 4.5), Change::Triangle(1, None), Change::Copy(0, None)];
        for held in 0..1 << PARTS.len() {
            let stored = words(&all, held);
            assert_eq!(stored.len(), all.len() * if held == 0 { 16 } else { 23 });
            let back = download(&stored, None, held);
            let back = back.downcast_ref::<Value>().expect("mesh changes");
            let plain = Change::Triangle(7, Some(Triangle { parts: Full::NONE, ..match all[0] { Change::Triangle(_, Some(t)) => t, _ => unreachable!() } }));
            assert_eq!(back[0], if held == 0 { plain } else { all[0] });
            assert_eq!(back[1..], all[1..]);
        }
    }

    /// Joined, of each piece the last change stands, a triangle and a copy of one number two pieces;
    /// and what lies between two values joined to the first makes the second.
    #[test]
    fn changes_join_and_come_apart() {
        for (held, join) in JOINS.iter().enumerate() {
            let held = held as PartBits;
            let (first, second) = ([triangle(1, 3, 2), copy(1, 2.0), triangle(2, 1, 1)], [Change::Triangle(1, None), copy(2, 1.0), copy(1, 3.0)]);
            let mut one = vec![];
            join(&[&words(&first, held), &words(&second, held)], &mut one);
            assert_eq!(one, words(&[second[0], second[2], first[2], second[1]], held), "held {held}");
        }
        let (from, to) = (words(&[triangle(1, 3, 0), copy(1, 2.0), triangle(2, 1, 0)], 0), words(&[triangle(1, 3, 0), copy(1, 4.0), copy(5, 0.0)], 0));
        assert_eq!(apart(&from, &to), words(&[Change::Triangle(2, None), copy(1, 4.0), copy(5, 0.0)], 0));
        assert!(apart(&to, &to).is_empty());
    }

    /// What no mesh may say is said, by the piece.
    #[test]
    fn a_broken_change_is_said() {
        let said = |change: &dyn Fn(&mut Vec<u32>)| {
            let mut stored = words(&[triangle(4, 3, 0), copy(4, 1.0)], 0);
            change(&mut stored);
            let mr_core::DataTest::Alone(test) = PIECES.test else { unreachable!() };
            test(&port(mr_core::PortRole::UNNAMED).stored.expect("stored"), &stored)
        };
        assert_eq!(said(&|_| {}), None);
        assert!(said(&|w| w.extend_from_within(..WORDS)).is_some_and(|s| s == "triangle 4 is set twice"));
        assert!(said(&|w| w[MATERIAL] = 70000).is_some_and(|s| s.contains("triangle 4 is of material 70000")));
        assert!(said(&|w| w[WORDS] = 2).is_some_and(|s| s.contains("change 1 is of kind 2")));
    }
}
