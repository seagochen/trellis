//! Axis ticks: where a numeric axis puts its ticks ([`nice_ticks`]) and how a chart writes its
//! numbers ([`TickFormat`]). A categorical axis has a tick a level, its label cut to its band's
//! width as drawn.
//!
//! Numeric ticks are "nice numbers" with loose labelling: the step is 1, 2 or 5 × 10^k, the
//! first tick at or below the least value and the last at or above the greatest, so the ticks
//! span the data; among such steps the one whose tick count is nearest the target wins, the
//! count kept between two and the target plus two, and never past a thousand (a larger
//! target takes a larger step).
//!
//! Any numbers make ticks: ends are made finite, held within ±1e300 and ordered, and kept at
//! least 1e-300 apart, before any step is worked out, so no logarithm, power or count
//! overflows.

/// The largest magnitude an axis handles; beyond it values are clamped, so no step or tick
/// overflows.
const LIMIT: f64 = 1e300;
/// The narrowest span an axis handles: a narrower one (a subnormal span) is widened, so no
/// step underflows.
const SMALLEST: f64 = 1.0 / LIMIT;
/// How close to a whole number of steps a value may be and count as on it (in steps): absorbs
/// the rounding of decimal steps such as 0.1.
const SNAP: f64 = 1e-9;
/// The most ticks an axis has: a larger target takes a larger step, never a cut.
const MAX_TICKS: usize = 1_000;

/// A numeric axis's ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticks {
    /// The tick values, ascending, evenly spaced; the first and last are the axis's ends.
    pub values: Vec<f64>,
    /// The distance between ticks: 1, 2 or 5 × 10^`exponent`.
    pub step: f64,
    /// The power of ten of the step.
    pub exponent: i32,
}

impl Ticks {
    /// The axis's low end: the first tick.
    pub fn low(&self) -> f64 {
        self.values.first().copied().unwrap_or(0.0)
    }

    /// The axis's high end: the last tick.
    pub fn high(&self) -> f64 {
        self.values.last().copied().unwrap_or(1.0)
    }
}

/// Ticks spanning `low` to `high`, about `target` of them (at least two, at most `target + 2`
/// and a thousand; a target below two counts as two, one past 998 as 998). Ends in either
/// order; a non-finite end gives way to the other, both non-finite give 0 to 1; a single
/// value, or a span narrower than 1e-300, is widened 5% each way (±0.5 about a value too
/// small for that).
pub fn nice_ticks(low: f64, high: f64, target: usize) -> Ticks {
    let target = target.clamp(2, MAX_TICKS - 2);
    let (low, high) = span(low, high);
    let raw = (high - low) / target as f64;
    let base = raw.log10().floor() as i32;
    let coarsest = Candidate::new(low, high, 5.0, base + 2);
    let mut best: Option<(usize, f64, Candidate)> = None;
    for exponent in base - 1..=base + 2 {
        for multiple in [1.0, 2.0, 5.0] {
            let candidate = Candidate::new(low, high, multiple, exponent);
            let count = candidate.count();
            if count < 2 || count > target + 2 {
                continue;
            }
            let score = (count.abs_diff(target), candidate.extent());
            if best.as_ref().is_none_or(|(d, e, _)| score.0 < *d || (score.0 == *d && score.1 < *e)) {
                best = Some((score.0, score.1, candidate));
            }
        }
    }
    // The coarsest step has the fewest ticks, within the target plus two by the base's choice.
    best.map_or(coarsest, |(_, _, candidate)| candidate).ticks()
}

/// The ends as an axis can use them: finite, clamped, ascending. A zoomed window is kept to
/// these, so its width never overflows.
pub(crate) fn ends(low: f64, high: f64) -> (f64, f64) {
    let clamp = |v: f64| v.clamp(-LIMIT, LIMIT);
    match (low.is_finite(), high.is_finite()) {
        (true, true) => (clamp(low.min(high)), clamp(low.max(high))),
        (true, false) => (clamp(low), clamp(low)),
        (false, true) => (clamp(high), clamp(high)),
        (false, false) => (0.0, 1.0),
    }
}

