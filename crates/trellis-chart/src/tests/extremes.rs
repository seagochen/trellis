//! Extreme values through every public function of the statistics, the ticks and the display
//! ranges, and through a plot's scale: `±f64::MAX`, subnormals, signed zeros and huge degrees
//! of freedom, with values that are not finite mixed in. Finite numbers in give finite numbers
//! out; what cannot be computed is a `None` or an error, as each function says, never an
//! infinity or a `NaN`.

use std::fmt::Debug;

use crate::stats::ecdf::{EcdfStat, ecdf};
use crate::stats::estimate::{ErrorBar, bootstrap_means, mean_estimate};
use crate::stats::hist::{Bins, HistStat, auto_width, bin_edges, count_into, histogram};
use crate::stats::kde::{KdeOptions, kde, scott_bandwidth};
use crate::stats::regression::linear_fit;
use crate::stats::violin::{area_scaled, violins};
use crate::stats::{boxplot, finite, linspace, mean, quantile, sorted_finite, student_t_quantile, variance};
use crate::ticks::{TickFormat, nice_ticks};
use crate::view::Scale;
use trellis_colormap::{Range, ValueHistogram};

const MAX: f64 = f64::MAX;

/// Single numbers at the edges of `f64`.
const EDGES: [f64; 14] =
    [0.0, -0.0, 5e-324, -5e-324, 1e-310, f64::MIN_POSITIVE, 1.0, -1.0, 1e300, -1e300, MAX / 2.0, MAX, -MAX, -MAX / 3.0];

/// Data sets of extreme values, some with values that are not finite among them.
fn data_sets() -> Vec<Vec<f64>> {
    let mut sets = vec![
        vec![MAX, MAX],
        vec![MAX, -MAX],
        vec![-MAX, 0.0, MAX],
        vec![-MAX, -MAX, -MAX],
        vec![MAX, MAX / 2.0, MAX / 4.0, MAX / 8.0],
        vec![5e-324, 1e-310, 0.0, -5e-324],
        vec![5e-324, 5e-324, 1e-323],
        vec![1e300, -1e300, 1.0, 2.0, 3.0],
        vec![-MAX, -1.0, 0.0, 1.0, 5e-324, MAX],
        EDGES.to_vec(),
    ];
    let mixed: Vec<Vec<f64>> = sets
        .iter()
        .map(|set| {
            let mut set = set.clone();
            set.extend([f64::NAN, f64::INFINITY, f64::NEG_INFINITY]);
            set
        })
        .collect();
    sets.extend(mixed);
    sets
}

/// That `value` (any result, however nested) holds no infinity and no `NaN`.
#[track_caller]
fn assert_finite(what: &str, value: &impl Debug) {
    let text = format!("{value:?}");
    assert!(!text.contains("inf") && !text.contains("NaN"), "{what}: {text}");
}

#[test]
fn moments_quantiles_and_spacing_stay_finite() {
    for set in data_sets() {
        assert_finite("finite", &finite(&set));
        let sorted = sorted_finite(&set);
        assert_finite("sorted_finite", &sorted);
        for q in [0.0, 0.1, 0.25, 0.5, 0.9, 1.0] {
            assert_finite(&format!("quantile {q} of {set:?}"), &quantile(&sorted, q));
        }
        assert_finite(&format!("mean of {set:?}"), &mean(&set));
        for ddof in [0, 1] {
            assert_finite(&format!("variance {ddof} of {set:?}"), &variance(&set, ddof));
        }
    }
    for start in EDGES {
        for stop in EDGES {
            for count in [2, 3, 7, 101] {
                assert_finite(&format!("linspace {start:e} {stop:e} {count}"), &linspace(start, stop, count));
            }
        }
    }
}

#[test]
fn distributions_stay_finite() {
    for set in data_sets() {
        let sorted = sorted_finite(&set);
        assert_finite(&format!("auto_width of {set:?}"), &auto_width(&sorted));
        for bins in [Bins::Auto, Bins::Count(5), Bins::Width(1e300), Bins::Width(MAX)] {
            assert_finite(&format!("bin_edges {bins:?} of {set:?}"), &bin_edges(&set, bins, None));
            for stat in [HistStat::Count, HistStat::Density, HistStat::Probability] {
                assert_finite(&format!("histogram {bins:?} {stat:?} of {set:?}"), &histogram(&set, bins, stat, None));
            }
        }
        if let Ok(edges) = bin_edges(&set, Bins::Count(4), Some((-MAX, MAX))) {
            assert_finite("count_into", &count_into(&set, &edges));
        }
        assert_finite(&format!("kde of {set:?}"), &kde(&set, KdeOptions::KDEPLOT));
        assert_finite(&format!("scott_bandwidth of {set:?}"), &scott_bandwidth(&finite(&set)));
        for complementary in [false, true] {
            for stat in [EcdfStat::Proportion, EcdfStat::Count] {
                assert_finite(&format!("ecdf of {set:?}"), &ecdf(&set, stat, complementary));
            }
        }
        assert_finite(&format!("box_stats of {set:?}"), &boxplot::box_stats(&set));
        assert_finite(&format!("box_stats_with of {set:?}"), &boxplot::box_stats_with(&set, MAX));
        let found = violins(&[set.clone(), vec![1.0, 2.0, 4.0]], KdeOptions::VIOLIN);
        assert_finite(&format!("violins of {set:?}"), &found);
        assert_finite(&format!("area_scaled of {set:?}"), &area_scaled(&found));
    }
}

