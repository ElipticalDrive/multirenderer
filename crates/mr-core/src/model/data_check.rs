//! Whether a value is well formed: checks an edge type states once with its stored form, and what
//! each reader does where one finds something.
//!
//! What enters a pipeline at an input node was made outside it and is not trusted. The type says
//! what is wrong with a value ([`Stored::checks`](field@Stored::checks)), its readers whether they
//! go on without what is wrong ([`Port::goes_on`]: a warning) or not (an error, what holds where a
//! reader says nothing: it has not said what it would do), or need no such look at all
//! ([`Port::leaves_out`], with why): a check every reader leaves out is not computed. A type may
//! state a check it does not count as well-formedness, such as that a list holds anything: only a
//! reader naming it asks it. The pipeline asks them as a value enters
//! ([`crate::CompiledPipeline::set_input`]) or arrives from another machine ([`crate::far`]), not
//! as it is read; what one node makes for another in one machine is asked nothing.
//!
//! What the values of two members of one type ([`Parts::members`]) lack of each other, where no
//! node need read both, is a check of the type holding them ([`Meets`], [`Port::meets`]): asked
//! once where a pipeline's input nodes hold both, and always a warning, as no reader sees both.
use super::*;

/// A check of the values of one type, stated by the edge type.
#[derive(Clone, Copy, Debug)]
pub struct DataCheck {
    /// Its name, one of its type's.
    pub name: &'static str,
    /// The carried type it is of; `None`: of any, by what its stored form states.
    pub ty: Option<fn() -> TypeId>,
    /// What finds what is wrong.
    pub test: DataTest,
}

/// What a [`DataCheck`] looks at: says what is wrong and where, `None` where nothing is.
#[derive(Clone, Copy, Debug)]
pub enum DataTest {
    /// A value in its stored form (the form, its words).
    Alone(fn(&Stored, &[u32]) -> Option<String>),
    /// A value and the one of this other type the same node reads, both in their stored forms:
    /// for a type whose items name what another holds. Not asked of a node reading none.
    Beside(fn() -> TypeId, fn(&[u32], &[u32]) -> Option<String>),
}

/// A check of two members' values where they meet, stated by the type holding both. Of changes the
/// first is what came of them, as it enters.
#[derive(Clone, Copy, Debug)]
pub struct Meets {
    /// The types of the two members as declared: the one naming what the other is to hold, then
    /// that other.
    pub of: [fn() -> TypeId; 2],
    /// Says what the first names and the second lacks, `None` where nothing.
    pub test: MeetsTest,
    /// What the pipeline goes on with in place of it (a phrase, as in [`Port::goes_on`]).
    pub goes_on: &'static str,
}

/// What a [`Meets`] looks at: the two values, each its stored form and its words.
pub type MeetsTest = fn((&Stored, &[u32]), (&Stored, &[u32])) -> Option<String>;

impl Meets {
    /// The check `test` of a value of type `A` naming what one of type `B` holds.
    pub const fn of<A: 'static, B: 'static>(test: MeetsTest, goes_on: &'static str) -> Meets {
        Meets { of: [TypeId::of::<A>, TypeId::of::<B>], test, goes_on }
    }
}

/// What a reader does where a check finds something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnBroken {
    /// It goes on, with what is said here in place of what is wrong: a warning.
    GoesOn(&'static str),
    /// It cannot: an error.
    Stops,
    /// The check is not asked for it, for the reason said here.
    LeftOut(&'static str),
}

impl DataCheck {
    /// Every number the stored form's fields state as a float ([`Stored::fields`]) is finite.
    pub const FINITE: DataCheck = DataCheck { name: "finite", ty: None, test: DataTest::Alone(not_finite) };

    /// The check `name` of the carried type `T`, looking at a value alone.
    pub const fn of<T: 'static>(name: &'static str, test: fn(&Stored, &[u32]) -> Option<String>) -> DataCheck {
        DataCheck { name, ty: Some(TypeId::of::<T>), test: DataTest::Alone(test) }
    }

    /// The check `name` of the carried type `T`, looking at a value beside one of type `B`.
    pub const fn beside<T: 'static, B: 'static>(name: &'static str, test: fn(&[u32], &[u32]) -> Option<String>) -> DataCheck {
        DataCheck { name, ty: Some(TypeId::of::<T>), test: DataTest::Beside(TypeId::of::<B>, test) }
    }

    /// Whether it is one of the values of type `ty`.
    pub(crate) fn is_of(&self, ty: TypeId) -> bool {
        self.ty.is_none_or(|of| of() == ty)
    }
}

/// The same check of the same type.
impl PartialEq for DataCheck {
    fn eq(&self, o: &DataCheck) -> bool {
        self.name == o.name && self.ty.map(|t| t()) == o.ty.map(|t| t())
    }
}

fn not_finite(form: &Stored, words: &[u32]) -> Option<String> {
    let floats: Vec<&Field> = form.fields.iter().filter(|f| f.number == Number::F32).collect();
    if floats.is_empty() {
        return None;
    }
    words.chunks_exact(form.words).enumerate().find_map(|(k, item)| {
        let wrong = floats.iter().map(|f| (f.name, f32::from_bits(item[f.word]))).find(|(_, x)| !x.is_finite())?;
        Some(format!("`{}` of item {k} is {}", wrong.0, wrong.1))
    })
}

impl Port {
    /// An input whose node goes on where `check` finds something, with `with` in place of what is
    /// wrong (a phrase: "none of them"), as a warning says.
    pub fn goes_on(self, check: DataCheck, with: &'static str) -> Port {
        self.on_broken(check, OnBroken::GoesOn(with))
    }

    /// An input whose node cannot go on where `check` finds something: said only of a check its
    /// type does not count as well-formedness, any other being so where nothing is said.
    pub fn stops_at(self, check: DataCheck) -> Port {
        self.on_broken(check, OnBroken::Stops)
    }

    /// An input whose node needs no look at `check`, `why` saying in words what makes it so: where
    /// every reader of a value says this, the check is not computed.
    pub fn leaves_out(self, check: DataCheck, why: &'static str) -> Port {
        assert!(!why.trim().is_empty(), "input `{}` leaves out the check `{}` and does not say why", self.name, check.name);
        self.on_broken(check, OnBroken::LeftOut(why))
    }

    fn on_broken(mut self, check: DataCheck, does: OnBroken) -> Port {
        self.on_broken.retain(|(c, _)| *c != check);
        self.on_broken.push((check, does));
        self
    }

    /// The checks a value entering at this input is asked, each with what its node does where it
    /// finds something: its type's, then those the node alone names, none it leaves out.
    pub(crate) fn data_checks(&self) -> Vec<(DataCheck, OnBroken)> {
        let own = self.stored.and_then(|s| s.checks).unwrap_or_default();
        let said = |c: &DataCheck| self.on_broken.iter().find(|(d, _)| d == c).map_or(OnBroken::Stops, |d| d.1);
        let more = self.on_broken.iter().filter(|(c, _)| c.is_of(self.ty) && !own.contains(c));
        let all = own.iter().map(|c| (*c, said(c))).chain(more.copied());
        all.filter(|(_, does)| !matches!(does, OnBroken::LeftOut(_))).collect()
    }
}
