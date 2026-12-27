//! A node of a directory of its own.
use super::shared::giving;

pub fn component() -> mr_core::Component {
    giving("laid_two", 7)
}