#[test]
fn estimates_and_fits_stay_finite() {
    for set in data_sets() {
        for error in [ErrorBar::None, ErrorBar::SD, ErrorBar::Sd { scale: 1e300 }, ErrorBar::CI95] {
            assert_finite(&format!("mean_estimate {error:?} of {set:?}"), &mean_estimate(&set, error));
        }
        assert_finite(&format!("bootstrap_means of {set:?}"), &bootstrap_means(&finite(&set), 50, 3));
        let ys: Vec<f64> = (0..set.len()).map(|i| i as f64).collect();
        for (xs, ys) in [(&set, &ys), (&ys, &set)] {
            let Ok(fit) = linear_fit(xs, ys) else {
                continue;
            };
            // Two pairs leave no degree of freedom: their residuals' deviation is `NaN`, as
            // `LinearFit::residual_sd` says.
            let sd = if fit.n == 2 { fit.residual_sd.is_nan().then_some(0.0) } else { Some(fit.residual_sd) };
            let fit = crate::stats::regression::LinearFit { residual_sd: sd.unwrap_or(f64::NAN), ..fit };
            // A line steeper than the largest f64 is infinite, as `linear_fit` says.
            if !(fit.slope.is_finite() && fit.intercept.is_finite()) {
                let rise = ys.iter().fold(0.0f64, |most, y| most.max(y.abs()));
                assert!(rise > MAX / 4.0, "{xs:?} {ys:?}: an infinite line of a gentle slope");
                continue;
            }
            assert_finite(&format!("linear_fit of {xs:?} {ys:?}"), &fit);
            assert_finite("line", &fit.line(20));
            assert_finite("curve", &fit.curve(20, 95.0));
        }
    }
}

#[test]
fn t_quantiles_stay_finite() {
    for df in [1e-300, 0.5, 1.0, 3.0, 99_999.0, 1e5, 1e13, 1e15, 1e16, 1e20, MAX] {
        for p in [5e-324, 1e-300, 1e-10, 0.025, 0.5, 0.975, 1.0 - 1e-16] {
            let t = student_t_quantile(p, df);
            assert_finite(&format!("student_t_quantile {p:e} {df:e}"), &t);
            if df >= 1.0 && p > 1e-300 {
                assert!(t.is_some(), "{p:e} {df:e}: a quantile");
            }
        }
    }
    // As many degrees of freedom as anyone has: the normal quantile.
    for df in [1e13, 1e16, 1e20, MAX] {
        let t = student_t_quantile(0.975, df).unwrap_or_default();
        assert!((t - 1.959963984540054).abs() < 1e-12, "{df:e}: {t}");
    }
}

#[test]
fn ticks_and_their_numbers_stay_finite() {
    for low in EDGES {
        for high in EDGES {
            for target in [0, 2, 5, 12, 1_000, usize::MAX] {
                let ticks = nice_ticks(low, high, target);
                assert_finite(&format!("nice_ticks {low:e} {high:e} {target}"), &ticks);
                assert_finite("low and high", &(ticks.low(), ticks.high()));
                let format = TickFormat::for_ticks(&ticks, true);
                for value in &ticks.values {
                    let text = format.format(*value);
                    assert!(!text.contains("inf") && !text.contains("NaN"), "{low:e} {high:e}: {text}");
                }
            }
        }
    }
    for value in EDGES.into_iter().chain([1e-320, 2.2e-308, 9.9996e-5, 999_999.6]) {
        let text = TickFormat::for_value(value).format(value);
        assert!(!text.contains("inf") && !text.contains("NaN") && !text.is_empty(), "{value:e}: {text}");
        // The largest values round up past the largest f64 when read back.
        let back = text.parse().ok().filter(|back: &f64| back.is_finite()).unwrap_or(value);
        let near = value == 0.0 || ((back - value) / value).abs() < 1e-3;
        assert!(near, "{value:e} written {text}");
    }
}

#[test]
fn display_ranges_and_their_histograms_stay_finite() {
    let ranges = [Range::Auto, Range::Percentile(0.0, 100.0), Range::default_percentile(), Range::Manual(-MAX, MAX)];
    for set in data_sets() {
        for range in ranges {
            assert_finite(&format!("{range:?} of {set:?}"), &range.resolve(&set));
        }
        for bins in [1, 4, 128] {
            let histogram = ValueHistogram::with_bins(&set, bins);
            assert_finite(&format!("histogram of {set:?}"), &histogram);
            assert_eq!(histogram.total(), finite(&set).len() as u64, "{set:?}");
        }
        assert_finite("histogram", &ValueHistogram::new(&set));
    }
}

/// A plot's scale over any finite range places any finite value at a finite screen position,
/// reads any screen position back as a finite value, and has finite points per unit.
#[test]
fn scales_stay_finite() {
    for low in EDGES {
        for high in EDGES {
            let scale = Scale { low, high, from: 40.0, to: 640.0 };
            for value in EDGES {
                assert_finite(&format!("place {value:e} on {low:e}..{high:e}"), &scale.place(value));
            }
            for at in [-1e6, 0.0, 40.0, 340.0, 640.0, 1e6] {
                assert_finite(&format!("value at {at} on {low:e}..{high:e}"), &scale.value(at));
            }
            assert_finite(&format!("points_per_unit {low:e}..{high:e}"), &scale.points_per_unit());
        }
    }
}
