//! What a node of this type must pass: what every node must, each file it states being lent: a few
//! cells, one of them alone.
use std::sync::Arc;

use mr_core::{Host, Knobs, Way};

use crate::nodes::{Tested, against_reference, generator, known_answers, truth};
use mr_parts::edges::the_world::volume::{Change, Runs};

pub fn test(of: &Tested, name: &str) {
    let slab = (0..5).flat_map(|x| (0..9).map(move |z| ([x, 0, z], 1)));
    let cells = slab.chain([([-3, 7, 2], 2)]).map(Change::from).collect();
    let bytes = Runs::write(&Arc::new(cells), &Knobs { values: Runs::KNOBS.iter().map(|k| (k.name, k.default_value())).collect(), ..Knobs::default() });
    let mut lib = of.lib.clone();
    lib.lend(Host::new(move |_| Some(Arc::new(bytes.clone()))));
    let of = &Tested::new(lib);
    known_answers::test(of, name);
    truth::test(of, name);
    generator::test(of, name);
    against_reference::test(of, name);
}
