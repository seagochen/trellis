//! A group's mean and its error bar, as seaborn's `barplot`, `pointplot` and `lineplot`
//! estimate them (`estimator="mean"`).
//!
//! - [`ErrorBar::Ci`]: the percentile interval of the means of `n_boot` bootstrap resamples
//!   (seaborn's default `("ci", 95)` with `n_boot=1000`). seaborn draws resamples from numpy's
//!   generator; this draws them from [`SplitMix64`] with a fixed seed, so the interval is the
//!   same on every run and platform but not bit for bit seaborn's: two bootstraps of the same
//!   data differ by their Monte Carlo error (a few percent of the interval's width at 1000
//!   resamples). The tests compare with seaborn within that error, and with the normal
//!   interval of the mean on a large sample, which the bootstrap tends to.
//! - [`ErrorBar::Sd`]: the mean ± `scale` standard deviations (one degree of freedom taken, as
//!   pandas' `std`), seaborn's `("sd", scale)`.

use trellis_egui::random::SplitMix64;

use super::{StatError, finite, mean, quantile, saturate, variance};

/// The error bar drawn around an estimate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ErrorBar {
    /// None.
    None,
    /// A bootstrap confidence interval: `level` percent (0 to 100, exclusive), from `n_boot`
    /// resamples drawn with `seed`.
    Ci {
        /// The interval's coverage in percent.
        level: f64,
        /// How many resamples.
        n_boot: usize,
        /// The resampling generator's seed.
        seed: u64,
    },
    /// The mean ± `scale` standard deviations.
    Sd {
        /// How many standard deviations each way.
        scale: f64,
    },
}

impl ErrorBar {
    /// seaborn's default: a 95% bootstrap interval from 1000 resamples (seed 0 here).
    pub const CI95: ErrorBar = ErrorBar::Ci { level: 95.0, n_boot: 1000, seed: 0 };
    /// One standard deviation each way.
    pub const SD: ErrorBar = ErrorBar::Sd { scale: 1.0 };
}

impl Default for ErrorBar {
    fn default() -> ErrorBar {
        ErrorBar::CI95
    }
}

/// A mean and its error bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// The mean.
    pub value: f64,
    /// How many finite values it is of.
    pub n: usize,
    /// The error bar's low and high ends; `None` without one, or where one value has no
    /// standard deviation.
    pub interval: Option<(f64, f64)>,
}

/// The mean of the finite `values` with its error bar.
pub fn mean_estimate(values: &[f64], error: ErrorBar) -> Result<Estimate, StatError> {
    let data = finite(values);
    let value = mean(&data).ok_or(StatError::TooFew { needed: 1, found: 0 })?;
    let interval = match error {
        ErrorBar::None => None,
        ErrorBar::Sd { scale } => {
            if !scale.is_finite() || scale < 0.0 {
                return Err(StatError::InvalidParameter("scale"));
            }
            let reach = |sd: f64| (saturate(value - scale * sd), saturate(value + scale * sd));
            variance(&data, 1).map(|v| reach(v.sqrt()))
        }
        ErrorBar::Ci { level, n_boot, seed } => {
            if !(level > 0.0 && level < 100.0) {
                return Err(StatError::InvalidParameter("level"));
            }
            if n_boot == 0 {
                return Err(StatError::InvalidParameter("n_boot"));
            }
            let mut boots = bootstrap_means(&data, n_boot, seed);
            boots.sort_by(f64::total_cmp);
            let tail = (100.0 - level) / 200.0;
            quantile(&boots, tail).zip(quantile(&boots, 1.0 - tail))
        }
    };
    Ok(Estimate { value, n: data.len(), interval })
}

