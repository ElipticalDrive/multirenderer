//! What the known answers of maps per pixel over a field share.
use std::any::Any;
use std::sync::Arc;

use super::{Field, Value};
use mr_core::known::{Expect, KnownRun, Known, given};

/// A known answer of a map: with `grid` the value of input 1, the values `input` give `want`,
/// each given as anything that converts into the field's element (`case::<A, B, _>`).
pub fn case<A: Any + Send + Sync, B: Any + Send + Sync, G: Any + Send + Sync>(
    name: &'static str, grid: G, input: Vec<impl Into<A>>, want: Vec<impl Into<B>>,
) -> Known {
    let input: Value<A> = Arc::new(Field { values: input.into_iter().map(Into::into).collect() });
    let want: Value<B> = Arc::new(Field { values: want.into_iter().map(Into::into).collect() });
    Known { name, at: vec![], runs: vec![KnownRun { inputs: vec![given(input), given(grid)], expect: vec![Some(Expect::stored(want))] }] }
}
