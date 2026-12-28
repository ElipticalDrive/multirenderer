//! Boxes of cells and a request for them ([`Asked`]): which of a box's cells are given, and where
//! those not given lie. The same of whoever gives cells: a storage, and the source giving a world's
//! changes in parts.

/// A box of cells: its lowest, and the cell past its highest on each axis.
pub type Cuboid = ([i32; 3], [i32; 3]);

/// What a storage is asked for: it gives the cells of what is wanted and is not held yet, and this
/// run's changes to all that is wanted or held; so it need know nothing of who asks, nor of what it
/// gave before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub wanted: Vec<Cuboid>,
    /// Those of them given before and held no more: given whole, whatever the unit.
    pub again: Vec<Cuboid>,
    /// Given before.
    pub held: Vec<Cuboid>,
    /// What the asker has no need of.
    pub let_go: Vec<Cuboid>,
    /// Where the asker may hold cells from before: those cleared there are given.
    pub may_hold: Vec<Cuboid>,
    /// The side of the aligned cubes it is asked for by: a box wanted is given only where its cells
    /// lie in one of them, but one given again. None: every box is given whole.
    pub unit: Option<i32>,
}

/// Whether `cell` lies in the box `of`.
pub(crate) fn is_in(cell: [i32; 3], of: &Cuboid) -> bool {
    (0..3).all(|a| (of.0[a]..of.1[a]).contains(&cell[a]))
}

/// Whether the boxes `a` and `b` have a cell in common.
pub(crate) fn meet(a: &Cuboid, b: &Cuboid) -> bool {
    (0..3).all(|k| a.0[k].max(b.0[k]) < a.1[k].min(b.1[k]))
}

/// All there is.
const ALL: Cuboid = ([i32::MIN; 3], [i32::MAX; 3]);

/// The aligned cube of `side` cells a side `cell` lies in, z first.
pub(crate) fn cube([x, y, z]: [i32; 3], side: i32) -> [i32; 3] {
    [z, y, x].map(|v| v.div_euclid(side))
}

/// Whether the box `of` lies in one of `all`.
pub(crate) fn covered<'a>(of: Cuboid, all: impl IntoIterator<Item = &'a Cuboid>) -> bool {
    all.into_iter().any(|b| (0..3).all(|a| b.0[a] <= of.0[a] && of.1[a] <= b.1[a]))
}

impl Asked {
    /// Every cell there is wanted, none held.
    pub fn everything() -> Asked {
        Asked { wanted: vec![ALL], ..Asked::default() }
    }

    /// The value of `held` in a run taking in `changes`, `held` giving the cells of a box and `left`
    /// what is not given ([`Asked::left`]): box by box as wanted, the cells of each by (z, y, x), one
    /// of several boxes with the first; then of the changes, in their order, those to what is held or
    /// wanted, but what the cells given say already, and those clearing a cell that may be held.
    pub fn given(&self, left: &[Option<Cuboid>], held: impl Fn(Cuboid) -> Vec<([i32; 3], u16)>, changes: impl Iterator<Item = ([i32; 3], u16)>) -> Vec<([i32; 3], u16)> {
        let holds = |all: &[Cuboid], cell| all.iter().any(|b| is_in(cell, b));
        let of = |is_left: bool| self.wanted.iter().zip(left).filter(move |w| w.1.is_some() == is_left).map(|w| *w.0).collect::<Vec<_>>();
        let (whole, not) = (of(false), of(true));
        let mut given = vec![];
        for (k, &b) in whole.iter().enumerate() {
            let mut cells = held(b);
            cells.retain(|c| !holds(&self.held, c.0) && !holds(&whole[..k], c.0));
            cells.sort_unstable_by_key(|&([x, y, z], _)| [z, y, x]);
            given.extend(cells);
        }
        given.extend(changes.filter(|&(cell, material)| match holds(&whole, cell) {
            _ if holds(&self.held, cell) => true,
            true => material == 0,
            false => holds(&not, cell) || material == 0 && holds(&self.may_hold, cell),
        }));
        given
    }

    /// Where the cells of the box `of` not held yet lie in more than one cube of the unit, the first of
    /// these: such a box, wanted, is not given. `first` finds the first cube of a box with a cell no
    /// passed box holds (as a storage's `Layout::first` does).
    pub fn lies(&self, of: Cuboid, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Option<Cuboid> {
        self.unit.filter(|_| !self.again.contains(&of))?;
        let one = first(of, &|b| covered(b, &self.held))?;
        first(of, &|b| covered(b, self.held.iter().chain([&one]))).map(|_| one)
    }

    /// Of each box wanted that is not given, where its first cells lie ([`Asked::lies`]).
    pub fn left(&self, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Vec<Option<Cuboid>> {
        self.wanted.iter().map(|&b| self.lies(b, &first)).collect()
    }

    /// Where the first cells lie that nothing is said of, `first` as [`Asked::left`] takes it; none
    /// where nothing is wanted.
    pub fn next(&self, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Option<Cuboid> {
        let named = |of| covered(of, self.wanted.iter().chain(&self.held).chain(&self.let_go));
        (!self.wanted.is_empty()).then(|| first(ALL, &named)).flatten()
    }

    /// The side of the cubes cells are named by: the unit, one cell where none is stated.
    pub fn side(&self) -> i32 {
        self.unit.unwrap_or(1)
    }

    /// The aligned cube of `cell` ([`Asked::side`]), z first: they are gone through in this order.
    pub fn cube(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        cube([x, y, z], self.side())
    }

    /// The cells of the cube `cube`.
    pub fn cells([z, y, x]: [i32; 3], side: i32) -> Cuboid {
        let whole = |v: i64| v.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        let at = |more: i64| [x, y, z].map(|v| whole((i64::from(v) + more) * i64::from(side)));
        (at(0), at(1))
    }
}
