//! The knobs a filter over a field and its reference both have, written once for both: each knob's
//! name, meaning, range and steps are the same words for the technique and its reference. Its
//! default is no part of it: each knob is a function of the default, which the node having it states.
use mr_core::{KnobDecl, Mode};

/// The knobs of an edge-keeping blur.
pub(crate) mod bilateral {
    use super::*;

    /// The knob `radius`.
    pub(crate) const fn radius(default: f64) -> KnobDecl {
        KnobDecl {
            name: "radius",
            default: Some(default),
            doc: "how far the window reaches from the pixel, 0 to 4 (whole; held to 4, the window its exact sums are sized for); 0 the input given back as it is",
            range: Some((0.0, 4.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }

    /// The knob `falloff`.
    pub(crate) const fn falloff(default: f64) -> KnobDecl {
        KnobDecl {
            name: "falloff",
            default: Some(default),
            doc: "the levels of luma (of 255) over which a neighbour's weight halves, 1 to 255 (whole; held to 1 to 255, the levels of luma there are); from five times it on a neighbour counts nothing",
            range: Some((1.0, 255.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a binomial blur.
pub(crate) mod binomial {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "the share of the blur, 0 to 1 (clamped): 1 the blur alone, between a mix of it and the pixel, 0 the input given back as it is",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a bloom.
pub(crate) mod glow {
    use super::*;

    /// The knob `threshold`.
    pub(crate) const fn threshold(default: f64) -> KnobDecl {
        KnobDecl {
            name: "threshold",
            default: Some(default),
            doc: "the brightness above which a channel blooms",
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a shift of red and blue apart.
pub(crate) mod shift {
    use super::*;

    /// The knob `n`.
    pub(crate) const fn n(default: f64) -> KnobDecl {
        KnobDecl {
            name: "n",
            default: Some(default),
            doc: "how many pixels red is read to the left and blue to the right, 0 to 16 (whole; held to 16, the offsets its window is sized for); 0 the input given back as it is",
            range: Some((0.0, 16.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a blend with the last frame.
pub(crate) mod history {
    use super::*;

    /// The knob `weight`.
    pub(crate) const fn weight(default: f64) -> KnobDecl {
        KnobDecl {
            name: "weight",
            default: Some(default),
            doc: "the new frame's share of the blend (1: no history)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a blur along edges.
pub(crate) mod along_edges {
    use super::*;

    /// The step of the knob `strength`, in which the code counts it ([`mr_core::in_steps`]).
    pub(crate) const STEP: f64 = 1.0 / 16384.0;

    /// The knob `threshold`.
    pub(crate) const fn threshold(default: f64) -> KnobDecl {
        KnobDecl {
            name: "threshold",
            default: Some(default),
            doc: "the edge threshold, 0 and up: a pixel is blurred where the larger of its luma's high-passes along the row and along the column, |west + east - 2 centre| and |north + south - 2 centre|, exceeds this",
            ..KnobDecl::NONE
        }
    }

    /// The knob `reach`.
    pub(crate) const fn reach(default: f64) -> KnobDecl {
        KnobDecl {
            name: "reach",
            default: Some(default),
            doc: "the blur's half length r, 1 or 2 (whole; held to 1 to 2, as a longer blur takes in what lies beyond a short edge's ends): an edge pixel takes the mean of the 2 r + 1 pixels of its row (a horizontal edge) or column (a vertical one) centred on it",
            range: Some((1.0, 2.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "the blur's share of the output, 0 to 1 in steps of 1/16384 (held to 0 to 1, the weights its exact mean is sized for), the pixel the rest (0: unchanged; 1: the blur alone)",
            range: Some((0.0, 1.0)),
            step: STEP,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a blend with the neighbours along an edge.
pub(crate) mod edge_blend {
    use super::*;

    /// The step of the knob `strength`, in which the code counts it ([`mr_core::in_steps`]).
    pub(crate) const STEP: f64 = 1.0 / 8192.0;

    /// The knob `threshold`.
    pub(crate) const fn threshold(default: f64) -> KnobDecl {
        KnobDecl {
            name: "threshold",
            default: Some(default),
            doc: "the edge threshold, 0 and up: a pixel is blended where the larger of its luma gradient's two components, east - west and south - north, is at least this",
            ..KnobDecl::NONE
        }
    }

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "the share the two neighbours along the edge take together, 0 to 1 in steps of 1/8192 (held to 0 to 1, the weights its exact mean is sized for), each half of it (0: unchanged; 1/2: 1/4, 1/2, 1/4)",
            range: Some((0.0, 1.0)),
            step: STEP,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of an outline of edges.
pub(crate) mod outline {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how dark an edge is drawn, 0 to 1: a pixel kept at 1 - strength · min(|gx| + |gy|, 1) of itself (0: unchanged; 1: black where the measure reaches 1)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a grain.
pub(crate) mod grain {
    use super::*;

    /// The step of the knob `strength`, in which the code counts it ([`mr_core::in_steps`]).
    pub(crate) const STEP: f64 = 1.0 / 4096.0;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how far the grain moves a pixel's channels, 0 to 1 in steps of 1/4096 (held to 0 to 1, so each product is exact in f32): each moved by strength times a number from -1/2 to 1/2; 0 the input given back as it is",
            range: Some((0.0, 1.0)),
            step: STEP,
            ..KnobDecl::NONE
        }
    }

    /// The knob `seed`.
    pub(crate) const fn seed(default: f64) -> KnobDecl {
        KnobDecl {
            name: "seed",
            default: Some(default),
            doc: "which grain, 0 to 16777216 (whole; held to 2^24, the seeds an f32 holds exactly): the seed of the hash of each pixel's column and row",
            range: Some((0.0, 16777216.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a smoothing along searched edges.
pub(crate) mod edge_search {
    use super::*;

    /// The knob `contrast`.
    pub(crate) const fn contrast(default: f64) -> KnobDecl {
        KnobDecl {
            name: "contrast",
            default: Some(default),
            doc: "the relative edge threshold, 0 to 1: a pixel is smoothed where its luma range exceeds contrast · (|max| + |min|) (1: none)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }

    /// The knob `floor`.
    pub(crate) const fn floor(default: f64) -> KnobDecl {
        KnobDecl {
            name: "floor",
            default: Some(default),
            doc: "the absolute edge threshold, 0 and up: a pixel is smoothed where its luma range exceeds it too (0: no floor)",
            ..KnobDecl::NONE
        }
    }

    /// The knob `search`.
    pub(crate) const fn search(default: f64) -> KnobDecl {
        KnobDecl {
            name: "search",
            default: Some(default),
            doc: "how many pixels each way the edge's ends are looked for, 0 to 64 (whole; held to 64, the steps its search is sized for; 0: none smoothed)",
            range: Some((0.0, 64.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a mean of the calmest quadrant.
pub(crate) mod quadrants {
    use super::*;

    /// The knob `radius`.
    pub(crate) const fn radius(default: f64) -> KnobDecl {
        KnobDecl {
            name: "radius",
            default: Some(default),
            doc: "how far each quadrant window reaches from the pixel, 0 to 8 (whole; held to 8, the windows its exact means are sized for); 0 the input given back as it is",
            range: Some((0.0, 8.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a median.
pub(crate) mod median {
    use super::*;

    /// The knob `radius`.
    pub(crate) const fn radius(default: f64) -> KnobDecl {
        KnobDecl {
            name: "radius",
            default: Some(default),
            doc: "the window's reach in pixels: 1 (or more) the 3x3 window, 0 (or less than 1) the pixel alone, given back as it is",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a blend along runs of edges.
pub(crate) mod runs {
    use super::*;

    /// The knob `threshold`.
    pub(crate) const fn threshold(default: f64) -> KnobDecl {
        KnobDecl {
            name: "threshold",
            default: Some(default),
            doc: "the edge threshold, 0 and up: two neighbouring pixels lie across an edge where their lumas differ by more than this",
            ..KnobDecl::NONE
        }
    }

    /// The knob `reach`.
    pub(crate) const fn reach(default: f64) -> KnobDecl {
        KnobDecl {
            name: "reach",
            default: Some(default),
            doc: "the search's reach r, 0 to 8 (whole; held to 8, the search its loops are sized for): an edge's run is searched up to r pixels each way; an end not found within r has no shape (0: the input)",
            range: Some((0.0, 8.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }

    /// The knob `blend`.
    pub(crate) const fn blend(default: f64) -> KnobDecl {
        KnobDecl {
            name: "blend",
            default: Some(default),
            doc: "0 (side) mixes a pixel with its neighbour across the side of the largest coverage, 1 (full) with every covered neighbour, each weighted by its coverage",
            modes: &[Mode { value: 0.0, name: "side" }, Mode { value: 1.0, name: "full" }],
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a dilation or erosion.
pub(crate) mod grow {
    use super::*;

    /// The knob `grow`.
    pub(crate) const fn grow(default: f64) -> KnobDecl {
        KnobDecl {
            name: "grow",
            default: Some(default),
            doc: "by its sign: above 0 dilation (each channel the maximum of the 3x3 window), below 0 erosion (the minimum), 0 the input given back as it is",
            range: Some((-1.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of square blocks.
pub(crate) mod blocks {
    use super::*;

    /// The knob `n`.
    pub(crate) const fn n(default: f64) -> KnobDecl {
        KnobDecl {
            name: "n",
            default: Some(default),
            doc: "the side of the square blocks in pixels, 1 to 64 (whole; held to 1 to 64: no block is empty, and 64 the largest): each pixel takes its block's top left pixel; 1 the input given back as it is",
            range: Some((1.0, 64.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of levels kept.
pub(crate) mod levels {
    use super::*;

    /// The knob `levels`.
    pub(crate) const fn levels(default: f64) -> KnobDecl {
        KnobDecl {
            name: "levels",
            default: Some(default),
            doc: "how many levels each channel keeps, evenly spaced from 0 to 1, 2 to 256 (whole; held to 2 to 256: one level divides by 0, 256 the input); 256 the input given back as it is",
            range: Some((2.0, 256.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of an emboss.
pub(crate) mod relief {
    use super::*;

    /// The step of the knob `strength`, in which the code counts it ([`mr_core::in_steps`]).
    pub(crate) const STEP: f64 = 1.0 / 256.0;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "the weight of the difference of the two neighbours, 0 to 4 in steps of 1/256 (held to 0 to 4, the weights its exact sums are sized for): 1 the difference itself, 0 the grey alone",
            range: Some((0.0, 4.0)),
            step: STEP,
            ..KnobDecl::NONE
        }
    }

    /// The knob `direction`.
    pub(crate) const fn direction(default: f64) -> KnobDecl {
        KnobDecl {
            name: "direction",
            default: Some(default),
            doc: "the neighbour taken less the one opposite, in eighth turns clockwise from the upper left, 0 to 7 (whole; held to 7, the last of the eight directions): 0 upper left less lower right, 2 upper right, 4 lower right, 6 lower left",
            range: Some((0.0, 7.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a sharpening.
pub(crate) mod sharpening {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how far a pixel is pushed from its neighbours' mean, 0 to 4, before it is held within its cross's range (0: unchanged)",
            range: Some((0.0, 4.0)),
            ..KnobDecl::NONE
        }
    }

    /// The knob `adapt`.
    pub(crate) const fn adapt(default: f64) -> KnobDecl {
        KnobDecl {
            name: "adapt",
            default: Some(default),
            doc: "how much the push fades with the cross's contrast (max - min) / (|max| + |min|), 0 to 1: weighed by 1 - adapt · contrast (0: the same everywhere; 1: none at a contrast of 1, a cross reaching 0)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a tone curve to a white point.
pub(crate) mod white {
    use super::*;

    /// The knob `white`.
    pub(crate) const fn white(default: f64) -> KnobDecl {
        KnobDecl {
            name: "white",
            default: Some(default),
            doc: "the brightness the curve maps to 1",
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of darkened corners.
pub(crate) mod corners {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how dark the corners become (1: black)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a ripple moving pixels along.
pub(crate) mod ripple {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "the largest offset in pixels, at the ripple's crests, 0 to 32 (whole; held to 32, the offsets its window is sized for); 0 the input given back as it is",
            range: Some((0.0, 32.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }

    /// The knob `scale`.
    pub(crate) const fn scale(default: f64) -> KnobDecl {
        KnobDecl {
            name: "scale",
            default: Some(default),
            doc: "the ripple's period in pixels, 2 to 1024 (whole; held to 2 to 1024: a period of 1 has no crest)",
            range: Some((2.0, 1024.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }

    /// The knob `phase`.
    pub(crate) const fn phase(default: f64) -> KnobDecl {
        KnobDecl {
            name: "phase",
            default: Some(default),
            doc: "how many pixels the ripple is moved along, in steps of 1 (held to 2^20 either way, the offsets its whole arithmetic is sized for); fed by a node, it animates the ripple",
            range: Some((-1048576.0, 1048576.0)),
            step: 1.0,
            ..KnobDecl::NONE
        }
    }
}
