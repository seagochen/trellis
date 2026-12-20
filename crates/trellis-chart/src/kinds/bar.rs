//! Bars over categories: a bar chart's estimate of y in each category (its mean, with an
//! error bar) or a count chart's rows in each; with hue, the series' bars side by side in the
//! category's band. While the data keeps changing a bootstrap error bar may be recalled from
//! the last scene instead ([`Stats::Recall`]).

use super::{Stats, categories, empty, grouped, numbers, series_name, series_row, series_titles, slot};
use crate::frame::Frame;
use crate::scene::{Axis, Hit, HitArea, Hover, Key, Mark, Scene, Span, Tag, Tip, TipRow};
use crate::semantic::Levels;
use crate::spec::{ChartError, Mapping, Spec};
use crate::stats::estimate::{ErrorBar, mean_estimate};
use crate::words::{interval_titles, interval_word, number, range_words, word};

/// What one bar shows: its height and, for a bar chart, its error bar's ends and how many
/// values it summarises.
struct Height {
    value: f64,
    interval: Option<(f64, f64)>,
    n: Option<usize>,
}

/// The columns a chart of bars adds after the category and the height: an interval's two
/// ends, named (empty: no error bar), and the number of values.
struct Extra {
    interval: String,
    n: bool,
}

/// The bar chart of `spec` over `frame`: the mean of y in each slot with its error bar.
pub(crate) fn bars(frame: &Frame, spec: &Spec, stats: Stats<'_>) -> Result<Scene, ChartError> {
    let values = numbers(frame, spec, Mapping::Y)?;
    let error = spec.options.errorbar;
    let recall = stats.recall_for(error);
    let extra = Extra { interval: interval_word(error), n: true };
    slotted(frame, spec, Some(values), None, extra, |centre, values| {
        let estimate = mean_estimate(values, if recall.is_some() { ErrorBar::None } else { error })?;
        let interval = recall.map_or(estimate.interval, |recall| recall.error(centre));
        Ok(Height { value: estimate.value, interval, n: Some(estimate.n) })
    })
}

/// The count chart of `spec` over `frame`: how many rows each slot has.
pub(crate) fn counts(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let extra = Extra { interval: String::new(), n: false };
    slotted(frame, spec, None, Some(word("trellis-chart-count-label")), extra, |_, values| {
        Ok(Height { value: values.len() as f64, interval: None, n: None })
    })
}

/// A chart of a bar in each slot (a category of x and a hue series), each `height` of its
/// slot's centre and the `values` in it (zeros when there are none to read); `y_title` names
/// the heights when they are not y's.
fn slotted(
    frame: &Frame,
    spec: &Spec,
    values: Option<&[f64]>,
    y_title: Option<String>,
    extra: Extra,
    mut height: impl FnMut(f64, &[f64]) -> Result<Height, ChartError>,
) -> Result<Scene, ChartError> {
    let (levels, codes) = categories(frame, spec, Mapping::X)?;
    let hues = Levels::hue(frame, spec)?;
    let groups = grouped(&codes, levels.len(), &hues, values);
    let mut scene = empty(spec, &hues, Key::Swatch);
    if let Some(y_title) = y_title {
        scene.y_title = y_title;
    }
    let mut titles = series_titles(spec);
    titles.extend([scene.x_title.clone(), scene.y_title.clone()]);
    titles.extend(interval_titles(&extra.interval));
    if extra.n {
        titles.push(word("trellis-chart-n"));
    }
    scene.table.titles = titles;
    let mut hits = Vec::new();
    for (level, by_hue) in groups.iter().enumerate() {
        for (hue, values) in by_hue.iter().enumerate().filter(|(_, values)| !values.is_empty()) {
            let tag = Tag::hue(hue);
            let (centre, width) = slot(level, hue, hues.entries.len());
            let shown = height(centre, values)?;
            let span = Span::Slot { centre, width };
            scene.marks.push(Mark::Bar { tag, span, base: 0.0, tip: shown.value });
            if let Some((low, high)) = shown.interval {
                scene.marks.push(Mark::ErrorBar { tag, x: centre, low, high });
            }
            let tip = Tip { title: levels[level].clone(), rows: tip_rows(&shown, tag, &hues, &scene.y_title, &extra) };
            hits.push(Hit { tag: Some(tag), area: HitArea::Span { span, low: shown.low(), high: shown.high() }, tip });
            let cells = cells(&levels[level], &shown, &extra);
            scene.table.rows.push((Some(tag), series_row(spec, &hues, tag, cells)));
        }
    }
    scene.x = Axis::Categorical(levels);
    scene.hover = Hover::Items(hits);
    Ok(scene)
}

impl Height {
    /// The least its bar and error bar reach, zero included (the bar's base).
    fn low(&self) -> f64 {
        self.interval.map_or(self.value, |(low, _)| low).min(self.value).min(0.0)
    }

    /// The most its bar and error bar reach, zero included.
    fn high(&self) -> f64 {
        self.interval.map_or(self.value, |(_, high)| high).max(self.value).max(0.0)
    }
}

/// A bar's tooltip rows: its height keyed by its series, its interval, its number of values.
fn tip_rows(shown: &Height, tag: Tag, hues: &Levels, y_title: &str, extra: &Extra) -> Vec<TipRow> {
    let mut rows = vec![TipRow { key: Some(tag), value: number(shown.value), label: series_name(hues, tag, y_title) }];
    if let Some((low, high)) = shown.interval {
        rows.push(TipRow::plain(range_words(low, high), extra.interval.clone()));
    }
    if let Some(n) = shown.n {
        rows.push(TipRow::plain(n.to_string(), word("trellis-chart-n")));
    }
    rows
}

/// A bar's table cells after its series: its category, its height, then the extra columns.
fn cells(level: &str, shown: &Height, extra: &Extra) -> Vec<String> {
    let mut cells = vec![level.to_owned(), number(shown.value)];
    if !extra.interval.is_empty() {
        let (low, high) = shown.interval.unwrap_or((f64::NAN, f64::NAN));
        cells.extend([number(low), number(high)]);
    }
    if extra.n {
        cells.push(shown.n.map(|n| n.to_string()).unwrap_or_default());
    }
    cells
}