/// The means of `n_boot` resamples of `data` (each as many values as `data`, drawn with
/// replacement) from a generator seeded with `seed`; empty when `data` is.
pub fn bootstrap_means(data: &[f64], n_boot: usize, seed: u64) -> Vec<f64> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut rng = SplitMix64::new(seed);
    let n = data.len();
    let mut sample = Vec::with_capacity(n);
    (0..n_boot)
        .map(|_| {
            sample.clear();
            sample.extend((0..n).map(|_| data.get(rng.below(n)).copied().unwrap_or(0.0)));
            mean(&sample).unwrap_or(0.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests_data::A;
    use super::*;

    // Reference: seaborn 0.13.2 EstimateAggregator("mean", ("ci", 95), n_boot=1000, seed=0) on
    // A: mean 10.3169, interval (9.2867, 11.5598); seeds 1 to 5 put the ends between 9.152 and
    // 9.247 and between 11.360 and 11.475, so seaborn's own seeds move them by up to 0.2. A
    // different generator is held to 0.25 of seaborn's ends (the interval is 2.3 wide).
    #[test]
    fn the_bootstrap_interval_is_seaborn_s_within_monte_carlo_error() {
        let e = mean_estimate(&A, ErrorBar::CI95).expect("A has 30 values");
        assert!((e.value - 10.316899999999999).abs() < 1e-12);
        assert_eq!(e.n, 30);
        let (low, high) = e.interval.expect("a CI bar has an interval");
        assert!((low - 9.286685833333335).abs() < 0.25, "{low}");
        assert!((high - 11.559752499999997).abs() < 0.25, "{high}");
        assert_eq!(mean_estimate(&A, ErrorBar::CI95), Ok(e), "the same seed, the same interval");
        let other = mean_estimate(&A, ErrorBar::Ci { level: 95.0, n_boot: 1000, seed: 1 }).expect("A has 30 values");
        assert_ne!(other.interval, e.interval);
    }

    // On a large sample the bootstrap percentile interval of the mean tends to the normal one,
    // mean ± 1.95996 σ/√n (σ with no degree of freedom taken, as the bootstrap's own).
    #[test]
    fn on_a_large_sample_the_interval_tends_to_the_normal_one() {
        let mut rng = SplitMix64::new(99);
        let uniform = |rng: &mut SplitMix64| (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        let data: Vec<f64> = (0..2000)
            .map(|_| {
                let (u, v) = (uniform(&mut rng).max(1e-300), uniform(&mut rng));
                5.0 + 2.0 * (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
            })
            .collect();
        let e = mean_estimate(&data, ErrorBar::CI95).expect("2000 values");
        let half = 1.959963984540054 * variance(&data, 0).expect("2000 values").sqrt() / (data.len() as f64).sqrt();
        let (low, high) = e.interval.expect("a CI bar has an interval");
        assert!(((e.value - low) / half - 1.0).abs() < 0.15, "{} vs {half}", e.value - low);
        assert!(((high - e.value) / half - 1.0).abs() < 0.15, "{} vs {half}", high - e.value);
    }

    // Reference: seaborn 0.13.2 EstimateAggregator("mean", "sd") on A: (7.14870399041151,
    // 13.485096009588487).
    #[test]
    fn the_sd_bar_matches_seaborn() {
        let (low, high) =
            mean_estimate(&A, ErrorBar::SD).expect("A has 30 values").interval.expect("A has more than one value");
        assert!((low - 7.14870399041151).abs() < 1e-12 && (high - 13.485096009588487).abs() < 1e-12);
        let two = mean_estimate(&A, ErrorBar::Sd { scale: 2.0 })
            .expect("A has 30 values")
            .interval
            .expect("A has more than one value");
        assert!((two.1 - two.0 - 2.0 * (high - low)).abs() < 1e-12);
    }

    #[test]
    fn small_or_bad_input_is_an_answer_or_an_error() {
        assert_eq!(mean_estimate(&[], ErrorBar::CI95), Err(StatError::TooFew { needed: 1, found: 0 }));
        assert_eq!(
            mean_estimate(&[f64::NAN, 2.0], ErrorBar::CI95).expect("one value is finite").interval,
            Some((2.0, 2.0))
        );
        assert_eq!(mean_estimate(&[2.0], ErrorBar::SD).expect("one value").interval, None, "one value has no sd");
        assert_eq!(mean_estimate(&[2.0, 4.0], ErrorBar::None).expect("two values").interval, None);
        let bad = |error| mean_estimate(&A, error).err();
        assert_eq!(bad(ErrorBar::Ci { level: 100.0, n_boot: 10, seed: 0 }), Some(StatError::InvalidParameter("level")));
        assert_eq!(bad(ErrorBar::Ci { level: 95.0, n_boot: 0, seed: 0 }), Some(StatError::InvalidParameter("n_boot")));
        assert_eq!(bad(ErrorBar::Sd { scale: -1.0 }), Some(StatError::InvalidParameter("scale")));
        assert!(bootstrap_means(&[], 10, 0).is_empty());
    }
}
