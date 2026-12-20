//! seaborn's three semantics resolved over a frame's rows: hue and style (categorical: each
//! row's entry) and size (numbers or categories: each row's diameter).
//!
//! Past [`MAX_LEVELS`] levels a categorical semantic does not cycle its hues or markers: its
//! eighth level onwards fold into one "Other" entry, drawn in the look's grey
//! ([`ChartColours::other`](trellis_egui::look::ChartColours::other)), so no two series ever share a colour. A level keeps
//! its slot whatever the rows hold (the slot is its place in the column's levels), so hiding or
//! filtering series never recolours the others.

use trellis_egui::look::chart::{CHART_MARKER, CHART_MARKER_MAX};

use crate::frame::{Column, Frame};
use crate::scene::{Entry, SizeKey, Tag};
use crate::spec::{ChartError, Mapping, Spec};
use crate::stats::extent;
use crate::stats::value_at;
use crate::words::{number, word};
use trellis_colormap::share_of;

/// The most entries a categorical semantic shows: seven levels and "Other", or eight levels.
pub(crate) const MAX_LEVELS: usize = 8;

/// A categorical semantic over the rows: its entries and each row's entry.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Levels {
    pub entries: Vec<Entry>,
    pub rows: Vec<Option<usize>>,
}

impl Levels {
    /// The levels of the categorical column `name`, folded past [`MAX_LEVELS`].
    pub fn of(frame: &Frame, name: &str) -> Result<Levels, ChartError> {
        let categories = frame.categorical(name)?;
        let levels = categories.levels();
        let fold = levels.len() > MAX_LEVELS;
        let kept = if fold { MAX_LEVELS - 1 } else { levels.len() };
        let mut entries: Vec<Entry> = levels
            .iter()
            .take(kept)
            .enumerate()
            .map(|(slot, label)| Entry { label: label.clone(), slot: Some(slot) })
            .collect();
        if fold {
            entries.push(Entry { label: word("trellis-chart-other"), slot: None });
        }
        let rows = categories.codes().iter().map(|code| code.map(|code| code.min(kept))).collect();
        Ok(Levels { entries, rows })
    }

    /// One unnamed entry every row belongs to: a chart without the semantic.
    pub fn single(rows: usize) -> Levels {
        Levels { entries: vec![Entry { label: String::new(), slot: Some(0) }], rows: vec![Some(0); rows] }
    }

    /// The hue of `spec`'s chart over `frame`: its column's levels, or one series.
    pub fn hue(frame: &Frame, spec: &Spec) -> Result<Levels, ChartError> {
        match spec.column(Mapping::Hue) {
            Some(name) => Levels::of(frame, name),
            None => Ok(Levels::single(frame.len())),
        }
    }

    /// The style of `spec`'s chart over `frame`, when mapped.
    pub fn style(frame: &Frame, spec: &Spec) -> Result<Option<Levels>, ChartError> {
        spec.column(Mapping::Style).map(|name| Levels::of(frame, name)).transpose()
    }

    /// The entry of row `row`; `None` when its level is missing.
    pub fn at(&self, row: usize) -> Option<usize> {
        self.rows.get(row).copied().flatten()
    }

    /// The level of entry `entry`'s name.
    pub fn label(&self, entry: usize) -> &str {
        self.entries.get(entry).map_or("", |entry| entry.label.as_str())
    }
}

/// Each row's tag from the hue and (optional) style; `None` where either is missing.
pub(crate) fn tag(hue: &Levels, style: Option<&Levels>, row: usize) -> Option<Tag> {
    let hue = hue.at(row)?;
    match style {
        Some(style) => Some(Tag { hue, style: Some(style.at(row)?) }),
        None => Some(Tag::hue(hue)),
    }
}

/// The size semantic: each row's diameter and the key the legend shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sizes {
    pub rows: Vec<Option<f32>>,
    pub key: SizeKey,
}

/// How many values the key of numeric sizes shows.
const SIZE_STEPS: usize = 3;

