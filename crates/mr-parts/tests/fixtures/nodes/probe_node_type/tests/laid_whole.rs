//! A procedure the tests of the build find; it judges nothing.
use crate::nodes::{Tested, laid_everywhere};

pub fn test(of: &Tested, name: &str) {
    laid_everywhere::test(of, name);
}
