//! Arithmetic on finite numbers that stays finite: the one owner of sums, means, variances,
//! even steps and positions on a range for the statistics, the axes and the range picker.
//!
//! Finite inputs give finite results. Where the plain formula overflows (a sum of values near
//! `f64::MAX`, the width of `-MAX` to `MAX`), the work is done on scaled values (halves, or
//! each value over the count) and scaled back; a result that is itself past the largest
//! `f64` either saturates at `±f64::MAX` or is `None`, as each function says. Inside the
//! ordinary range every result is the plain formula's, bit for bit.

/// `value` held within the finite numbers: `±∞` becomes `±f64::MAX`, `NaN` stays `NaN`.
pub(crate) fn saturate(value: f64) -> f64 {
    value.clamp(-f64::MAX, f64::MAX)
}

/// The finite values of `values`, in their order, without collecting them.
fn finite_values(values: &[f64]) -> impl Iterator<Item = f64> + Clone + '_ {
    values.iter().copied().filter(|value| value.is_finite())
}

/// The mean of the finite values; `None` when there are none. Values near `f64::MAX` whose
/// sum overflows are each divided by the count first, so the mean is finite.
pub fn mean(values: &[f64]) -> Option<f64> {
    let count = finite_values(values).count();
    if count == 0 {
        return None;
    }
    let n = count as f64;
    let sum: f64 = finite_values(values).sum();
    // Each share rounds: their sum may land a rounding past the largest `f64`.
    Some(if sum.is_finite() { sum / n } else { saturate(finite_values(values).map(|value| value / n).sum()) })
}

/// The variance of the finite values with `ddof` degrees of freedom taken (0: of a
/// population, 1: of a sample); `None` without more finite values than `ddof`, or when the
/// variance itself is past the largest `f64` (values near `±f64::MAX` on both sides of zero).
/// Deviations whose squares overflow are worked out on halves scaled by the largest of them.
pub fn variance(values: &[f64], ddof: usize) -> Option<f64> {
    let centre = mean(values)?;
    let n = finite_values(values).count().checked_sub(ddof).filter(|n| *n > 0)? as f64;
    let squares: f64 = finite_values(values).map(|value| (value - centre).powi(2)).sum();
    if squares.is_finite() {
        return Some(squares / n);
    }
    // Halves of the deviations cannot overflow.
    let (largest, scaled) = scaled_squares(finite_values(values).map(|value| value / 2.0 - centre / 2.0));
    let variance = (2.0 * largest).powi(2) * (scaled / n);
    variance.is_finite().then_some(variance)
}

/// The root of the sum of the squares of `deviations` over `n`: a residuals' standard
/// deviation. Where the squares overflow, worked out on the deviations scaled by the largest,
/// so finite deviations give a finite root.
pub(crate) fn root_mean_square(deviations: &[f64], n: f64) -> f64 {
    let squares: f64 = deviations.iter().map(|deviation| deviation.powi(2)).sum();
    if squares.is_finite() {
        return (squares / n).sqrt();
    }
    let (largest, scaled) = scaled_squares(deviations.iter().copied());
    largest * (scaled / n).sqrt()
}

/// The largest magnitude of `values` and the sum of their squares over its square (each at
/// most one, so the sum cannot overflow): the sum of squares is `largest² × scaled`.
fn scaled_squares(values: impl Iterator<Item = f64> + Clone) -> (f64, f64) {
    let largest = values.clone().fold(0.0, |most: f64, value| most.max(value.abs()));
    if largest == 0.0 {
        return (0.0, 0.0);
    }
    (largest, values.map(|value| (value / largest).powi(2)).sum())
}

/// `count` evenly spaced values from `start` to `stop`, both included (numpy's `linspace`:
/// `start + i * step`, the last exactly `stop`). Where the step overflows (ends near
/// `-f64::MAX` and `f64::MAX`) it is taken on halves, so finite ends give finite values.
pub fn linspace(start: f64, stop: f64, count: usize) -> Vec<f64> {
    match count {
        0 => Vec::new(),
        1 => vec![start],
        _ => {
            let steps = (count - 1) as f64;
            let step = (stop - start) / steps;
            let mut values: Vec<f64> = if step.is_finite() {
                (0..count).map(|i| start + i as f64 * step).collect()
            } else {
                let half_step = (stop / 2.0 - start / 2.0) / steps;
                (0..count).map(|i| 2.0 * (start / 2.0 + i as f64 * half_step)).collect()
            };
            if let Some(last) = values.last_mut() {
                *last = stop;
            }
            values
        }
    }
}

/// The value `share` of the way from `low` to `high`, [`share_of`](trellis_colormap::share_of)
/// the other way: on halves where the range's width overflows, held within the finite numbers
/// ([`saturate`]) where a share past 0 to 1 would go beyond them. The one rule of
/// interpolating on a range: a quantile between two ranks, a scale's value at a screen
/// position.
pub(crate) fn value_at((low, high): (f64, f64), share: f64) -> f64 {
    // Where the width overflows, the halves of the ends, doubled back at the end (exactly).
    let scale = if (high - low).is_finite() { 1.0 } else { 2.0 };
    let (low, high) = (low / scale, high / scale);
    let width = high - low;
    // numpy's lerp: from the low end below the middle, from the high end above it.
    saturate(scale * if share < 0.5 { low + width * share } else { high - width * (1.0 - share) })
}

