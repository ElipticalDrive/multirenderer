//! How the members of a list input are named, `PORT.K`: what a list is stands in [`crate::lists`].
use std::ops::Range;

use crate::Port;

/// The list and the number `port` names a member of, where it is named as one (`PORT.K`).
pub fn member(port: &str) -> Option<(&str, usize)> {
    let (list, number) = port.rsplit_once('.')?;
    let k: usize = number.parse().ok()?;
    (k.to_string() == number).then_some((list, k))
}

/// The inputs among `inputs` that are members of the list `list`, as [`crate::lists::with`] put them.
pub(crate) fn members(inputs: &[Port], list: &str) -> Range<usize> {
    let of = |p: &Port| member(p.name).is_some_and(|m| m.0 == list);
    let first = inputs.iter().position(of).unwrap_or(0);
    first..first + inputs.iter().filter(|p| of(p)).count()
}

/// The numbers of the members of the list `list` among `inputs`, in order.
pub fn numbers(inputs: &[Port], list: &str) -> Vec<usize> {
    inputs[members(inputs, list)].iter().filter_map(|p| Some(member(p.name)?.1)).collect()
}
