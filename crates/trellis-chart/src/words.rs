//! A chart's words, from Trellis's catalogue (`trellis-chart-*` keys, eight languages), and
//! how it writes the numbers its tooltips and table view show.

use crate::frame::{ColumnKind, FrameError};
use crate::spec::ChartError;
use crate::stats::StatError;
use crate::stats::estimate::ErrorBar;
use crate::ticks::TickFormat;

/// The words of `id`.
pub(crate) fn word(id: &str) -> String {
    trellis_egui::words().text(id)
}

/// The words of `id` with `args`.
pub(crate) fn word_with(id: &str, args: &[(&str, &str)]) -> String {
    let args: Vec<(&str, _)> = args.iter().map(|(name, value)| (*name, (*value).into())).collect();
    trellis_egui::words().text_with(id, &args)
}

/// `value` as a tooltip or a table cell writes it ([`TickFormat::for_value`]): up to four
/// significant digits, no trailing zeros, scientific by the axes' rule; empty when not finite.
pub(crate) fn number(value: f64) -> String {
    TickFormat::for_value(value).format(value)
}

/// What an error bar is called in a tooltip and the table view.
pub(crate) fn interval_word(error: crate::stats::estimate::ErrorBar) -> String {
    match error {
        ErrorBar::Ci { level, .. } => word_with("trellis-chart-ci", &[("level", &number(level))]),
        ErrorBar::Sd { scale } => word_with("trellis-chart-sd", &[("scale", &number(scale))]),
        ErrorBar::None => String::new(),
    }
}

/// The values `low` to `high`, as a tooltip writes a range (a bin, an interval).
pub(crate) fn range_words(low: f64, high: f64) -> String {
    word_with("trellis-chart-range-value", &[("low", &number(low)), ("high", &number(high))])
}

/// The words of a pair of names, `first` then `second` (a category and a series, two
/// categories).
pub(crate) fn pair_words(first: &str, second: &str) -> String {
    word_with("trellis-chart-pair", &[("first", first), ("second", second)])
}

/// The table view's titles of an interval's two ends, `interval` naming it; none when it is
/// unnamed (no error bar).
pub(crate) fn interval_titles(interval: &str) -> Vec<String> {
    if interval.is_empty() {
        return Vec::new();
    }
    ["trellis-chart-interval-low", "trellis-chart-interval-high"]
        .iter()
        .map(|id| word_with(id, &[("interval", interval)]))
        .collect()
}

/// Why a chart cannot be drawn, in words.
pub(crate) fn error_words(error: &ChartError) -> String {
    let reason = match error {
        ChartError::NoData => return word("trellis-chart-no-data"),
        ChartError::Frame(FrameError::MissingColumn(column)) => {
            word_with("trellis-chart-error-missing-column", &[("column", column)])
        }
        ChartError::Frame(FrameError::WrongKind { column, expected: ColumnKind::Numeric }) => {
            word_with("trellis-chart-error-not-numeric", &[("column", column)])
        }
        ChartError::Frame(FrameError::WrongKind { column, expected: ColumnKind::Categorical }) => {
            word_with("trellis-chart-error-not-categorical", &[("column", column)])
        }
        ChartError::Frame(other) => word_with("trellis-chart-error-frame", &[("detail", &other.to_string())]),
        ChartError::Missing(mapping) => word_with("trellis-chart-error-missing", &[("mapping", mapping.name())]),
        ChartError::Unsupported(mapping) => {
            word_with("trellis-chart-error-unsupported", &[("mapping", mapping.name())])
        }
        ChartError::Stat(error) => stat_words(*error),
    };
    word_with("trellis-chart-error", &[("reason", &reason)])
}

/// Why a statistic could not be computed, in words.
fn stat_words(error: StatError) -> String {
    match error {
        StatError::TooFew { needed, found } => {
            word_with("trellis-chart-error-too-few", &[("needed", &needed.to_string()), ("found", &found.to_string())])
        }
        StatError::ZeroVariance => word("trellis-chart-error-no-variance"),
        StatError::InvalidParameter(name) => word_with("trellis-chart-error-parameter", &[("name", name)]),
        StatError::TooManyBins => word("trellis-chart-error-too-many-bins"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four significant digits, trailing zeros dropped, scientific past the plain range.
    #[test]
    fn numbers_are_short() {
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(3.0), "3");
        assert_eq!(number(3.21987), "3.22");
        assert_eq!(number(1234.5678), "1235");
        assert_eq!(number(-12.5), "-12.5");
        assert_eq!(number(0.012346), "0.01235");
        assert_eq!(number(0.5), "0.5");
        assert_eq!(number(25_000_000.0), "2.5e7", "as an axis writes it");
        assert_eq!(number(1_234_567.0), "1.235e6");
        assert_eq!(number(0.00001234), "1.234e-5");
        assert_eq!(number(f64::NAN), "");
    }
}
