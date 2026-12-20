//! The statistics behind the charts, as pure functions of plain numbers: histogram bins
//! ([`hist`]), Gaussian kernel densities ([`kde`]), empirical distribution functions
//! ([`ecdf`]), estimates with intervals ([`estimate`]), box summaries ([`boxplot`]), violins
//! ([`violin`]) and linear fits with confidence bands ([`regression`]).
//!
//! Their rules and numbers follow numpy, scipy and seaborn (each module says which), written
//! anew from those rules. Every function drops missing and non-finite values first (`NaN`,
//! ±∞), as seaborn drops missing ones, and answers what it cannot compute with a
//! [`StatError`], never a panic. Finite values give finite results, even near `±f64::MAX`:
//! sums ([`mean`], [`variance`]) and steps ([`linspace`]) that would overflow are worked out
//! on scaled values, and what is past the largest `f64` is held there or answered with `None`,
//! as each function says.

mod arithmetic;
pub mod boxplot;
pub mod ecdf;
pub mod estimate;
pub mod hist;
pub mod kde;
pub mod regression;
mod special;
pub mod violin;

use std::fmt;

pub use arithmetic::{linspace, mean, variance};
pub(crate) use arithmetic::{part_of, root_mean_square, saturate, value_at};
pub use special::student_t_quantile;

/// Why a statistic could not be computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatError {
    /// Fewer usable values than the statistic needs.
    TooFew {
        /// How many it needs.
        needed: usize,
        /// How many finite values there were.
        found: usize,
    },
    /// All the values are the same, and the statistic needs them to vary (a density's
    /// bandwidth, a fit's slope).
    ZeroVariance,
    /// A parameter is out of its range (named).
    InvalidParameter(&'static str),
    /// The bins asked for would be more than [`hist::MAX_BINS`].
    TooManyBins,
}

impl fmt::Display for StatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatError::TooFew { needed, found } => write!(f, "needs {needed} finite values, found {found}"),
            StatError::ZeroVariance => write!(f, "the values do not vary"),
            StatError::InvalidParameter(name) => write!(f, "{name} is out of range"),
            StatError::TooManyBins => write!(f, "more than {} bins", hist::MAX_BINS),
        }
    }
}

impl std::error::Error for StatError {}

/// The finite values, in their order.
pub fn finite(values: &[f64]) -> Vec<f64> {
    values.iter().copied().filter(|value| value.is_finite()).collect()
}

/// The least and greatest finite values seen, gathered one at a time: the one owner of a
/// chart's extents (an axis's, a colour scale's, a density's support).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Extent {
    low: f64,
    high: f64,
}

impl Default for Extent {
    fn default() -> Extent {
        Extent { low: f64::INFINITY, high: f64::NEG_INFINITY }
    }
}

impl Extent {
    /// Take `value` in, when finite.
    pub fn add(&mut self, value: f64) {
        if value.is_finite() {
            self.low = self.low.min(value);
            self.high = self.high.max(value);
        }
    }

    /// Take each of `values` in.
    pub fn add_all(&mut self, values: &[f64]) {
        values.iter().for_each(|value| self.add(*value));
    }

    /// The least and greatest value taken in; `None` when none was finite.
    pub fn range(self) -> Option<(f64, f64)> {
        (self.low <= self.high).then_some((self.low, self.high))
    }
}

/// The least and greatest finite values of `values`; `None` when none is finite.
pub(crate) fn extent(values: &[f64]) -> Option<(f64, f64)> {
    let mut extent = Extent::default();
    extent.add_all(values);
    extent.range()
}

/// The finite values, sorted ascending.
pub fn sorted_finite(values: &[f64]) -> Vec<f64> {
    let mut values = finite(values);
    values.sort_by(f64::total_cmp);
    values
}

