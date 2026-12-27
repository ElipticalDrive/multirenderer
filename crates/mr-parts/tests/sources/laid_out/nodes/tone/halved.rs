//! A tone of the program's own: half of each channel, as a product.
pub fn component() -> mr_core::Component {
    super::shared::by_channel("halved", |c| c * 0.5)
}
