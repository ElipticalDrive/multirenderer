//! What it is held against: half of each channel, as a quotient.

pub fn node() -> mr_core::Node {
    super::super::shared::by_channel(|c| c / 2.0)
}
