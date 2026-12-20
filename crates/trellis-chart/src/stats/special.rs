//! Special functions the statistics need: the log-gamma function, the regularized incomplete
//! beta and upper gamma functions, Student's t distribution and, for many degrees of freedom,
//! the normal one.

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

/// The mass of Student's t distribution with `df` degrees of freedom past `t` (`t >= 0`):
/// half the regularized incomplete beta function at `df / (df + t²)`, taken directly rather
/// than as one minus the distribution function, so a small tail keeps its digits.
fn student_t_tail(t: f64, df: f64) -> f64 {
    0.5 * incomplete_beta(df / (df + t * t), df / 2.0, 0.5)
}

/// Degrees of freedom from which Student's t quantile is worked out from the normal one
/// ([`large_df_quantile`]): there the incomplete beta function's `1 - x` and its gamma
/// functions of `df / 2` lose the digits the quantile needs, while the expansion's first
/// omitted term is below 1e-20.
const NORMAL_DF: f64 = 1e5;

/// The `p`-quantile of Student's t distribution with `df` degrees of freedom (scipy's
/// `t.ppf(p, df)`); `None` unless `p` is strictly between 0 and 1 and `df` positive and finite.
/// Found by bisection on the distribution function, to about 1e-12 relative; from 1e5 degrees
/// of freedom on, from the normal quantile by the Cornish–Fisher expansion, as precise.
pub fn student_t_quantile(p: f64, df: f64) -> Option<f64> {
    if !(p > 0.0 && p < 1.0 && df > 0.0 && df.is_finite()) {
        return None;
    }
    if p == 0.5 {
        return Some(0.0);
    }
    let tail = p.min(1.0 - p);
    let t = if df >= NORMAL_DF { large_df_quantile(tail, df) } else { bisected_quantile(tail, df)? };
    Some(if p > 0.5 { t } else { -t })
}

/// The positive t with a `tail` (below one half) of Student's t distribution with `df`
/// degrees of freedom past it, by bisection on [`student_t_tail`].
fn bisected_quantile(tail: f64, df: f64) -> Option<f64> {
    let mut high = 1.0;
    while student_t_tail(high, df) > tail {
        high *= 2.0;
        if high > 1e300 {
            return None;
        }
    }
    let mut low = 0.0;
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if student_t_tail(mid, df) > tail {
            low = mid;
        } else {
            high = mid;
        }
        if high - low <= 1e-14 * high {
            break;
        }
    }
    Some(0.5 * (low + high))
}

/// The positive t with a `tail` (below one half) of Student's t distribution past it, for
/// `df` of at least [`NORMAL_DF`]: the normal quantile `z` corrected by the Cornish–Fisher
/// expansion's first four terms in `1 / df` (Abramowitz and Stegun 26.7.5).
fn large_df_quantile(tail: f64, df: f64) -> f64 {
    let z = normal_upper_quantile(tail);
    let z2 = z * z;
    let g1 = z * (z2 + 1.0) / 4.0;
    let g2 = z * ((5.0 * z2 + 16.0) * z2 + 3.0) / 96.0;
    let g3 = z * (((3.0 * z2 + 19.0) * z2 + 17.0) * z2 - 15.0) / 384.0;
    let g4 = z * ((((79.0 * z2 + 776.0) * z2 + 1482.0) * z2 - 1920.0) * z2 - 945.0) / 92160.0;
    z + (g1 + (g2 + (g3 + g4 / df) / df) / df) / df
}

/// The standard normal distribution's mass past `t` (`t >= 0`): half the regularized upper
/// incomplete gamma function `Q(1/2, t² / 2)`.
fn normal_tail(t: f64) -> f64 {
    0.5 * upper_gamma_half(t * t / 2.0)
}

/// The positive z with a `tail` (strictly between 0 and one half) of the standard normal
/// distribution past it, by bisection on [`normal_tail`].
fn normal_upper_quantile(tail: f64) -> f64 {
    let mut high = 1.0;
    // The tail past 40 is below the least f64: no tail asked for lies there.
    while normal_tail(high) > tail && high < 64.0 {
        high *= 2.0;
    }
    let mut low = 0.0;
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if normal_tail(mid) > tail {
            low = mid;
        } else {
            high = mid;
        }
        if high - low <= 1e-15 * high {
            break;
        }
    }
    0.5 * (low + high)
}

/// The regularized upper incomplete gamma function `Q(1/2, x)` for `x >= 0`: one minus its
/// series below `x = 1.5`, its continued fraction (by Lentz's method) above.
fn upper_gamma_half(x: f64) -> f64 {
    const A: f64 = 0.5;
    const TINY: f64 = 1e-300;
    const EPSILON: f64 = 1e-16;
    if x <= 0.0 {
        return 1.0;
    }
    let front = (-x + A * x.ln() - ln_gamma(A)).exp();
    if x < A + 1.0 {
        let (mut term, mut sum) = (1.0 / A, 1.0 / A);
        for n in 1..=500 {
            term *= x / (A + f64::from(n));
            sum += term;
            if term.abs() < sum.abs() * EPSILON {
                break;
            }
        }
        return 1.0 - sum * front;
    }
    let guard = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut b = x + 1.0 - A;
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / b;
    let mut result = d;
    for i in 1..=500 {
        let i = f64::from(i);
        let an = -i * (i - A);
        b += 2.0;
        d = 1.0 / guard(an * d + b);
        c = guard(b + an / c);
        let step = d * c;
        result *= step;
        if (step - 1.0).abs() < EPSILON {
            break;
        }
    }
    front * result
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

    // Reference: scipy 1.18 scipy.stats.t.ppf at 0.975, 0.995, 1e-10 and 1e-300, either side
    // of the switch to the normal quantile and far past it.
    #[test]
    fn t_quantiles_at_many_degrees_of_freedom_match_scipy() {
        for (df, want) in [
            (5e4, [1.9600114310936798, 2.575927638034875, -6.362660054437334, -37.30297819487886]),
            (99999.0, [1.9599877077718442, 2.575878470400052, -6.362000426439518, -37.17467194488096]),
            (1e5, [1.9599877075346095, 2.575878469908375, -6.362000419843692, -37.17467066546622]),
            (1e6, [1.959966356814107, 2.5758342201053344, -6.361406848876743, -37.05982087277439]),
            (1e9, [1.959963986912325, 2.5758293084654484, -6.3613409683499444, -37.04710902029409]),
            (1e13, [1.9599639845402912, 2.575829303549392, -6.361340902410651, -37.04709630063329]),
            (1e16, [1.9599639845400543, 2.5758293035489013, -6.361340902404063, -37.04709629936247]),
            (1e20, [1.9599639845400538, 2.575829303548901, -6.361340902404057, -37.04709629936121]),
            (1e300, [1.9599639845400538, 2.575829303548901, -6.361340902404057, -37.04709629936121]),
        ] {
            for (p, want) in [0.975, 0.995, 1e-10, 1e-300].into_iter().zip(want) {
                let got = student_t_quantile(p, df).expect("p in (0, 1) and df positive");
                assert!((got - want).abs() < 1e-10 * want.abs(), "df {df:e} p {p:e}: {got} vs {want}");
            }
        }
        // The least subnormal has one significant digit: its quantile is only near scipy's
        // (-38.4674).
        let least = student_t_quantile(5e-324, f64::MAX).expect("p in (0, 1) and df positive");
        assert!(least.is_finite() && (least + 38.467405617144344).abs() < 0.01, "{least}");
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
