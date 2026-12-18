//! Where numbers fall on a display range, for showing numeric images (depth maps, thermal
//! frames, float rasters) and heatmaps through a colour map ([`crate::colormap`]):
//!
//! - [`Range`]: the values mapped onto the colour map's 0..=1, the valid values' least and
//!   greatest ([`Range::Auto`]), two percentiles of them ([`Range::Percentile`]) or two given
//!   numbers ([`Range::Manual`]), resolved over the values by [`Range::resolve`];
//! - [`place`]: where a value falls on a resolved range: invalid (`NaN`), under, over, or a
//!   position 0..=1;
//! - [`ValueHistogram`]: how many valid values fall in each of a fixed number of equal bins from
//!   their least to their greatest, to see where the information is before setting a range
//!   (the [`crate::RangePicker`] draws one).
//!
//! The rules, the same everywhere they are used:
//!
//! - `NaN` is invalid: it sets no range, is counted in no bin, and takes the invalid colour;
//! - an infinity is valid but no end of a range or a histogram: `+∞` lies past any range
//!   (over), `-∞` before it (under), an empty range included;
//! - with no finite value the range is `(0, 0)` and the histogram has no bins, never the
//!   infinities of an empty fold;
//! - an empty range (`low == high`, one value or none) puts every finite value at its low end
//!   (0), and the histogram of one repeated value has a single bin.
//!
//! Everything here is a pure function of numbers: no egui type in a signature, so a renderer
//! that has no UI can use it as is.

use crate::stats::{extent, finite};

/// The percentiles a [`Range::Percentile`] takes when none are given: 2 and 98, so a few
/// outliers do not stretch the range.
pub const DEFAULT_PERCENTILE: (f64, f64) = (2.0, 98.0);

/// The bins of a histogram made with [`ValueHistogram::of`].
pub const HISTOGRAM_BINS: usize = 128;

/// The values mapped onto a colour map's 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Range {
    /// The finite values' least and greatest.
    Auto,
    /// Between two percentiles of the finite values (`low`, `high`, 0..=100), each the value
    /// at the nearest rank.
    Percentile(f64, f64),
    /// Between two numbers given (used as given, even past the values).
    Manual(f64, f64),
}

impl Default for Range {
    /// [`Range::Auto`].
    fn default() -> Range {
        Range::Auto
    }
}

impl Range {
    /// The default percentile range, [`DEFAULT_PERCENTILE`].
    pub const fn default_percentile() -> Range {
        Range::Percentile(DEFAULT_PERCENTILE.0, DEFAULT_PERCENTILE.1)
    }

    /// The range over `values` (`NaN` and the infinities left out): `(low, high)`, `(0, 0)`
    /// when no finite value is left (a manual range is its numbers whatever the values).
    pub fn resolve(&self, values: &[f64]) -> (f64, f64) {
        if let Range::Manual(low, high) = *self {
            return (low, high);
        }
        let finite = finite(values);
        resolve_finite(self, &finite)
    }
}

/// [`Range::resolve`] over values already known to be finite.
fn resolve_finite(range: &Range, finite: &[f64]) -> (f64, f64) {
    match *range {
        Range::Manual(low, high) => (low, high),
        Range::Auto => extent(finite).unwrap_or((0.0, 0.0)),
        Range::Percentile(low, high) => {
            let mut sorted = finite.to_vec();
            sorted.sort_by(f64::total_cmp);
            let at = |percent: f64| {
                let index = (sorted.len().saturating_sub(1) as f64 * percent / 100.0).round();
                // A NaN or negative percentile becomes 0, a huge one the last rank.
                let index = if index.is_finite() { index.max(0.0) as usize } else { 0 };
                sorted.get(index.min(sorted.len().saturating_sub(1))).copied().unwrap_or(0.0)
            };
            (at(low), at(high))
        }
    }
}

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
/// `MAX`) is worked out on halves. The one rule of a value's place on a range, on a colour
/// map or on the screen.
pub(crate) fn share_of(value: f64, (low, high): (f64, f64)) -> f64 {
    let width = high - low;
    if width.is_finite() { (value - low) / width } else { (value / 2.0 - low / 2.0) / (high / 2.0 - low / 2.0) }
}

/// The value `share` of the way from `low` to `high`, [`share_of`] the other way: on halves
/// where the range's width overflows, so finite ends give a finite value for a share between
/// 0 and 1.
pub(crate) fn value_at((low, high): (f64, f64), share: f64) -> f64 {
    let width = high - low;
    if width.is_finite() {
        low + width * share
    } else {
        let half = high / 2.0 - low / 2.0;
        low + half * share + half * share
    }
}

/// How many finite values fall in each of a number of equal bins from their least to their
/// greatest (one bin when those are equal, none when there is no finite value): a picture's
/// values at a glance, for setting its range. A chart's histogram, seaborn's binned statistic,
/// is [`crate::stats::hist::Histogram`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueHistogram {
    /// The least finite value (0 when there is none).
    pub min: f64,
    /// The greatest finite value (0 when there is none).
    pub max: f64,
    /// The count of each bin, from `min` to `max`; the last bin holds `max`.
    pub counts: Vec<u64>,
}

impl ValueHistogram {
    /// The histogram of `values` in [`HISTOGRAM_BINS`] bins.
    pub fn of(values: &[f64]) -> ValueHistogram {
        ValueHistogram::with_bins(values, HISTOGRAM_BINS)
    }

