//! What a contract gives of each value probed: whether it keeps its edge type's promises.
use crate::{ApiType, Difference, Element};

/// The element of a contract's output (a source type's reference,
/// [`crate::Meaning::Reference`]): one value probed, 0 where it keeps
/// its edge type's contract, else the code of the breach, which the edge type's test states.
/// Its measure has one kind, a breach, whatever the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breach(pub u32);

impl Breach {
    fn differ(a: &Breach, b: &Breach) -> Vec<Difference> {
        if a == b { vec![] } else { vec![Difference { kind: "breach", steps: None }] }
    }
}

impl Element for Breach {
    const WORDS: usize = 1;
    const TYPES: &'static [ApiType] = &[];
    /// An unsigned 32-bit integer, which every API holding words has.
    const SHARED: Option<&'static str> = Some("u32");
    const CATEGORY: crate::Category = crate::Category::new(
        "breaches",
        "Codes of the ways a value breaks its type's contract, none where it keeps it.",
    );
    const FIELDS: &'static [crate::Field] = &[crate::Field { name: "breach", word: 0, number: crate::Number::U32 }];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        out.push(self.0);
    }
    #[inline]
    fn read(words: &[u32]) -> Breach {
        Breach(words[0])
    }
    const MEASURE: Option<fn(&Self, &Self) -> Vec<Difference>> = Some(Breach::differ);
}
