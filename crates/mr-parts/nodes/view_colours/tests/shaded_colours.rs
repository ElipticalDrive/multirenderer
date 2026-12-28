use super::shaded;

/// Most values carry bits below the grid of 2^-22 random_colours lies on, and all lie in
/// [0, 4).
#[test]
fn values_carry_low_bits() {
    let values: Vec<f32> = (0..3000).map(|i| shaded(0x5eed, i / 3, i % 3)).collect();
    assert!(values.iter().all(|v| (0.0..4.0).contains(v)));
    let off = values.iter().filter(|v| (**v * (1u32 << 22) as f32).fract() != 0.0).count();
    assert!(off > values.len() / 2, "{off} of {} off the grid", values.len());
}