    /// The histogram of `values` in `bins` bins (at least one); `NaN` and the infinities are
    /// left out.
    pub fn with_bins(values: &[f64], bins: usize) -> ValueHistogram {
        let finite = finite(values);
        let Some((min, max)) = extent(&finite) else {
            return ValueHistogram::default();
        };
        let bins = if max > min { bins.max(1) } else { 1 };
        let mut counts = vec![0; bins];
        for value in finite {
            let bin = (position(value, (min, max)) * bins as f64) as usize;
            if let Some(count) = counts.get_mut(bin.min(bins - 1)) {
                *count += 1;
            }
        }
        ValueHistogram { min, max, counts }
    }

    /// Whether it counts no value.
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// How many values it counts.
    pub fn total(&self) -> u64 {
        self.counts.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Channel 0 of a 3 × 1 image: 0, 500 and 1000, as the source's tests have it.
    const VALUES: [f64; 3] = [0.0, 500.0, 1000.0];

    #[test]
    fn auto_is_the_least_and_greatest_finite_value() {
        assert_eq!(Range::Auto.resolve(&VALUES), (0.0, 1000.0));
        assert_eq!(Range::Auto.resolve(&[0.0, 1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN]), (0.0, 1.0));
        assert_eq!(Range::default(), Range::Auto);
    }

    #[test]
    fn percentiles_take_the_nearest_rank() {
        assert_eq!(Range::Percentile(0.0, 100.0).resolve(&VALUES), (0.0, 1000.0));
        assert_eq!(Range::Percentile(0.0, 100.0).resolve(&[0.0, 1.0, f64::INFINITY, f64::NEG_INFINITY]), (0.0, 1.0));
        let hundred: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!(Range::default_percentile().resolve(&hundred), (2.0, 98.0));
        assert_eq!(Range::Percentile(25.0, 75.0).resolve(&[4.0, 1.0, 3.0, 2.0, 5.0]), (2.0, 4.0));
        assert_eq!(Range::Percentile(-5.0, 500.0).resolve(&VALUES), (0.0, 1000.0), "past 0..=100 kept in");
    }

    #[test]
    fn manual_is_its_numbers() {
        assert_eq!(Range::Manual(250.0, 750.0).resolve(&VALUES), (250.0, 750.0));
        assert_eq!(Range::Manual(-1.0, 9.0).resolve(&[]), (-1.0, 9.0));
    }

    /// No finite value: `(0, 0)`, never the fold's infinities.
    #[test]
    fn nothing_finite_resolves_to_zero() {
        for nothing in [&[f64::NAN, f64::NAN][..], &[f64::INFINITY, f64::INFINITY], &[f64::NEG_INFINITY, f64::NAN], &[]]
        {
            assert_eq!(Range::Auto.resolve(nothing), (0.0, 0.0), "{nothing:?}");
            assert_eq!(Range::default_percentile().resolve(nothing), (0.0, 0.0), "{nothing:?}");
            assert_eq!(ValueHistogram::of(nothing), ValueHistogram { min: 0.0, max: 0.0, counts: Vec::new() });
        }
    }

    /// One repeated value has an empty range; its infinities are still past it.
    #[test]
    fn an_empty_range_puts_finite_values_at_its_low_end() {
        let constant = [5.0, f64::INFINITY, f64::NEG_INFINITY, 5.0];
        assert_eq!(Range::Auto.resolve(&constant), (5.0, 5.0));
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

    #[test]
    fn the_histogram_counts_finite_values_between_their_ends() {
        let histogram = ValueHistogram::of(&VALUES);
        assert_eq!((histogram.min, histogram.max, histogram.counts.len()), (0.0, 1000.0, HISTOGRAM_BINS));
        assert_eq!(histogram.total(), 3);
        assert_eq!(
            (histogram.counts[0], histogram.counts[HISTOGRAM_BINS / 2], histogram.counts[HISTOGRAM_BINS - 1]),
            (1, 1, 1)
        );
        assert_eq!(ValueHistogram::of(&[7.0, 7.0]).counts, [2]);
        assert!(ValueHistogram::of(&[]).is_empty());
        let infinite = ValueHistogram::of(&[0.0, 1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN]);
        assert_eq!((infinite.min, infinite.max, infinite.total()), (0.0, 1.0, 2));
        let four = ValueHistogram::with_bins(&[0.0, 0.24, 0.25, 0.5, 0.99, 1.0], 4);
        assert_eq!(four.counts, [2, 1, 1, 2]);
        assert_eq!(ValueHistogram::with_bins(&VALUES, 0).counts, [3], "at least one bin");
    }

    /// A range as wide as the finite numbers, whose width overflows `f64`, still places its
    /// values and bins them evenly.
    #[test]
    fn a_range_wider_than_the_largest_f64_places_its_values() {
        let whole = (-f64::MAX, f64::MAX);
        assert_eq!(position(0.0, whole), 0.5);
        assert_eq!(position(f64::MAX, whole), 1.0);
        assert_eq!(position(-f64::MAX, whole), 0.0);
        assert_eq!(place(f64::MAX / 2.0, whole), Place::At(0.75));
        let histogram = ValueHistogram::with_bins(&[-f64::MAX, -1.0, 0.0, 1.0, f64::MAX], 4);
        assert_eq!(histogram.counts, [1, 0, 3, 1], "binned by place, not all in the first bin");
    }
}
