//! What the known answers of volumes share.
use super::Value;
use mr_core::known::Expect;

/// Cells asked with the material expected of each; the bounds must hold
/// every non-empty one (they may be larger).
pub fn answers(asked: Vec<([i32; 3], u16)>) -> Expect {
    Expect::asked(move |v: &Value| {
        let (lo, hi) = v.bounds();
        let mut differ = vec![];
        for &(cell, want) in &asked {
            let got = v.material(cell);
            if got != want {
                differ.push(format!("cell {cell:?}: material {got}, expected {want}"));
            }
            if want != 0 && !(0..3).all(|a| lo[a] <= cell[a] && cell[a] < hi[a]) {
                differ.push(format!("cell {cell:?} outside the bounds {lo:?}..{hi:?}"));
            }
        }
        differ
    })
}
