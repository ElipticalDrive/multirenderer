//! The part of a ray a query is asked on ([`Reach`]).

/// From where along a ray and up to where what it meets counts, `0 <= from <= to`, in units of its
/// direction from its origin, as every distance is that is answered. What is met at exactly either
/// end counts. A ray is asked from `from` as from its origin at `from` 0: a thing it is within there
/// is met at `from`, by no face; one it left before is not met, one it leaves at exactly `from` is
/// touched there as one left at the origin is. Which side of a face `from` lies on is told by the
/// distance the face is met at along the ray, never by the point there: that point, rounded, lies
/// beside the ray, and past an edge another thing is met from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub from: f32,
    pub to: f32,
}

impl Reach {
    /// From the ray's origin up to `to`.
    #[inline]
    pub const fn to(to: f32) -> Reach {
        Reach { from: 0.0, to }
    }

    /// The same up to `to` where that is nearer.
    #[inline]
    pub fn up_to(self, to: f32) -> Reach {
        Reach { to: self.to.min(to), ..self }
    }

    /// Whether what is met at `t` counts.
    #[inline]
    pub fn holds(self, t: f32) -> bool {
        self.from <= t && t <= self.to
    }

    /// Whether there is any of it: a ray asked from past where it ends meets nothing.
    #[inline]
    pub fn some(self) -> bool {
        self.from <= self.to
    }

    /// A little farther both ways, for a search of boxes whose distances round, so that an item met at
    /// exactly an end is not passed by; what is met there is held to the reach itself (WGSL:
    /// `ray_query_short(tmin)`, `ray_query_past(tmax)`).
    #[inline]
    pub fn widened(self) -> Reach {
        const SLACK: f32 = 1.0 / 65536.0;
        Reach { from: self.from * (1.0 - SLACK), to: self.to * (1.0 + SLACK) + f32::MIN_POSITIVE }
    }
}

impl From<f32> for Reach {
    fn from(to: f32) -> Reach {
        Reach::to(to)
    }
}
