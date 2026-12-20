//! Histogram bins and heights, as numpy's `histogram_bin_edges` and `histogram` and seaborn's
//! `histplot` make them.
//!
//! - [`Bins::Auto`]: numpy's `"auto"` rule as numpy 2 has it (and seaborn calls it): the
//!   narrower of the Sturges width and a relaxed Freedman-Diaconis width, the latter never
//!   below half the square-root rule's (so ties, which make the interquartile range and
//!   Freedman-Diaconis zero, do not fall back to Sturges alone as numpy 1 did); as many equal
//!   bins as that width needs over the range;
//! - [`Bins::Count`]: that many equal bins over the range;
//! - [`Bins::Width`]: seaborn's `binwidth`: bins of exactly that width from the range's start,
//!   as many as reach its end.
//!
//! The range is the data's least to greatest value unless given. For an automatic or counted
//! rule a range of one value widens by 0.5 each way, as numpy's does. Each bin holds the values
//! from its left edge up to, but not including, its right edge; the last also holds its right
//! edge.

use super::{StatError, part_of, quantile, saturate, sorted_finite};

/// The most bins a rule may ask for: past it, [`StatError::TooManyBins`].
pub const MAX_BINS: usize = 10_000;

/// How to choose the bins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bins {
    /// numpy's `"auto"` rule.
    Auto,
    /// This many equal bins.
    Count(usize),
    /// Bins of this width.
    Width(f64),
}

/// What a bar's height says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HistStat {
    /// How many values fell in the bin.
    #[default]
    Count,
    /// The count over the total and the bin's width: the bars' area adds up to one (held at
    /// the largest `f64` where bins narrower than a normal number's step make it larger).
    Density,
    /// The count over the total: the heights add up to one.
    Probability,
}

/// A histogram: its bins' edges and their heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    /// The bins' edges, one more than the bins, ascending.
    pub edges: Vec<f64>,
    /// How many values fell in each bin.
    pub counts: Vec<usize>,
    /// Each bin's height, in the statistic asked for.
    pub heights: Vec<f64>,
}

/// The bins' edges for the finite `values` within `range` (or between their least and greatest
/// when `None`). Bins narrower than the step between two numbers there (a few bins over a
/// range only some ulps wide, near `f64::MAX`) are merged, so every bin has a width.
pub fn bin_edges(values: &[f64], bins: Bins, range: Option<(f64, f64)>) -> Result<Vec<f64>, StatError> {
    let mut edges = asked_edges(values, bins, range)?;
    edges.dedup();
    Ok(edges)
}

/// The edges `bins` asks for, as [`bin_edges`] gives them before merging empty-width bins.
fn asked_edges(values: &[f64], bins: Bins, range: Option<(f64, f64)>) -> Result<Vec<f64>, StatError> {
    let (data, first, last) = within(values, range)?;
    match bins {
        Bins::Width(width) => width_edges(first, last, width),
        Bins::Count(count) => {
            if count == 0 {
                return Err(StatError::InvalidParameter("bins"));
            }
            equal_edges(first, last, count)
        }
        Bins::Auto => {
            let (first, last) = widened(first, last);
            let count = match auto_width(&data) {
                Some(width) if width > 0.0 => ((last - first) / width).ceil(),
                _ => 1.0,
            };
            equal_edges(first, last, bin_count(count)?)
        }
    }
}

/// The histogram of the finite `values` within `range` (or all of them when `None`).
pub fn histogram(
    values: &[f64],
    bins: Bins,
    stat: HistStat,
    range: Option<(f64, f64)>,
) -> Result<Histogram, StatError> {
    let edges = bin_edges(values, bins, range)?;
    let counts = count_into(values, &edges);
    let total: usize = counts.iter().sum();
    let heights = counts
        .iter()
        .zip(edges.windows(2))
        .map(|(count, edge)| {
            let count = *count as f64;
            match (stat, total) {
                (HistStat::Count, _) => count,
                (_, 0) => 0.0,
                (HistStat::Probability, _) => count / total as f64,
                (HistStat::Density, _) => saturate(count / total as f64 / (edge[1] - edge[0])),
            }
        })
        .collect();
    Ok(Histogram { edges, counts, heights })
}

/// How many of `values` fall in each bin of `edges`.
pub fn count_into(values: &[f64], edges: &[f64]) -> Vec<usize> {
    let bins = edges.len().saturating_sub(1);
    let mut counts = vec![0; bins];
    let (Some(first), Some(last)) = (edges.first(), edges.last()) else {
        return counts;
    };
    for value in values.iter().filter(|value| (*first..=*last).contains(*value)) {
        let bin = edges.partition_point(|edge| edge <= value).saturating_sub(1).min(bins.saturating_sub(1));
        if let Some(count) = counts.get_mut(bin) {
            *count += 1;
        }
    }
    counts
}

