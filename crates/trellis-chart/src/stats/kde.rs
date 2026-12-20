//! Gaussian kernel density estimates, as seaborn's `kdeplot` makes them from scipy's
//! `gaussian_kde`.
//!
//! The kernel's standard deviation (the bandwidth) is the sample's (one degree of freedom
//! taken) times Scott's factor `n^(-1/5)` times `bw_adjust`. The curve is evaluated at
//! `gridsize` evenly spaced points from the least value less `cut` bandwidths to the greatest
//! plus `cut` bandwidths. Fewer than two values, or values that do not vary, have no density:
//! seaborn skips them with a warning, here they are a [`StatError`].

use super::{StatError, extent, finite, linspace, saturate, variance};

/// How to estimate a density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KdeOptions {
    /// The bandwidth's multiple of Scott's: below one follows the data more closely.
    pub bw_adjust: f64,
    /// How many bandwidths the curve reaches past the extreme values.
    pub cut: f64,
    /// How many points the curve is evaluated at.
    pub gridsize: usize,
}

impl KdeOptions {
    /// seaborn `kdeplot`'s defaults: bandwidth as Scott's, cut 3, 200 points.
    pub const KDEPLOT: KdeOptions = KdeOptions { bw_adjust: 1.0, cut: 3.0, gridsize: 200 };
    /// seaborn `violinplot`'s defaults: bandwidth as Scott's, cut 2, 100 points.
    pub const VIOLIN: KdeOptions = KdeOptions { bw_adjust: 1.0, cut: 2.0, gridsize: 100 };
}

impl Default for KdeOptions {
    fn default() -> KdeOptions {
        KdeOptions::KDEPLOT
    }
}

/// A density curve: where it is evaluated and its value there.
#[derive(Clone, Debug, PartialEq)]
pub struct Density {
    /// The kernel's standard deviation.
    pub bandwidth: f64,
    /// The points, ascending.
    pub support: Vec<f64>,
    /// The density at each point.
    pub density: Vec<f64>,
}

/// The kernel density estimate of the finite `values`.
pub fn kde(values: &[f64], options: KdeOptions) -> Result<Density, StatError> {
    if !(options.bw_adjust.is_finite() && options.bw_adjust > 0.0) {
        return Err(StatError::InvalidParameter("bw_adjust"));
    }
    if !(options.cut.is_finite() && options.cut >= 0.0) {
        return Err(StatError::InvalidParameter("cut"));
    }
    if options.gridsize == 0 {
        return Err(StatError::InvalidParameter("gridsize"));
    }
    let data = finite(values);
    let bandwidth = scott_bandwidth(&data)? * options.bw_adjust;
    let (low, high) = extent(&data).ok_or(StatError::TooFew { needed: 2, found: 0 })?;
    // Held within the finite numbers: a cut past values near `f64::MAX` would overflow.
    let reach = bandwidth * options.cut;
    let support = linspace(saturate(low - reach), saturate(high + reach), options.gridsize);
    let density = support.iter().map(|x| gaussian_density(&data, bandwidth, *x)).collect();
    Ok(Density { bandwidth, support, density })
}

/// Scott's bandwidth for finite `data`: its standard deviation (one degree of freedom taken)
/// times `n^(-1/5)`.
pub fn scott_bandwidth(data: &[f64]) -> Result<f64, StatError> {
    if data.len() < 2 {
        return Err(StatError::TooFew { needed: 2, found: data.len() });
    }
    let sd = variance(data, 1).map(f64::sqrt).unwrap_or(0.0);
    if !(sd.is_finite() && sd > 0.0) {
        return Err(StatError::ZeroVariance);
    }
    Ok(sd * (data.len() as f64).powf(-0.2))
}

/// The mean of normal densities of standard deviation `bandwidth` centred on `data`, at `x`.
fn gaussian_density(data: &[f64], bandwidth: f64, x: f64) -> f64 {
    let norm = 1.0 / (bandwidth * (2.0 * std::f64::consts::PI).sqrt() * data.len() as f64);
    data.iter().map(|v| (-0.5 * ((x - v) / bandwidth).powi(2)).exp()).sum::<f64>() * norm
}

#[cfg(test)]
mod tests {
    use super::super::tests_data::A;
    use super::*;

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs()
    }

    // Reference: seaborn 0.13.2 seaborn._statistics.KDE (scipy 1.18 gaussian_kde underneath)
    // on A; density at grid points 0, 50, 100, 150 and 199.
    #[test]
    fn densities_match_seaborn_kdeplot() {
        for (adjust, bandwidth, first, last, at) in [
            (
                1.0,
                1.604677605277804,
                0.45696718416658744,
                21.417032815833416,
                [
                    0.00016923096378252498, 0.06826701978850468, 0.10277365268016198, 0.028908221073979404,
                    0.0001182818703771382,
                ],
            ),
            (
                0.5,
                0.802338802638902,
                2.8639835920832937,
                19.01001640791671,
                [
                    0.00020358073052692218, 0.10182525716686511, 0.12294778998365322, 0.03196474122421718,
                    0.00019607393926878604,
                ],
            ),
        ] {
            let d = kde(&A, KdeOptions { bw_adjust: adjust, ..KdeOptions::KDEPLOT }).expect("A has spread");
            assert!(close(d.bandwidth, bandwidth, 1e-12));
            assert_eq!(d.support.len(), 200);
            assert!(close(d.support[0], first, 1e-12) && close(d.support[199], last, 1e-12));
            for (i, want) in [0, 50, 100, 150, 199].into_iter().zip(at) {
                assert!(close(d.density[i], want, 1e-9), "{i}: {} vs {want}", d.density[i]);
            }
        }
    }

    #[test]
    fn the_curve_integrates_to_about_one_and_degenerate_data_is_an_error() {
        let d = kde(&A, KdeOptions::KDEPLOT).expect("A has spread");
        let step = d.support[1] - d.support[0];
        let area: f64 = d.density.iter().sum::<f64>() * step;
        assert!((area - 1.0).abs() < 0.01, "{area}");
        assert_eq!(kde(&[1.0], KdeOptions::KDEPLOT), Err(StatError::TooFew { needed: 2, found: 1 }));
        assert_eq!(
            kde(&[f64::NAN, 1.0, f64::INFINITY], KdeOptions::KDEPLOT),
            Err(StatError::TooFew { needed: 2, found: 1 })
        );
        assert_eq!(kde(&[3.0, 3.0, 3.0], KdeOptions::KDEPLOT), Err(StatError::ZeroVariance));
        assert_eq!(
            kde(&A, KdeOptions { gridsize: 0, ..KdeOptions::KDEPLOT }),
            Err(StatError::InvalidParameter("gridsize"))
        );
        assert_eq!(
            kde(&A, KdeOptions { bw_adjust: 0.0, ..KdeOptions::KDEPLOT }),
            Err(StatError::InvalidParameter("bw_adjust"))
        );
        assert_eq!(
            kde(&A, KdeOptions { cut: f64::NAN, ..KdeOptions::KDEPLOT }),
            Err(StatError::InvalidParameter("cut"))
        );
        assert_eq!(kde(&A, KdeOptions { gridsize: 1, ..KdeOptions::KDEPLOT }).map(|d| d.support.len()), Ok(1));
    }
}