/// The ends as nice ticks can span them ([`ends`]), and apart: by more than a trillionth of
/// their magnitude and [`SMALLEST`].
fn span(low: f64, high: f64) -> (f64, f64) {
    let (low, high) = ends(low, high);
    let magnitude = low.abs().max(high.abs());
    if high - low > (magnitude * 1e-12).max(SMALLEST) {
        return (low, high);
    }
    let centre = low / 2.0 + high / 2.0;
    let pad = centre.abs() * 0.05;
    let pad = if pad < SMALLEST { 0.5 } else { pad };
    (centre - pad, centre + pad)
}

/// A step of `multiple` × 10^`exponent` and the whole steps it puts at the ends.
struct Candidate {
    multiple: f64,
    exponent: i32,
    first: f64,
    last: f64,
}

impl Candidate {
    fn new(low: f64, high: f64, multiple: f64, exponent: i32) -> Candidate {
        let candidate = Candidate { multiple, exponent, first: 0.0, last: 0.0 };
        let first = (candidate.in_steps(low) + SNAP).floor();
        let last = (candidate.in_steps(high) - SNAP).ceil();
        Candidate { first, last: last.max(first + 1.0), ..candidate }
    }

    /// `value` in steps, dividing by a power of ten rather than multiplying by its inverse
    /// (exact for the decimal values people type).
    fn in_steps(&self, value: f64) -> f64 {
        scale(value, -self.exponent) / self.multiple
    }

    /// The value `steps` steps from zero.
    fn at(&self, steps: f64) -> f64 {
        scale(steps * self.multiple, self.exponent) + 0.0
    }

    fn count(&self) -> usize {
        let count = self.last - self.first + 1.0;
        if count.is_finite() && count < usize::MAX as f64 { count as usize } else { usize::MAX }
    }

    /// How far the ticks reach, in the axis's units: the tighter the better.
    fn extent(&self) -> f64 {
        self.at(self.last) - self.at(self.first)
    }

    /// Its ticks: as many as [`Candidate::count`], which the target keeps to [`MAX_TICKS`]
    /// (held there all the same, as a count past it would not fit in memory).
    fn ticks(&self) -> Ticks {
        let count = self.count().min(MAX_TICKS);
        let values = (0..count).map(|i| self.at(self.first + i as f64)).collect();
        Ticks { values, step: self.at(1.0), exponent: self.exponent }
    }
}

/// `value` × 10^`exponent`, dividing for a negative power. A power past [`POWER_STEP`] is
/// applied in steps, as `10^exponent` itself would overflow where the product does not (a
/// subnormal scaled to its own power); past [`POWER_REACH`] every finite value is already 0
/// or infinite, so the power is held there.
fn scale(value: f64, exponent: i32) -> f64 {
    let mut left = exponent.clamp(-POWER_REACH, POWER_REACH);
    let mut value = value;
    while left != 0 {
        let step = left.clamp(-POWER_STEP, POWER_STEP);
        value = if step >= 0 { value * 10f64.powi(step) } else { value / 10f64.powi(-step) };
        left -= step;
    }
    value
}

/// The largest power of ten [`scale`] applies in one step: `10^300` and its inverse are
/// normal `f64`s.
const POWER_STEP: i32 = 300;
/// The largest power of ten [`scale`] applies at all: from the least subnormal (about
/// 5e-324) to the largest `f64` (about 1.8e308) is less.
const POWER_REACH: i32 = 700;

