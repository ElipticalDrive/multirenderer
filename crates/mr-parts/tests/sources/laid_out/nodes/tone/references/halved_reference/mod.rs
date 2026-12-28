//! What it is held against: half of each channel, as a quotient.
mod known;

pub fn node() -> mr_core::Node {
    mr_core::Node {
        known: mr_core::known_maker(known::answers),
        ..super::super::shared::by_channel("halved", |c| c / 2.0)
    }
}
