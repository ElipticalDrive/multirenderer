//! What it is held against: half of each channel, as a quotient.
mod known;

pub fn component() -> mr_core::Component {
    mr_core::Component {
        known: mr_core::known_maker(known::answers),
        ..super::super::shared::by_channel("halved", |c| c / 2.0)
    }
}