impl Sizes {
    /// The size of `spec`'s chart over `frame`, when mapped: numbers scaled linearly from the
    /// least to the greatest marker, or levels spaced evenly between them.
    pub fn of(frame: &Frame, spec: &Spec) -> Result<Option<Sizes>, ChartError> {
        let Some(name) = spec.column(Mapping::Size) else {
            return Ok(None);
        };
        Ok(Some(match frame.column(name)? {
            Column::Numeric(values) => Sizes::numeric(name, values),
            Column::Categorical(categories) => {
                let count = categories.levels().len();
                let diameter = |code: usize| diameter_at(code as f64 / (count.max(2) - 1) as f64);
                let rows = categories.codes().iter().map(|code| code.map(diameter)).collect();
                let steps = categories.levels().iter().enumerate().map(|(code, level)| (level.clone(), diameter(code)));
                Sizes { rows, key: SizeKey { title: name.to_owned(), steps: steps.take(MAX_LEVELS).collect() } }
            }
        }))
    }

    fn numeric(name: &str, values: &[f64]) -> Sizes {
        let range = extent(values);
        let (low, high) = range.unwrap_or((0.0, 0.0));
        // Shares of the spread, not differences: it may be wider than the largest `f64`.
        let diameter = |value: f64| diameter_at(if high > low { share_of(value, (low, high)) } else { 0.0 });
        let rows = values.iter().map(|value| value.is_finite().then(|| diameter(*value))).collect();
        let steps = match range {
            Some(_) => (0..SIZE_STEPS)
                .map(|step| value_at((low, high), step as f64 / (SIZE_STEPS - 1) as f64))
                .map(|value| (number(value), diameter(value)))
                .collect(),
            None => Vec::new(),
        };
        Sizes { rows, key: SizeKey { title: name.to_owned(), steps } }
    }

    /// The diameter of row `row`; the least marker where missing.
    pub fn at(&self, row: usize) -> Option<f32> {
        self.rows.get(row).copied().flatten()
    }
}

/// The diameter at `share` (0 to 1, held there) of the way from the least marker to the
/// greatest; the least for a NaN share.
fn diameter_at(share: f64) -> f32 {
    let share = if share.is_nan() { 0.0 } else { share.clamp(0.0, 1.0) as f32 };
    CHART_MARKER + (CHART_MARKER_MAX - CHART_MARKER) * share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Categorical;

    fn letters(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("L{i}")).collect()
    }

    /// Nine levels fold into seven kept and "Other"; rows of the eighth and ninth go to it.
    #[test]
    fn levels_past_eight_fold_into_other() {
        let frame = Frame::default().with_categorical("c", letters(9)).expect("nine letters");
        let levels = Levels::of(&frame, "c").expect("the levels of c");
        assert_eq!(levels.entries.len(), MAX_LEVELS);
        assert_eq!(levels.entries[6].slot, Some(6));
        assert_eq!(levels.entries[7].slot, None);
        assert_eq!(levels.rows[7], Some(7));
        assert_eq!(levels.rows[8], Some(7));
    }

    /// Eight levels stay eight, each its slot.
    #[test]
    fn eight_levels_keep_their_slots() {
        let frame = Frame::default().with_categorical("c", letters(8)).expect("eight letters");
        let levels = Levels::of(&frame, "c").expect("the levels of c");
        assert!(levels.entries.iter().enumerate().all(|(i, entry)| entry.slot == Some(i)));
    }

    /// A level's slot is its place in the column's order, whether or not its rows are there.
    #[test]
    fn slots_follow_the_level_not_the_rows() {
        let ordered = Categorical::with_order(["b", "b"], ["a", "b", "c"]).expect("an order with a repeated value");
        let frame = Frame::from_columns([("c", Column::Categorical(ordered))]).expect("one categorical column");
        let levels = Levels::of(&frame, "c").expect("the levels of c");
        assert_eq!(levels.rows, [Some(1), Some(1)]);
        assert_eq!(levels.entries[1], Entry { label: "b".into(), slot: Some(1) });
    }

    /// Numeric sizes run from the least marker to the greatest; missing values have none.
    #[test]
    fn numeric_sizes_span_the_markers() {
        let sizes = Sizes::numeric("s", &[1.0, 3.0, f64::NAN, 2.0]);
        assert_eq!(sizes.rows, [Some(CHART_MARKER), Some(CHART_MARKER_MAX), None, Some(15.0)]);
        assert_eq!(sizes.key.steps.len(), SIZE_STEPS);
    }
}
