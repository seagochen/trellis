//! Where a value falls on a display range, the rules a [`Shading`](crate::Shading) colours by:
//!
//! - `NaN` is invalid and takes the invalid colour;
//! - an infinity is valid but lies past any range: `+∞` over it, `-∞` under it, an empty range
//!   included;
//! - an empty range (`low == high`) or an unbounded one puts every finite value at its low
//!   end (0).

/// Where a value falls on a resolved range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// `NaN`: no value at all.
    Invalid,
    /// Below the range's low end (`-∞` always).
    Under,
    /// Above the range's high end (`+∞` always).
    Over,
    /// On the range: 0 at its low end, 1 at its high end.
    At(f64),
}

/// Where `value` falls on `range`: invalid when `NaN`, under or over past its ends (an
/// infinity always is, an empty range included), else its position 0..=1 (0 for any finite
/// value on an empty or unbounded range).
pub fn place(value: f64, range: (f64, f64)) -> Place {
    let t = position(value, range);
    if t.is_nan() {
        Place::Invalid
    } else if t < 0.0 {
        Place::Under
    } else if t > 1.0 {
        Place::Over
    } else {
        Place::At(t)
    }
}

/// Where `value` lies on `(low, high)`: 0 at `low`, 1 at `high`, below 0 or above 1 outside it;
/// an infinity lies past any range (it is returned as is), `NaN` stays `NaN`, and any finite
/// value on an empty or unbounded range is at 0.
pub fn position(value: f64, (low, high): (f64, f64)) -> f64 {
    if value.is_infinite() || value.is_nan() {
        return value;
    }
    if !low.is_finite() || !high.is_finite() || high <= low {
        return 0.0;
    }
    share_of(value, (low, high))
}

/// How far `value` is from `low` towards `high`, in the range's widths: 0 at `low`, 1 at
/// `high`. A range wider than the largest `f64` (whose width overflows, such as `-MAX` to
/// `MAX`), or a value as far from it, is worked out on halves, so finite numbers give a
/// finite share (unless the share itself is past the largest `f64`, a value far off a range
/// narrower than a subnormal step). The one rule of a value's place on a range, on a colour
/// map or on a chart's screen; [`position`] adds the rules for invalid values, infinities and
/// empty ranges.
pub fn share_of(value: f64, (low, high): (f64, f64)) -> f64 {
    let (width, from) = (high - low, value - low);
    if width.is_finite() && from.is_finite() {
        from / width
    } else {
        (value / 2.0 - low / 2.0) / (high / 2.0 - low / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One repeated value has an empty range; its infinities are still past it.
    #[test]
    fn an_empty_range_puts_finite_values_at_its_low_end() {
        assert_eq!(place(5.0, (5.0, 5.0)), Place::At(0.0));
        assert_eq!(place(3.0, (1.0, 1.0)), Place::At(0.0));
        assert_eq!(place(f64::INFINITY, (1.0, 1.0)), Place::Over);
        assert_eq!(place(f64::NEG_INFINITY, (1.0, 1.0)), Place::Under);
        assert_eq!(place(f64::INFINITY, (0.0, 0.0)), Place::Over);
        assert_eq!(
            (position(f64::INFINITY, (1.0, 1.0)), position(f64::NEG_INFINITY, (1.0, 1.0))),
            (f64::INFINITY, f64::NEG_INFINITY)
        );
        assert_eq!(position(1.0, (0.0, f64::INFINITY)), 0.0, "an unbounded range");
    }

    #[test]
    fn values_fall_under_on_or_over_a_range() {
        let range = (250.0, 750.0);
        assert_eq!(place(0.0, range), Place::Under);
        assert_eq!(place(500.0, range), Place::At(0.5));
        assert_eq!(place(1000.0, range), Place::Over);
        assert_eq!(place(250.0, range), Place::At(0.0));
        assert_eq!(place(750.0, range), Place::At(1.0));
        assert_eq!(place(f64::NAN, range), Place::Invalid);
        assert_eq!(place(f64::NAN, (0.0, 0.0)), Place::Invalid);
    }

    /// A range as wide as the finite numbers, whose width overflows `f64`, still places its
    /// values.
    #[test]
    fn a_range_wider_than_the_largest_f64_places_its_values() {
        let whole = (-f64::MAX, f64::MAX);
        assert_eq!(position(0.0, whole), 0.5);
        assert_eq!(position(f64::MAX, whole), 1.0);
        assert_eq!(position(-f64::MAX, whole), 0.0);
        assert_eq!(place(f64::MAX / 2.0, whole), Place::At(0.75));
        assert_eq!(share_of(3.0, (1.0, 5.0)), 0.5);
    }

    /// A value as far from a range as the finite numbers go is worked out on halves too.
    #[test]
    fn a_value_far_past_a_range_has_a_finite_share() {
        assert_eq!(share_of(f64::MAX, (-f64::MAX / 2.0, 0.0)), 3.0);
        assert_eq!(share_of(-f64::MAX, (0.0, f64::MAX / 2.0)), -2.0);
        assert_eq!(share_of(-f64::MAX, (f64::MAX / 2.0, f64::MAX)), -3.0);
    }
}