/// The sorted finite values within the range, and the range: the one given (checked), else the
/// values' least and greatest.
fn within(values: &[f64], range: Option<(f64, f64)>) -> Result<(Vec<f64>, f64, f64), StatError> {
    let data = sorted_finite(values);
    match range {
        Some((low, high)) => {
            if !(low.is_finite() && high.is_finite() && low <= high) {
                return Err(StatError::InvalidParameter("range"));
            }
            Ok((data.into_iter().filter(|value| (low..=high).contains(value)).collect(), low, high))
        }
        None => match (data.first(), data.last()) {
            (Some(first), Some(last)) => {
                let (first, last) = (*first, *last);
                Ok((data, first, last))
            }
            _ => Err(StatError::TooFew { needed: 1, found: 0 }),
        },
    }
}

/// A range of one value widened by 0.5 each way (numpy's rule for equal bins); past 2^52,
/// where half a unit is lost to rounding, by the value's own step instead, held within the
/// finite numbers, so the bin is never empty.
fn widened(first: f64, last: f64) -> (f64, f64) {
    if first != last {
        return (first, last);
    }
    let pad = 0.5f64.max(first.abs() * f64::EPSILON);
    (saturate(first - pad), saturate(last + pad))
}

/// `count` equal bins from `first` to `last`.
fn equal_edges(first: f64, last: f64, count: usize) -> Result<Vec<f64>, StatError> {
    if count > MAX_BINS {
        return Err(StatError::TooManyBins);
    }
    let (first, last) = widened(first, last);
    Ok(super::linspace(first, last, count + 1))
}

/// Bins of `width` from `first` until one reaches `last` (at least one).
fn width_edges(first: f64, last: f64, width: f64) -> Result<Vec<f64>, StatError> {
    if !(width.is_finite() && width > 0.0) {
        return Err(StatError::InvalidParameter("binwidth"));
    }
    let mut count = bin_count(((last - first) / width).ceil().max(1.0))?;
    if first + count as f64 * width < last {
        count = bin_count(count as f64 + 1.0)?;
    }
    // From the low end; where the high end would pass the largest `f64`, back from the high
    // end instead, held within the finite numbers.
    let edges = if (first + count as f64 * width).is_finite() {
        (0..=count).map(|i| first + i as f64 * width).collect()
    } else {
        (0..=count).map(|i| saturate(last - (count - i) as f64 * width)).collect()
    };
    Ok(edges)
}

/// A bin count from its float, within [`MAX_BINS`].
fn bin_count(count: f64) -> Result<usize, StatError> {
    if count.is_finite() && count <= MAX_BINS as f64 {
        Ok(count.max(1.0) as usize)
    } else {
        Err(StatError::TooManyBins)
    }
}

/// numpy 2's `"auto"` width for ascending `sorted` values: the narrower of Sturges
/// (`spread / (log2 n + 1)`) and Freedman-Diaconis (`2 IQR n^(-1/3)`) raised to at least half
/// the square-root rule's width (`spread / √n`); `None` without values.
pub fn auto_width(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len() as f64;
    // Widths held within the finite numbers: values from near `-MAX` to near `MAX` overflow.
    let spread = part_of((*sorted.first()?, *sorted.last()?), 1.0);
    let sturges = spread / (n.log2() + 1.0);
    let iqr = part_of((quantile(sorted, 0.25)?, quantile(sorted, 0.75)?), 1.0);
    let freedman_diaconis = 2.0 * iqr * n.powf(-1.0 / 3.0);
    let square_root = spread / n.sqrt();
    Some(freedman_diaconis.max(square_root / 2.0).min(sturges))
}