/// `share` of the width of `range` (negative for a negative share): a pan's shift, a key's
/// step, the least gap. On halves where the width overflows, held within the finite numbers
/// ([`saturate`]).
pub(crate) fn part_of((low, high): (f64, f64), share: f64) -> f64 {
    let width = high - low;
    if width.is_finite() { saturate(width * share) } else { saturate(2.0 * ((high / 2.0 - low / 2.0) * share)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_and_spacing() {
        assert_eq!(mean(&[]), None);
        assert_eq!(variance(&[1.0], 1), None);
        assert_eq!(variance(&[1.0, 3.0], 1), Some(2.0));
        assert_eq!(variance(&[1.0, 3.0], 0), Some(1.0));
        assert_eq!(linspace(0.0, 1.0, 5), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(linspace(3.0, 9.0, 1), vec![3.0]);
        assert!(linspace(0.0, 1.0, 0).is_empty());
    }

    /// As the statistics' module says, values that are not finite are left out.
    #[test]
    fn moments_leave_out_values_that_are_not_finite() {
        assert_eq!(mean(&[1.0, f64::NAN, 3.0, f64::INFINITY]), Some(2.0));
        assert_eq!(mean(&[f64::NAN, f64::NEG_INFINITY]), None);
        assert_eq!(variance(&[1.0, f64::NAN, 3.0], 1), Some(2.0));
        assert_eq!(variance(&[1.0, f64::NAN], 1), None);
    }

    /// Sums that overflow are scaled: the mean of the largest values is the largest value, the
    /// variance of values near it is finite where it fits and `None` where it does not.
    #[test]
    fn moments_of_the_largest_values_stay_finite() {
        assert_eq!(mean(&[f64::MAX, f64::MAX]), Some(f64::MAX));
        assert_eq!(mean(&[f64::MAX, -f64::MAX]), Some(0.0));
        assert_eq!(mean(&[-f64::MAX, -f64::MAX, -f64::MAX]), Some(-f64::MAX));
        assert_eq!(variance(&[f64::MAX, f64::MAX], 1), Some(0.0));
        let big = 1e154;
        let spread = variance(&[big, -big], 0).expect("1e308 fits");
        assert!((spread / 1e308 - 1.0).abs() < 1e-12, "{spread}");
        let wide = variance(&[f64::MAX / 4.0, f64::MAX, f64::MAX / 2.0], 0);
        assert_eq!(wide, None, "a variance past the largest f64");
        assert_eq!(variance(&[f64::MAX, -f64::MAX], 1), None);
    }

    /// Residuals whose squares overflow still have a finite root mean square.
    #[test]
    fn root_mean_squares_of_huge_deviations_are_finite() {
        assert_eq!(root_mean_square(&[3.0, 4.0], 2.0), 12.5f64.sqrt());
        let huge = root_mean_square(&[1e300, -1e300, 0.0], 1.0);
        assert!((huge / (2f64.sqrt() * 1e300) - 1.0).abs() < 1e-12, "{huge}");
        assert_eq!(root_mean_square(&[0.0, 0.0], 1.0), 0.0);
    }

    /// The step of ends as far apart as the finite numbers is taken on halves.
    #[test]
    fn spacing_over_the_whole_line_is_finite() {
        assert_eq!(linspace(-f64::MAX, f64::MAX, 3), vec![-f64::MAX, 0.0, f64::MAX]);
        let many = linspace(-f64::MAX, f64::MAX, 101);
        assert!(many.iter().all(|value| value.is_finite()));
        assert!(many.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// A share past the range saturates rather than overflow; within it, as before.
    #[test]
    fn positions_and_parts_of_a_range_stay_finite() {
        let whole = (-f64::MAX, f64::MAX);
        assert_eq!(value_at(whole, 0.5), 0.0);
        assert_eq!(value_at(whole, -0.01), -f64::MAX);
        assert_eq!(value_at(whole, 7.0), f64::MAX);
        assert_eq!(value_at((0.0, 10.0), 0.25), 2.5);
        assert_eq!(part_of((0.0, 10.0), -0.1), -1.0);
        assert_eq!(part_of(whole, 0.25), f64::MAX / 2.0);
        assert!((part_of(whole, -0.01) / f64::MAX + 0.02).abs() < 1e-15);
        assert_eq!(part_of(whole, 3.0), f64::MAX);
        assert!(part_of((0.0, 1e-300), 1e-10) > 0.0, "a subnormal part, not zero");
        assert!(value_at((0.0, 1.0), f64::NAN).is_nan(), "NaN stays NaN");
    }
}
