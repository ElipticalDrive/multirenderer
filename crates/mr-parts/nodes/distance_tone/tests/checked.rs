//! What a node of this type must pass: what every node must.
use crate::nodes::{Tested, against_reference, generator, known_answers, truth};

pub fn test(of: &Tested, name: &str) {
    known_answers::test(of, name);
    truth::test(of, name);
    generator::test(of, name);
    against_reference::test(of, name);
}
