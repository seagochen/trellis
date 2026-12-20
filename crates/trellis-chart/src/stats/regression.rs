//! Straight-line fits with a confidence band, for seaborn `regplot`-like charts (order 1).
//!
//! The line is the least-squares fit. seaborn's band is the percentile interval of the fitted
//! lines of 1000 bootstrap resamples, evaluated at 100 points over the data's range; here it is
//! the exact band of the mean response from Student's t, `ŷ ± t(1 - α/2, n - 2) · s ·
//! √(1/n + (x - x̄)² / Sxx)`, which needs no resampling and is the same on every run. For
//! well-behaved data the two agree closely: on the reference sample (40 points, normal noise)
//! the bootstrap band's half-width is 0.89 to 1.03 times this one's. With heavy tails or
//! unequal noise the bootstrap's would be wider.

use super::{StatError, extent, linspace, mean, root_mean_square, student_t_quantile};

/// A least-squares line and what its band needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearFit {
    /// Where the line crosses x = 0.
    pub intercept: f64,
    /// Its slope.
    pub slope: f64,
    /// How many pairs it is fitted to.
    pub n: usize,
    /// The mean of x.
    pub x_mean: f64,
    /// The sum of squared deviations of x from its mean.
    pub sxx: f64,
    /// The residuals' standard deviation (two degrees of freedom taken); `NaN` with two pairs.
    pub residual_sd: f64,
    /// The least and greatest x.
    pub x_range: (f64, f64),
}

/// A fitted line and its band, sampled at points over x.
#[derive(Clone, Debug, PartialEq)]
pub struct RegressionCurve {
    /// The points along x, ascending.
    pub x: Vec<f64>,
    /// The line at each point.
    pub y: Vec<f64>,
    /// The band's low edge at each point.
    pub low: Vec<f64>,
    /// The band's high edge at each point.
    pub high: Vec<f64>,
}

/// The least-squares line through the pairs of `x` and `y` where both are finite (rows past the
/// shorter are ignored); it needs two pairs and x that varies. A line steeper than the largest
/// `f64` (y spanning more than `f64::MAX` over one unit of x) has an infinite slope and
/// intercept: it cannot be drawn, and a chart leaves it out.
pub fn linear_fit(x: &[f64], y: &[f64]) -> Result<LinearFit, StatError> {
    let (xs, ys): (Vec<f64>, Vec<f64>) =
        x.iter().zip(y).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (*a, *b)).unzip();
    let n = xs.len();
    if n < 2 {
        return Err(StatError::TooFew { needed: 2, found: n });
    }
    let x_mean = mean(&xs).unwrap_or(0.0);
    let y_mean = mean(&ys).unwrap_or(0.0);
    let sxx: f64 = xs.iter().map(|a| (a - x_mean).powi(2)).sum();
    if !(sxx > 0.0 && sxx.is_finite()) {
        return Err(StatError::ZeroVariance);
    }
    let sxy: f64 = xs.iter().zip(&ys).map(|(a, b)| (a - x_mean) * (b - y_mean)).sum();
    let slope = sxy / sxx;
    let intercept = y_mean - slope * x_mean;
    let residuals: Vec<f64> = xs.iter().zip(&ys).map(|(a, b)| b - intercept - slope * a).collect();
    let residual_sd = if n > 2 { root_mean_square(&residuals, (n - 2) as f64) } else { f64::NAN };
    let x_range = extent(&xs).unwrap_or((x_mean, x_mean));
    Ok(LinearFit { intercept, slope, n, x_mean, sxx, residual_sd, x_range })
}

impl LinearFit {
    /// The line at `x`.
    pub fn predict(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }

    /// The half-width of the `level`-percent band of the mean response at `x`; it needs three
    /// pairs and `level` strictly between 0 and 100.
    pub fn half_width(&self, x: f64, level: f64) -> Result<f64, StatError> {
        if !(level > 0.0 && level < 100.0) {
            return Err(StatError::InvalidParameter("level"));
        }
        if self.n < 3 {
            return Err(StatError::TooFew { needed: 3, found: self.n });
        }
        let t =
            student_t_quantile(0.5 + level / 200.0, (self.n - 2) as f64).ok_or(StatError::InvalidParameter("level"))?;
        let n = self.n as f64;
        Ok(t * self.residual_sd * (1.0 / n + (x - self.x_mean).powi(2) / self.sxx).sqrt())
    }

    /// The line alone at `points` evenly spaced points over the data's x range: x and the line
    /// there. Two pairs have a line but no band ([`LinearFit::curve`]).
    pub fn line(&self, points: usize) -> Result<(Vec<f64>, Vec<f64>), StatError> {
        if points == 0 {
            return Err(StatError::InvalidParameter("points"));
        }
        let x = linspace(self.x_range.0, self.x_range.1, points);
        let y = x.iter().map(|v| self.predict(*v)).collect();
        Ok((x, y))
    }