/// The ticks of `low` to `high` that lie inside it, for a window or a colour bar whose ends are
/// not ticks: [`nice_ticks`] kept to the range (allowing for rounding), and where fewer than
/// two of them are left, the range's two ends themselves, so an axis always has two labels.
/// Ends in either order; an empty or non-finite range keeps what lies inside it.
pub(crate) fn ticks_within(low: f64, high: f64, target: usize) -> Ticks {
    let (low, high) = (low.min(high), low.max(high));
    let mut ticks = nice_ticks(low, high, target);
    let slack = (high - low) * SNAP;
    ticks.values.retain(|value| *value >= low - slack && *value <= high + slack);
    let span = high - low;
    if ticks.values.len() >= 2 || !(span.is_finite() && span > 0.0) {
        return ticks;
    }
    // One more digit than the span's own, so the two ends are written apart.
    Ticks { values: vec![low, high], step: span, exponent: span.log10().floor() as i32 - 1 }
}

/// Numbers from this magnitude up are written in scientific notation.
const SCIENTIFIC_FROM: f64 = 1e6;
/// Numbers whose last digit is below this power of ten are written in scientific notation.
const SCIENTIFIC_BELOW: i32 = -4;
/// The significant digits a value on its own is written with.
const VALUE_DIGITS: i32 = 4;
/// The most decimals a number is written with: past any `f64`'s own (the least subnormal is
/// about 5e-324).
const MAX_DECIMALS: usize = 340;

/// How a chart writes its numbers. An axis writes every tick with the same decimals, or every
/// tick in scientific notation when they are very large (a million or more) or their step very
/// small (below 10^-4); a value on its own, in a tooltip or a table cell, is written by the
/// same rule ([`TickFormat::for_value`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickFormat {
    /// Digits after the point (of the mantissa, in scientific notation).
    pub decimals: usize,
    /// The power of ten every tick is written with (`2.5e6`), or `None` for plain numbers.
    pub scientific: Option<i32>,
    /// Whether plain numbers group thousands with commas (`12,500`).
    pub thousands: bool,
}

impl TickFormat {
    /// The format for `ticks`: decimals as the step needs, scientific where plain numbers would
    /// be too long; thousands grouped when `thousands`.
    pub fn for_ticks(ticks: &Ticks, thousands: bool) -> TickFormat {
        let largest = ticks.values.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let scientific = (largest >= SCIENTIFIC_FROM || ticks.exponent < SCIENTIFIC_BELOW)
            .then(|| if largest > 0.0 { largest.log10().floor() as i32 } else { ticks.exponent });
        let shown = scientific.unwrap_or(0);
        // Saturating: a program's own `Ticks` may carry any exponent; `format` holds the decimals.
        let decimals = usize::try_from(shown.saturating_sub(ticks.exponent)).unwrap_or(0);
        TickFormat { decimals, scientific, thousands }
    }

    /// The format for `value` on its own (a tooltip's, a table cell's): up to four significant
    /// digits without trailing zeros, scientific by the axes' rule (a million or more, or below
    /// 10^-4); thousands not grouped, so the text reads back as a number (a table view sorts by
    /// it).
    pub fn for_value(value: f64) -> TickFormat {
        let plain = TickFormat { decimals: 0, scientific: None, thousands: false };
        if !value.is_finite() || value == 0.0 {
            return plain;
        }
        // The magnitude once rounded to its digits: 9.9996 is written 10.
        // Not past the largest `f64`, which rounds up beyond it.
        let rounded = format!("{:.*e}", (VALUE_DIGITS - 1) as usize, value)
            .parse::<f64>()
            .ok()
            .filter(|rounded| rounded.is_finite())
            .unwrap_or(value);
        let power = rounded.abs().log10().floor() as i32;
        let last = power - (VALUE_DIGITS - 1);
        let scientific = (rounded.abs() >= SCIENTIFIC_FROM || power < SCIENTIFIC_BELOW).then_some(power);
        let mut format =
            TickFormat { decimals: usize::try_from(scientific.unwrap_or(0) - last).unwrap_or(0), scientific, ..plain };
        while format.decimals > 0 && format.format(value).split('e').next().is_some_and(|digits| digits.ends_with('0'))
        {
            format.decimals -= 1;
        }
        format
    }

