//! Empirical cumulative distributions, as seaborn's `ecdfplot` makes them.
//!
//! The curve is a step function: from [`Ecdf::start`] left of every value, it steps up at each
//! distinct value to the share (or count) of values at or below it. Where seaborn lists tied
//! values one by one (the steps between them have no width), here a tie is one step; drawn
//! as steps the two are the same. The complementary curve is one less the share (the count
//! of values above).

use super::{StatError, sorted_finite};

/// What the curve's height says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EcdfStat {
    /// The share of values, 0 to 1.
    #[default]
    Proportion,
    /// The number of values.
    Count,
}

/// An empirical cumulative distribution.
#[derive(Clone, Debug, PartialEq)]
pub struct Ecdf {
    /// The height left of the least value: 0, or the total when complementary.
    pub start: f64,
    /// The distinct values, ascending.
    pub x: Vec<f64>,
    /// The height from each value (included) to the next.
    pub y: Vec<f64>,
}

/// The empirical cumulative distribution of the finite `values`; with `complementary`, of the
/// values above each point instead of at or below it.
pub fn ecdf(values: &[f64], stat: EcdfStat, complementary: bool) -> Result<Ecdf, StatError> {
    let sorted = sorted_finite(values);
    if sorted.is_empty() {
        return Err(StatError::TooFew { needed: 1, found: 0 });
    }
    let total = sorted.len() as f64;
    let scale = match stat {
        EcdfStat::Proportion => total,
        EcdfStat::Count => 1.0,
    };
    let mut x: Vec<f64> = Vec::new();
    let mut y: Vec<f64> = Vec::new();
    for (i, value) in sorted.iter().enumerate() {
        let below = (i + 1) as f64;
        let height = if complementary { (total - below) / scale } else { below / scale };
        if x.last() == Some(value) {
            if let Some(last) = y.last_mut() {
                *last = height;
            }
        } else {
            x.push(*value);
            y.push(height);
        }
    }
    let start = if complementary { total / scale } else { 0.0 };
    Ok(Ecdf { start, x, y })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference: seaborn 0.13.2 seaborn._statistics.ECDF on [3, 1, 2, 2, 5]:
    // x [-inf, 1, 2, 2, 3, 5]; proportion y [0, .2, .4, .6, .8, 1]; complementary
    // [1, .8, .6, .4, .2, 0]; count [0, 1, 2, 3, 4, 5]. The tie at 2 is one step here.
    #[test]
    fn steps_match_seaborn_with_ties_as_one_step() {
        let values = [3.0, 1.0, 2.0, 2.0, 5.0];
        let e = ecdf(&values, EcdfStat::Proportion, false).expect("five values");
        assert_eq!((e.start, e.x.clone()), (0.0, vec![1.0, 2.0, 3.0, 5.0]));
        assert_eq!(e.y, vec![0.2, 0.6, 0.8, 1.0]);
        let c = ecdf(&values, EcdfStat::Proportion, true).expect("five values");
        assert_eq!(c.start, 1.0);
        assert!(c.y.iter().zip([0.8, 0.4, 0.2, 0.0]).all(|(a, b)| (a - b).abs() < 1e-15), "{:?}", c.y);
        let n = ecdf(&values, EcdfStat::Count, false).expect("five values");
        assert_eq!(n.y, vec![1.0, 3.0, 4.0, 5.0]);
        let nc = ecdf(&values, EcdfStat::Count, true).expect("five values");
        assert_eq!((nc.start, nc.y), (5.0, vec![4.0, 2.0, 1.0, 0.0]));
    }

    #[test]
    fn missing_values_are_dropped_and_none_left_is_an_error() {
        assert_eq!(ecdf(&[f64::NAN], EcdfStat::Proportion, false), Err(StatError::TooFew { needed: 1, found: 0 }));
        let e = ecdf(&[f64::NAN, 4.0], EcdfStat::Proportion, false).expect("one value is finite");
        assert_eq!((e.x, e.y), (vec![4.0], vec![1.0]));
    }
}