/// The `q`-th quantile (0 to 1) of ascending `sorted` values, interpolating linearly between
/// the two nearest ranks (numpy's default `percentile` method, "linear"); `None` when empty
/// or `q` is outside 0 to 1.
pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() || !(0.0..=1.0).contains(&q) {
        return None;
    }
    let rank = q * (sorted.len() - 1) as f64;
    let below = rank.floor();
    let fraction = rank - below;
    let low = *sorted.get(below as usize)?;
    let high = sorted.get(below as usize + 1).copied().unwrap_or(low);
    Some(value_at((low, high), fraction))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference: numpy.percentile(A, [0, 10, 33.3, 90, 100]), numpy 2.5.
    /// The extent leaves out what is not finite; none finite, none at all.
    #[test]
    fn extents_take_finite_values() {
        assert_eq!(extent(&[3.0, f64::NAN, -1.0, f64::INFINITY, 2.0]), Some((-1.0, 3.0)));
        assert_eq!(extent(&[f64::NAN, f64::NEG_INFINITY]), None);
        assert_eq!(extent(&[]), None);
    }

    #[test]
    fn quantiles_match_numpy_linear() {
        let a = sorted_finite(&crate::stats::tests_data::A);
        for (q, want) in
            [(0.0, 5.271), (0.10, 6.2226), (0.333, 8.305141999999998), (0.90, 13.920300000000001), (1.0, 16.603)]
        {
            let got = quantile(&a, q).expect("a is not empty and q is in [0, 1]");
            assert!((got - want).abs() < 1e-12, "q {q}: {got} vs {want}");
        }
        assert_eq!(quantile(&[], 0.5), None);
        assert_eq!(quantile(&[1.0], 1.5), None);
        assert_eq!(quantile(&[2.0], 0.5), Some(2.0));
    }

    #[test]
    fn finite_values_keep_their_order() {
        assert_eq!(finite(&[1.0, f64::NAN, f64::INFINITY, -2.0]), vec![1.0, -2.0]);
    }
}

/// Data the tests share, with the reference values computed from it.
#[cfg(test)]
pub(crate) mod tests_data {
    /// 30 values from `numpy.random.default_rng(20261218).normal(10, 3, 30)`, rounded to 3
    /// decimals.
    pub const A: [f64; 30] = [
        14.427, 7.792, 7.851, 5.271, 8.82, 6.234, 11.363, 11.582, 6.201, 8.513, 10.728, 6.385, 13.864, 10.781, 12.12,
        7.907, 12.962, 10.659, 6.225, 10.33, 6.689, 12.998, 10.8, 13.061, 11.883, 15.958, 12.933, 16.603, 5.948,
        12.619,
    ];

    /// 200 values from the same generator's `gamma(2, 2, 200)`, rounded to 3 decimals: skewed,
    /// so the Freedman-Diaconis width is the narrower.
    pub const B: [f64; 200] = [
        3.236, 3.996, 7.284, 8.097, 0.683, 3.828, 5.087, 2.771, 13.52, 1.815, 0.256, 6.723, 3.431, 2.944, 4.247,
        18.309, 0.45, 0.536, 4.671, 5.04, 0.821, 2.388, 8.148, 4.974, 1.756, 4.86, 3.107, 2.339, 1.66, 2.486, 2.683,
        2.407, 6.621, 3.555, 3.804, 4.727, 2.396, 6.53, 1.981, 3.647, 2.698, 1.803, 0.715, 1.247, 3.935, 5.475, 2.272,
        1.755, 9.925, 3.94, 1.293, 9.62, 5.318, 0.766, 3.821, 3.578, 0.753, 1.794, 2.763, 4.942, 2.981, 2.396, 2.648,
        1.675, 4.596, 4.285, 1.365, 7.518, 2.901, 9.562, 2.019, 8.744, 4.406, 7.499, 3.458, 4.452, 4.636, 1.704, 5.408,
        1.263, 0.712, 3.779, 8.053, 1.955, 2.903, 4.107, 1.428, 5.519, 3.206, 3.725, 5.598, 2.063, 0.032, 4.525, 2.198,
        0.684, 10.969, 5.811, 4.638, 9.655, 2.305, 3.538, 6.671, 3.268, 1.688, 2.258, 2.046, 8.292, 0.772, 3.551,
        2.425, 1.527, 5.522, 1.194, 6.154, 5.248, 4.564, 5.5, 1.454, 0.466, 4.885, 1.222, 5.05, 0.94, 1.621, 1.143,
        6.318, 7.48, 2.735, 4.23, 2.471, 7.587, 9.443, 3.36, 5.147, 3.275, 2.124, 2.444, 1.666, 3.496, 4.406, 1.045,
        4.336, 10.47, 5.005, 8.621, 0.393, 3.082, 9.345, 3.581, 3.579, 0.613, 6.943, 3.232, 1.359, 2.99, 2.32, 9.58,
        5.283, 4.975, 4.314, 4.922, 8.283, 0.842, 5.852, 2.628, 2.848, 8.19, 5.86, 10.116, 1.704, 9.719, 7.323, 3.481,
        0.612, 2.521, 9.838, 0.774, 7.315, 3.473, 3.156, 4.667, 0.786, 1.291, 2.938, 1.109, 3.761, 1.137, 2.87, 1.941,
        3.968, 4.489, 6.164, 9.303, 1.217, 2.347, 1.479, 1.008, 2.518, 3.637,
    ];
}