    /// `value` written in this format.
    pub fn format(&self, value: f64) -> String {
        if !value.is_finite() {
            return String::new();
        }
        // Held here, the one place decimals are written: a program's own format may ask any.
        let decimals = self.decimals.min(MAX_DECIMALS);
        match self.scientific {
            Some(power) if value != 0.0 => {
                format!("{:.*}e{power}", decimals, scale(value, power.saturating_neg()) + 0.0)
            }
            Some(_) => "0".to_owned(),
            None => {
                let text = format!("{:.*}", decimals, value + 0.0);
                if self.thousands { grouped(&text) } else { text }
            }
        }
    }
}

/// A plain number's integer digits grouped in threes with commas.
fn grouped(text: &str) -> String {
    let (sign, rest) = text.strip_prefix('-').map_or(("", text), |rest| ("-", rest));
    let (whole, fraction) = rest.split_once('.').map_or((rest, None), |(w, f)| (w, Some(f)));
    let mut out = String::with_capacity(text.len() + whole.len() / 3);
    out.push_str(sign);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_nice(step: f64, exponent: i32) -> bool {
        let multiple = scale(step, -exponent);
        [1.0, 2.0, 5.0].iter().any(|m| (multiple - m).abs() < 1e-9)
    }

    fn check(low: f64, high: f64, target: usize) {
        let ticks = nice_ticks(low, high, target);
        let n = ticks.values.len();
        let target = target.max(2);
        assert!(n >= 2 && n <= target + 2, "{low}..{high} target {target}: {n} ticks");
        let floor = target.saturating_sub(2).min(target * 2 / 5 + 1).max(2);
        assert!(n >= floor, "{low}..{high} target {target}: {n} ticks, fewer than {floor}");
        assert!(is_nice(ticks.step, ticks.exponent), "step {}", ticks.step);
        let (lo, hi) = (low.min(high), low.max(high));
        let slack = ticks.step * 1e-6;
        assert!(ticks.low() <= lo + slack && ticks.high() >= hi - slack, "{lo}..{hi} not covered by {ticks:?}");
        for pair in ticks.values.windows(2) {
            assert!(((pair[1] - pair[0]) / ticks.step - 1.0).abs() < 1e-6, "{ticks:?}");
        }
    }

    #[test]
    fn ticks_cover_the_data_with_nice_steps_and_about_the_target_count() {
        check(0.0, 10.0, 5);
        check(0.0, 100.0, 5);
        check(-3.7, 12.2, 6);
        check(0.001, 0.0093, 5);
        check(1e9, 1.3e9, 4);
        check(-1e-7, 1e-7, 5);
        check(17.0, 17.4, 3);
        // A deterministic sweep of ranges, magnitudes and targets.
        let mut state = 12345u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..5_000 {
            let magnitude = 10f64.powf(next() * 24.0 - 12.0);
            let low = (next() - 0.5) * magnitude * 10.0;
            let high = low + next() * magnitude;
            let target = 2 + (next() * 10.0) as usize;
            check(low, high, target);
        }
    }

    #[test]
    fn round_ranges_get_round_ticks() {
        assert_eq!(nice_ticks(0.0, 10.0, 5).values, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(nice_ticks(0.0, 1.0, 5).values, vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
        assert_eq!(nice_ticks(0.3, 0.7, 4).values, vec![0.2, 0.4, 0.6, 0.8]);
        assert_eq!(nice_ticks(-12.0, 37.0, 5).values, vec![-20.0, 0.0, 20.0, 40.0]);
        assert_eq!(nice_ticks(10.0, 0.0, 5), nice_ticks(0.0, 10.0, 5), "ends in either order");
    }

    #[test]
    fn degenerate_ranges_do_not_panic() {
        let single = nice_ticks(5.0, 5.0, 5);
        assert!(single.low() < 5.0 && single.high() > 5.0, "{single:?}");
        let zero = nice_ticks(0.0, 0.0, 5);
        assert!(zero.low() <= -0.5 && zero.high() >= 0.5);
        assert_eq!(nice_ticks(f64::NAN, f64::NAN, 5), nice_ticks(0.0, 1.0, 5), "no ends: 0 to 1");
        assert_eq!(nice_ticks(f64::NAN, 3.0, 5), nice_ticks(3.0, 3.0, 5));
        assert_eq!(nice_ticks(2.0, f64::INFINITY, 5), nice_ticks(2.0, 2.0, 5));
        let huge = nice_ticks(-f64::MAX, f64::MAX, 5);
        assert!(huge.values.iter().all(|v| v.is_finite()) && huge.values.len() >= 2);
        let tiny = nice_ticks(1e16, 1e16 + 2.0, 5);
        assert!(tiny.values.len() >= 2 && tiny.values.iter().all(|v| v.is_finite()));
        assert!(nice_ticks(0.0, 1.0, 0).values.len() >= 2);
        assert!(nice_ticks(f64::MIN_POSITIVE, 2.0 * f64::MIN_POSITIVE, 5).values.len() >= 2);
    }

    /// Whatever the finite ends (subnormal, as far apart as the finite numbers go) and the
    /// target (up to `usize::MAX`), the ticks are finite, ascending, at most [`MAX_TICKS`] and
    /// the target plus two, and cover the data (within [`LIMIT`]): a larger target takes a
    /// larger step, never a cut.
    #[test]
    fn any_finite_span_and_target_is_covered_by_a_bounded_number_of_ticks() {
        let ends = [
            -f64::MAX,
            -1e300,
            -1.0,
            -5e-324,
            0.0,
            5e-324,
            1e-310,
            f64::MIN_POSITIVE,
            1e-300,
            80.97469194773616,
            80.97469194784401,
            66.0,
            1e300,
            f64::MAX,
        ];
        let targets = [0, 1, 2, 5, 200, 998, 999, 1_000, 5_000, 1 << 40, usize::MAX - 1, usize::MAX];
        for (low, high) in ends.iter().flat_map(|a| ends.iter().map(move |b| (*a, *b))) {
            for target in targets {
                let ticks = nice_ticks(low, high, target);
                let n = ticks.values.len();
                let most = target.max(2).saturating_add(2).min(MAX_TICKS);
                assert!(n >= 2 && n <= most, "{low}..{high} target {target}: {n} ticks");
                assert!(ticks.step > 0.0 && ticks.step.is_finite(), "{low}..{high} target {target}: {ticks:?}");
                assert!(ticks.values.iter().all(|v| v.is_finite()), "{low}..{high} target {target}");
                assert!(ticks.values.windows(2).all(|pair| pair[0] < pair[1]), "{low}..{high} target {target}");
                let (lo, hi) = (low.min(high).max(-LIMIT), low.max(high).min(LIMIT));
                // A value a rounding past a tick counts as on it ([`SNAP`]).
                let slack = ticks.step * 1e-6 + lo.abs().max(hi.abs()) * 4.0 * f64::EPSILON;
                assert!(
                    ticks.low() <= lo + slack && ticks.high() >= hi - slack,
                    "{lo}..{hi} target {target}: not covered"
                );
            }
        }
    }

    /// A program's own ticks and formats, however odd their exponents, are written without
    /// panicking.
    #[test]
    fn any_exponent_is_written() {
        for exponent in [i32::MIN, -400, -1, 0, 400, i32::MAX] {
            for values in [vec![0.0, 1.0], vec![f64::INFINITY, f64::NAN], vec![-f64::MAX, f64::MAX]] {
                let ticks = Ticks { values, step: 1.0, exponent };
                let format = TickFormat::for_ticks(&ticks, true);
                let _ = ticks.values.iter().map(|value| format.format(*value)).collect::<Vec<_>>();
            }
            let format = TickFormat { decimals: 2, scientific: Some(exponent), thousands: false };
            let _ = format.format(1.5);
        }
    }

    /// A format a program builds with any number of decimals writes at most [`MAX_DECIMALS`]
    /// of them.
    #[test]
    fn a_format_writes_at_most_the_most_decimals() {
        for decimals in [MAX_DECIMALS, MAX_DECIMALS + 1, usize::MAX] {
            for scientific in [None, Some(0), Some(-3)] {
                let format = TickFormat { decimals, scientific, thousands: true };
                let text = format.format(0.5);
                let written =
                    text.split('e').next().and_then(|digits| digits.split_once('.')).map_or(0, |(_, d)| d.len());
                assert_eq!(written, MAX_DECIMALS, "{decimals} {scientific:?}");
            }
        }
    }

    /// Whatever the range and the room, at least two ticks, all inside the range.
    #[test]
    fn ticks_within_a_range_are_at_least_two_and_inside_it() {
        let mut state = 99u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..5_000 {
            let magnitude = 10f64.powf(next() * 24.0 - 12.0);
            let low = (next() - 0.5) * magnitude * 10.0;
            let high = low + (next() + 1e-6) * magnitude;
            let target = (next() * 12.0) as usize;
            let ticks = ticks_within(low, high, target);
            let slack = (high - low) * 1e-6;
            assert!(ticks.values.len() >= 2, "{low}..{high} target {target}: {ticks:?}");
            assert!(ticks.values.iter().all(|v| *v >= low - slack && *v <= high + slack), "{low}..{high}: {ticks:?}");
        }
        assert_eq!(ticks_within(0.0, 10.0, 5).values, [0.0, 2.0, 4.0, 6.0, 8.0, 10.0], "nice ticks where they fit");
        assert_eq!(ticks_within(0.3, 0.7, 2).values, [0.3, 0.7], "the ends where too few do");
        let ends = ticks_within(0.3, 0.7, 2);
        let format = TickFormat::for_ticks(&ends, true);
        assert_eq!((format.format(0.3), format.format(0.7)), ("0.30".into(), "0.70".into()));
        assert!(ticks_within(5.0, 5.0, 4).values.len() <= 1, "an empty range has no second tick");
    }

    #[test]
    fn numbers_are_written_with_the_step_s_decimals() {
        let format = |low, high, thousands| {
            let ticks = nice_ticks(low, high, 5);
            let f = TickFormat::for_ticks(&ticks, thousands);
            ticks.values.iter().map(|v| f.format(*v)).collect::<Vec<_>>()
        };
        assert_eq!(format(0.0, 10.0, false), ["0", "2", "4", "6", "8", "10"]);
        assert_eq!(format(0.0, 1.0, false), ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
        assert_eq!(format(-0.05, 0.05, false), ["-0.05", "0.00", "0.05"]);
        assert_eq!(format(0.0, 50_000.0, true), ["0", "10,000", "20,000", "30,000", "40,000", "50,000"]);
        assert_eq!(format(0.0, 50_000.0, false)[1], "10000");
        assert_eq!(format(0.0, 5e6, true), ["0", "1e6", "2e6", "3e6", "4e6", "5e6"]);
        assert_eq!(format(1.2e7, 1.3e7, false)[..2], ["1.20e7".to_owned(), "1.22e7".to_owned()]);
        assert_eq!(format(0.0, 5e-5, false), ["0", "1e-5", "2e-5", "3e-5", "4e-5", "5e-5"]);
        assert_eq!(format(-2500.0, 2500.0, true)[0], "-4,000");
        let value = |value| TickFormat::for_value(value).format(value);
        assert_eq!(
            (value(25_000_000.0), value(1.2e7), value(-3_250_000.0)),
            ("2.5e7".into(), "1.2e7".into(), "-3.25e6".into())
        );
        assert_eq!(
            (value(0.00001234), value(9.99996), value(999_999.9)),
            ("1.234e-5".into(), "10".into(), "1e6".into())
        );
        let f = TickFormat { decimals: 1, scientific: None, thousands: true };
        assert_eq!(
            (f.format(-1234567.25), f.format(f64::NAN), f.format(-0.0)),
            ("-1,234,567.2".into(), String::new(), "0.0".into())
        );
    }
}
