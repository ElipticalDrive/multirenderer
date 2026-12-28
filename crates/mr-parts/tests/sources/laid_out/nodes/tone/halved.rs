//! A tone of the pipeline's own: half of each channel, as a product.
pub fn node() -> mr_core::Node {
    super::shared::by_channel(|c| c * 0.5)
}
