//! What the techniques that are a map per pixel over a field share (tone curves, dithers), in WGSL: a
//! colour mapped channel by channel ([`channels!`]).

/// The WGSL of a colour map channel by channel: `fn $self.NAME(px, screen, c: Rgb) -> Rgb` of
/// `$self.channel(c)` per channel, `channel` the map's own (reading its knobs as it needs), the
/// colour (the system puts it in its form).
macro_rules! channels {
    ($name:literal) => {
        concat!(
            "fn $self.", $name, "(px: vec2<u32>, screen: vec2<u32>, c: Rgb) -> Rgb {\n",
            "    return Rgb($self.channel(c.x), $self.channel(c.y), $self.channel(c.z));\n",
            "}\n"
        )
    };
}
pub(crate) use channels;

/// The WGSL of `fn $self.quotient(k: i32, n: i32) -> f32`: k / n rounded correctly to the
/// nearest f32, for whole numbers 0 <= k <= n, 1 <= n <= 255: what `k as f32 / n as f32` gives
/// in Rust. WGSL's own division may be 2.5 units in the last place off; so of the seven floats
/// around it the one whose residual k - n q is least is taken, the residual computed exactly:
/// q split into its upper 12 significant bits and the rest, each times n exact in 20 bits, k
/// less the first exact (they are within 2^-11 of each other) and the residual itself a few
/// units of q's last place (exact once more, fused or not). k / n is never halfway between two
/// floats (a quotient of such small whole numbers is either a float or no dyadic number), so
/// the least residual is unique.
macro_rules! quotient_wgsl {
    () => {
        "fn $self.quotient(k: i32, n: i32) -> f32 {
    if k == 0 {
        return 0.0;
    }
    let kf = f32(k);
    let nf = f32(n);
    let q0 = bitcast<i32>(kf / nf);
    var best = 0.0;
    var least = 3.0e38;
    for (var d = -3; d <= 3; d++) {
        let q = bitcast<f32>(q0 + d);
        let upper = bitcast<f32>(bitcast<u32>(q) & 0xfffff000u);
        let r = abs((kf - nf * upper) - nf * (q - upper));
        if r < least {
            least = r;
            best = q;
        }
    }
    return best;
}
"
    };
}
pub(crate) use quotient_wgsl;
