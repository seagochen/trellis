//! Special functions the statistics need: the log-gamma function, the regularized incomplete
//! beta function and Student's t distribution.

/// The natural log of the gamma function for `x > 0` (Lanczos' approximation, g = 7, nine
/// terms; reflected below one half). Relative error about 1e-15.
fn ln_gamma(x: f64) -> f64 {
    const G: f64 = 7.0;
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        let pi = std::f64::consts::PI;
        return (pi / (pi * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut sum = COEFFICIENTS[0];
    for (i, c) in COEFFICIENTS.iter().enumerate().skip(1) {
        sum += c / (x + i as f64);
    }
    let t = x + G + 0.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// The regularized incomplete beta function `I_x(a, b)` for `a, b > 0` and `x` in 0 to 1,
/// from its continued fraction (evaluated by Lentz's method), on the side where it converges
/// fast.
fn incomplete_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - incomplete_beta(1.0 - x, b, a);
    }
    let log_front = a * x.ln() + b * (1.0 - x).ln() - (ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b));
    log_front.exp() * beta_fraction(x, a, b) / a
}

/// The continued fraction of the incomplete beta function, by Lentz's method.
fn beta_fraction(x: f64, a: f64, b: f64) -> f64 {
    const TINY: f64 = 1e-300;
    const EPSILON: f64 = 1e-16;
    let guard = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut c = 1.0;
    let mut d = 1.0 / guard(1.0 - (a + b) * x / (a + 1.0));
    let mut result = d;
    for m in 1..=500 {
        let m = f64::from(m);
        // The even step, then the odd one.
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / guard(1.0 + even * d);
        c = guard(1.0 + even / c);
        result *= d * c;
        let odd = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / guard(1.0 + odd * d);
        c = guard(1.0 + odd / c);
        let step = d * c;
        result *= step;
        if (step - 1.0).abs() < EPSILON {
            break;
        }
    }
    result
}

/// Student's t distribution's cumulative probability at `t` with `df` degrees of freedom.
fn student_t_cdf(t: f64, df: f64) -> f64 {
    let tail = 0.5 * incomplete_beta(df / (df + t * t), df / 2.0, 0.5);
    if t > 0.0 { 1.0 - tail } else { tail }
}

/// The `p`-quantile of Student's t distribution with `df` degrees of freedom (scipy's
/// `t.ppf(p, df)`); `None` unless `p` is strictly between 0 and 1 and `df` positive and finite.
/// Found by bisection on the distribution function, to about 1e-12 relative.
pub fn student_t_quantile(p: f64, df: f64) -> Option<f64> {
    if !(p > 0.0 && p < 1.0 && df > 0.0 && df.is_finite()) {
        return None;
    }
    if p == 0.5 {
        return Some(0.0);
    }
    let upper = p.max(1.0 - p);
    let mut high = 1.0;
    while student_t_cdf(high, df) < upper {
        high *= 2.0;
        if high > 1e300 {
            return None;
        }
    }
    let mut low = 0.0;
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if student_t_cdf(mid, df) < upper {
            low = mid;
        } else {
            high = mid;
        }
        if high - low <= 1e-14 * high {
            break;
        }
    }
    let t = 0.5 * (low + high);
    Some(if p > 0.5 { t } else { -t })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference: scipy 1.18 scipy.stats.t.ppf.
    #[test]
    fn t_quantiles_match_scipy() {
        for (df, want) in [
            (1.0, 12.706204736174694),
            (2.0, 4.302652729749462),
            (3.0, 3.1824463052837078),
            (5.0, 2.5705818356363146),
            (10.0, 2.228138851986274),
            (28.0, 2.0484071417952454),
            (38.0, 2.0243941639119694),
            (100.0, 1.9839715185235518),
            (1000.0, 1.9623390808264083),
        ] {
            let got = student_t_quantile(0.975, df).expect("p in (0, 1) and df positive");
            assert!((got - want).abs() < 1e-10 * want, "df {df}: {got} vs {want}");
        }
        let got = student_t_quantile(0.995, 7.0).expect("p in (0, 1) and df positive");
        assert!((got - 3.4994832973504924).abs() < 1e-10);
        let got = student_t_quantile(0.9, 4.0).expect("p in (0, 1) and df positive");
        assert!((got - 1.533206274058944).abs() < 1e-10);
        assert_eq!(student_t_quantile(0.025, 10.0).map(|t| (t + 2.228138851986274).abs() < 1e-10), Some(true));
        assert_eq!(student_t_quantile(0.5, 3.0), Some(0.0));
        for (p, df) in [(0.0, 3.0), (1.0, 3.0), (f64::NAN, 3.0), (0.9, 0.0), (0.9, f64::INFINITY)] {
            assert_eq!(student_t_quantile(p, df), None);
        }
    }

    #[test]
    fn gamma_and_beta_at_known_points() {
        assert!((ln_gamma(5.0) - 24.0f64.ln()).abs() < 1e-13);
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-13);
        assert!((ln_gamma(0.25) - 1.2880225246980774).abs() < 1e-12);
        assert!((incomplete_beta(0.3, 1.0, 1.0) - 0.3).abs() < 1e-14);
        assert!((incomplete_beta(0.5, 2.5, 2.5) - 0.5).abs() < 1e-14);
        assert_eq!((incomplete_beta(0.0, 2.0, 3.0), incomplete_beta(1.0, 2.0, 3.0)), (0.0, 1.0));
    }
}
