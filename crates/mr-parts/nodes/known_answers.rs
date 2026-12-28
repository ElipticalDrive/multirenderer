//! A node passes the known answers it gives, worked by hand ([`mr_core::known`]); a reference gives
//! two at least, the rule every check applies ([`trust_reference`]): one with fewer is untrusted,
//! a failure of the library.
use mr_core::Meaning;
use mr_core::known::{trust, trust_reference};
use mr_core::meta::meaning;

use crate::nodes::Tested;

pub fn test(of: &Tested, name: &str) {
    let (c, known) = (of.node(name), of.lib.known(name));
    let passed = match meaning(&of.lib, &c) {
        Some(Meaning::Reference) => trust_reference(&c, &known),
        _ if known().is_empty() => return println!("{name}: gives no known answers"),
        _ => trust(&c, &known),
    };
    let n = passed.unwrap_or_else(|e| panic!("{name} is untrusted: {e}"));
    println!("{name}: {n} known answers passed");
}
