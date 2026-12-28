//! What the known answers of face sets share.
use super::{Face, Value, tie_key};
use mr_core::known::Expect;

/// The set expected, in any order, each face once.
pub fn answers(mut want: Vec<Face>) -> Expect {
    want.sort_by_key(tie_key);
    Expect::asked(move |set: &Value| {
        let mut got = set.to_vec();
        got.sort_by_key(tie_key);
        if got == want { vec![] } else { vec![format!("{got:?}, expected {want:?}")] }
    })
}