    /// The line and its `level`-percent band at `points` evenly spaced points over the data's x
    /// range (seaborn: 100 points, 95%); the band needs three pairs ([`LinearFit::half_width`]).
    pub fn curve(&self, points: usize, level: f64) -> Result<RegressionCurve, StatError> {
        let (x, y) = self.line(points)?;
        let half = x.iter().map(|v| self.half_width(*v, level)).collect::<Result<Vec<f64>, StatError>>()?;
        let low = y.iter().zip(&half).map(|(y, h)| y - h).collect();
        let high = y.iter().zip(&half).map(|(y, h)| y + h).collect();
        Ok(RegressionCurve { x, y, low, high })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f64; 40] = [
        -0.038, -0.024, 0.047, 0.763, 1.273, 0.935, 1.123, 1.895, 2.024, 2.599, 2.671, 3.234, 2.8, 3.4, 3.499, 4.043,
        4.305, 4.364, 4.908, 4.959, 5.01, 5.402, 5.676, 5.818, 6.13, 6.317, 6.801, 6.993, 7.206, 7.583, 7.974, 7.925,
        8.39, 8.975, 8.126, 8.925, 9.496, 9.477, 9.31, 10.652,
    ];
    const Y: [f64; 40] = [
        2.282, 0.549, 2.783, 3.942, 3.602, 1.557, 2.503, 2.761, 1.354, 5.099, 5.504, 3.513, 5.875, 5.974, 3.745, 2.955,
        4.387, 4.871, 5.208, 3.962, 5.174, 6.316, 7.701, 6.645, 7.691, 6.075, 6.842, 5.116, 8.178, 7.551, 6.618, 7.491,
        9.911, 10.216, 10.097, 9.584, 10.041, 10.191, 7.122, 12.708,
    ];

    // Reference: scipy 1.18 linregress(X, Y); the t band from scipy.stats.t.ppf(0.975, 38) at
    // seaborn 0.13.2 regplot's grid (100 points over X's range), points 0, 25, 50, 75, 99.
    #[test]
    fn the_line_and_band_match_scipy() {
        let fit = linear_fit(&X, &Y).expect("X and Y vary");
        assert!((fit.slope - 0.8371730257473247).abs() < 1e-12);
        assert!((fit.intercept - 1.6362671426915796).abs() < 1e-12);
        let curve = fit.curve(100, 95.0).expect("40 points and a valid level");
        let idx = [0, 25, 50, 75, 99];
        let grid = [-0.038, 2.6614949494949496, 5.3609898989898985, 8.060484848484847, 10.652];
        let low = [0.8117689561321282, 3.3483333654059284, 5.715018548551815, 7.8080761242956624, 9.695009870225983];
        let high = [2.3971401792942357, 4.380464479737051, 6.533668006307777, 8.960499140280545, 11.412658555678169];
        for (k, i) in idx.into_iter().enumerate() {
            assert!((curve.x[i] - grid[k]).abs() < 1e-12);
            assert!((curve.low[i] - low[k]).abs() < 1e-9, "{i}");
            assert!((curve.high[i] - high[k]).abs() < 1e-9, "{i}");
        }
    }

    // Reference: seaborn 0.13.2 _RegressionPlotter(X, Y, ci=95, n_boot=1000, seed=0)
    // .fit_regression: the bootstrap band at the same points. Its half-width is 0.89 to 1.03
    // times the t band's over the 100 points; held here to within 15% at these five.
    #[test]
    fn the_t_band_is_close_to_seaborn_s_bootstrap_band() {
        let fit = linear_fit(&X, &Y).expect("X and Y vary");
        let curve = fit.curve(100, 95.0).expect("40 points and a valid level");
        let boot_low =
            [0.8452742326834456, 3.3723667802012853, 5.687061557619543, 7.765541698824673, 9.595168624832443];
        let boot_high =
            [2.3229739087921444, 4.305177086451643, 6.491272229732131, 8.937007167644465, 11.368855915190993];
        for (k, i) in [0, 25, 50, 75, 99].into_iter().enumerate() {
            let ours = (curve.high[i] - curve.low[i]) / 2.0;
            let theirs = (boot_high[k] - boot_low[k]) / 2.0;
            assert!((theirs / ours - 1.0).abs() < 0.15, "{i}: {theirs} vs {ours}");
            let centre = (boot_high[k] + boot_low[k]) / 2.0;
            assert!((centre - curve.y[i]).abs() < 0.15 * ours, "{i}: centres");
        }
    }

    #[test]
    fn degenerate_fits_are_errors() {
        assert_eq!(linear_fit(&[1.0], &[2.0]), Err(StatError::TooFew { needed: 2, found: 1 }));
        assert_eq!(linear_fit(&[1.0, f64::NAN], &[2.0, 3.0]), Err(StatError::TooFew { needed: 2, found: 1 }));
        assert_eq!(linear_fit(&[2.0, 2.0, 2.0], &[1.0, 2.0, 3.0]), Err(StatError::ZeroVariance));
        let two = linear_fit(&[0.0, 1.0], &[1.0, 3.0]).expect("two distinct x");
        assert_eq!((two.slope, two.intercept, two.predict(2.0)), (2.0, 1.0, 5.0));
        assert_eq!(two.curve(10, 95.0), Err(StatError::TooFew { needed: 3, found: 2 }));
        let fit = linear_fit(&X, &Y).expect("X and Y vary");
        assert_eq!(fit.curve(0, 95.0), Err(StatError::InvalidParameter("points")));
        assert_eq!(fit.half_width(1.0, 100.0), Err(StatError::InvalidParameter("level")));
        let exact = linear_fit(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]).expect("three distinct x");
        assert_eq!(exact.half_width(1.0, 95.0), Ok(0.0), "points on a line: no band");
    }
}
