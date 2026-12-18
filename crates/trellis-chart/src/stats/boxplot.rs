//! Box summaries, as seaborn's `boxplot` draws them (matplotlib's `boxplot_stats` with
//! `whis=1.5`): the quartiles by numpy's linear interpolation, whiskers out to the farthest
//! value within 1.5 interquartile ranges of the box (never inside the box), and every value
//! past the whiskers an outlier.

use super::{StatError, quantile, sorted_finite};

/// How far the whiskers may reach past the box, in interquartile ranges (Tukey's).
pub const WHISKER_REACH: f64 = 1.5;

/// A box's numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStats {
    /// The first quartile: the box's low edge.
    pub q1: f64,
    /// The median.
    pub median: f64,
    /// The third quartile: the box's high edge.
    pub q3: f64,
    /// The low whisker's end: the least value at or above `q1 - 1.5 IQR`.
    pub whisker_low: f64,
    /// The high whisker's end: the greatest value at or below `q3 + 1.5 IQR`.
    pub whisker_high: f64,
    /// The values past the whiskers, ascending.
    pub outliers: Vec<f64>,
    /// How many finite values.
    pub n: usize,
}

impl BoxStats {
    /// Whether every number of it is finite.
    pub(crate) fn is_finite(&self) -> bool {
        [self.q1, self.median, self.q3, self.whisker_low, self.whisker_high]
            .iter()
            .chain(&self.outliers)
            .all(|value| value.is_finite())
    }
}

/// The box summary of the finite `values`, whiskers reaching [`WHISKER_REACH`] IQRs.
pub fn box_stats(values: &[f64]) -> Result<BoxStats, StatError> {
    box_stats_with(values, WHISKER_REACH)
}

/// The box summary of the finite `values`, whiskers reaching `reach` IQRs (non-negative).
pub fn box_stats_with(values: &[f64], reach: f64) -> Result<BoxStats, StatError> {
    if !(reach.is_finite() && reach >= 0.0) {
        return Err(StatError::InvalidParameter("reach"));
    }
    let sorted = sorted_finite(values);
    let too_few = StatError::TooFew { needed: 1, found: 0 };
    let q1 = quantile(&sorted, 0.25).ok_or(too_few)?;
    let median = quantile(&sorted, 0.5).ok_or(too_few)?;
    let q3 = quantile(&sorted, 0.75).ok_or(too_few)?;
    let iqr = q3 - q1;
    let (low_fence, high_fence) = (q1 - reach * iqr, q3 + reach * iqr);
    // The farthest values within the fences, pulled back to the box when the fence keeps none
    // outside it.
    let whisker_low = sorted.iter().copied().find(|v| *v >= low_fence).filter(|v| *v <= q1).unwrap_or(q1);
    let whisker_high = sorted.iter().rev().copied().find(|v| *v <= high_fence).filter(|v| *v >= q3).unwrap_or(q3);
    let outliers = sorted.iter().copied().filter(|v| *v < whisker_low || *v > whisker_high).collect();
    Ok(BoxStats { q1, median, q3, whisker_low, whisker_high, outliers, n: sorted.len() })
}

#[cfg(test)]
mod tests {
    use super::super::tests_data::A;
    use super::*;

    // Reference: matplotlib.cbook.boxplot_stats(x, whis=1.5), as seaborn 0.13.2 uses it.
    #[test]
    fn boxes_match_matplotlib() {
        let b = box_stats(&[1.0, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 12.0, -6.0, 3.2]).expect("eleven values");
        assert_eq!((b.q1, b.median, b.q3), (2.25, 3.2, 4.25));
        assert_eq!((b.whisker_low, b.whisker_high), (1.0, 5.0));
        assert_eq!(b.outliers, vec![-6.0, 12.0]);
        let a = box_stats(&A).expect("A has 30 values");
        assert!((a.q1 - 7.80675).abs() < 1e-12 && (a.median - 10.7545).abs() < 1e-12);
        assert!((a.q3 - 12.8545).abs() < 1e-12);
        assert_eq!((a.whisker_low, a.whisker_high, a.outliers.len()), (5.271, 16.603, 0));
    }

    #[test]
    fn degenerate_boxes_do_not_panic() {
        assert_eq!(box_stats(&[]), Err(StatError::TooFew { needed: 1, found: 0 }));
        let one = box_stats(&[f64::NAN, 7.0]).expect("one value is finite");
        assert_eq!((one.q1, one.q3, one.whisker_low, one.whisker_high, one.n), (7.0, 7.0, 7.0, 7.0, 1));
        let flat = box_stats(&[2.0, 2.0, 2.0, 9.0]).expect("four values");
        assert_eq!((flat.q3, flat.whisker_low, flat.whisker_high), (3.75, 2.0, 3.75), "pulled back to the box");
        assert_eq!(flat.outliers, vec![9.0]);
        let none = box_stats_with(&[1.0, 2.0, 3.0, 4.0, 100.0], 0.0).expect("five values");
        assert_eq!((none.whisker_low, none.whisker_high), (none.q1, none.q3), "reach 0: whiskers at the box");
        assert_eq!(box_stats_with(&A, -1.0), Err(StatError::InvalidParameter("reach")));
    }

    /// Values as far apart as the finite numbers go, whose spread overflows `f64`: the box is
    /// still finite and where it belongs.
    #[test]
    fn values_wider_than_the_largest_f64_have_a_finite_box() {
        let wide = box_stats(&[-f64::MAX, -f64::MAX, f64::MAX, f64::MAX]).expect("four values");
        assert!(wide.is_finite(), "{wide:?}");
        assert_eq!((wide.q1, wide.median, wide.q3), (-f64::MAX, 0.0, f64::MAX));
        assert_eq!((wide.whisker_low, wide.whisker_high), (-f64::MAX, f64::MAX));
        let two = box_stats(&[-f64::MAX, f64::MAX]).expect("two values");
        assert_eq!((two.q1, two.median, two.q3), (-f64::MAX / 2.0, 0.0, f64::MAX / 2.0));
        assert!(two.outliers.is_empty(), "{two:?}");
    }
}