#[cfg(test)]
mod tests {
    use super::super::tests_data::{A, B};
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs().max(1.0)
    }

    // Reference: numpy.histogram_bin_edges(x, "auto") and numpy.histogram, numpy 2.5. For the
    // ties numpy 1's rule (Sturges when Freedman-Diaconis is zero) would give 5 bins; numpy 2
    // gives 8.
    #[test]
    fn auto_bins_match_numpy() {
        let ties: Vec<f64> = [1.0; 10].into_iter().chain([2.0, 3.0, 10.0]).collect();
        for (name, data, bins, first, last, second, counts) in [
            ("A: Sturges narrower", &A[..], 6, 5.271, 16.603, 7.159666666666666, &[7, 5, 5, 5, 6, 2][..]),
            (
                "B: Freedman-Diaconis narrower",
                &B[..],
                17,
                0.032,
                18.309,
                1.1071176470588235,
                &[22, 35, 38, 31, 27, 12, 11, 8, 8, 5, 1, 0, 1, 0, 0, 0, 1][..],
            ),
            ("ties: IQR 0, half the square-root width", &ties[..], 8, 1.0, 10.0, 2.125, &[11, 1, 0, 0, 0, 0, 0, 1][..]),
        ] {
            let h = histogram(data, Bins::Auto, HistStat::Count, None).expect("the data has finite values");
            assert_eq!(h.edges.len(), bins + 1, "{name}");
            assert!(close(h.edges[0], first) && close(h.edges[bins], last) && close(h.edges[1], second), "{name}");
            assert_eq!(h.counts, counts, "{name}");
        }
        let a = sorted_finite(&A);
        assert!(close(auto_width(&a).expect("A has 30 values"), 1.9184374277093912), "Sturges");
        assert!(
            close(auto_width(&sorted_finite(&B)).expect("B has many values"), 1.1158448040038789),
            "Freedman-Diaconis"
        );
    }

    // Reference: numpy.histogram_bin_edges(A, 7, range=(0, 21)); seaborn 0.13.2
    // Histogram(stat="density", binwidth=1.5) and Histogram(stat="probability").
    #[test]
    fn counted_and_width_bins_and_the_stats_match_numpy_and_seaborn() {
        let h = histogram(&A, Bins::Count(7), HistStat::Count, Some((0.0, 21.0))).expect("A in a valid range");
        assert_eq!(h.edges, vec![0.0, 3.0, 6.0, 9.0, 12.0, 15.0, 18.0, 21.0]);
        assert_eq!(h.counts, vec![0, 2, 10, 8, 8, 2, 0]);
        let h = histogram(&A, Bins::Width(1.5), HistStat::Density, None).expect("A and a positive width");
        let edges = [5.271, 6.771, 8.271, 9.771, 11.271, 12.771, 14.271, 15.771, 17.271];
        assert_eq!(h.edges.len(), edges.len());
        assert!(h.edges.iter().zip(edges).all(|(a, b)| close(*a, b)), "{:?}", h.edges);
        let density = [
            0.15555555555555556, 0.06666666666666662, 0.04444444444444444, 0.11111111111111112, 0.11111111111111112,
            0.11111111111111112, 0.02222222222222222, 0.04444444444444444,
        ];
        assert!(h.heights.iter().zip(density).all(|(a, b)| (a - b).abs() < 1e-12), "{:?}", h.heights);
        let h = histogram(&A, Bins::Auto, HistStat::Probability, None).expect("A has 30 values");
        let p = [
            0.23333333333333334, 0.16666666666666666, 0.16666666666666666, 0.16666666666666666, 0.2,
            0.06666666666666667,
        ];
        assert!(h.heights.iter().zip(p).all(|(a, b)| close(*a, b)));
    }

    #[test]
    fn degenerate_input_is_an_answer_or_an_error() {
        assert_eq!(bin_edges(&[], Bins::Auto, None), Err(StatError::TooFew { needed: 1, found: 0 }));
        assert_eq!(bin_edges(&[f64::NAN], Bins::Auto, None), Err(StatError::TooFew { needed: 1, found: 0 }));
        assert_eq!(bin_edges(&[2.0, 2.0], Bins::Auto, None), Ok(vec![1.5, 2.5]), "one value: numpy widens by 0.5");
        assert_eq!(bin_edges(&[2.0], Bins::Count(2), None), Ok(vec![1.5, 2.0, 2.5]));
        assert_eq!(bin_edges(&[2.0], Bins::Width(1.0), None), Ok(vec![2.0, 3.0]), "seaborn: one bin from the value");
        assert_eq!(bin_edges(&A, Bins::Count(0), None), Err(StatError::InvalidParameter("bins")));
        assert_eq!(bin_edges(&A, Bins::Width(-1.0), None), Err(StatError::InvalidParameter("binwidth")));
        assert_eq!(bin_edges(&A, Bins::Width(1e-9), None), Err(StatError::TooManyBins));
        assert_eq!(bin_edges(&A, Bins::Count(MAX_BINS + 1), None), Err(StatError::TooManyBins));
        assert_eq!(bin_edges(&A, Bins::Auto, Some((3.0, 1.0))), Err(StatError::InvalidParameter("range")));
        assert_eq!(bin_edges(&[1.0, 1e300, -1e300], Bins::Auto, None).map(|e| e.len()), Ok(4), "huge spread");
        let empty_range =
            histogram(&A, Bins::Count(2), HistStat::Density, Some((100.0, 101.0))).expect("a valid range");
        assert_eq!(empty_range.heights, vec![0.0, 0.0]);
        assert_eq!(count_into(&[1.0], &[]), Vec::<usize>::new());
    }

    #[test]
    fn every_value_in_range_is_counted_once_and_the_last_edge_is_inside() {
        let h = histogram(&[0.0, 1.0, 2.0, 3.0, 4.0], Bins::Count(4), HistStat::Count, None).expect("five values");
        assert_eq!(h.counts, vec![1, 1, 1, 2]);
        let h = histogram(&B, Bins::Auto, HistStat::Density, None).expect("B has many values");
        assert_eq!(h.counts.iter().sum::<usize>(), B.len());
        let area: f64 = h.heights.iter().zip(h.edges.windows(2)).map(|(h, e)| h * (e[1] - e[0])).sum();
        assert!((area - 1.0).abs() < 1e-12);
    }
}
