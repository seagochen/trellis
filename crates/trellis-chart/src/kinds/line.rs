//! A line chart: per series (hue × style) a line through x in order; where an x has several
//! values the line goes through their mean, with a wash for its error bar (seaborn's
//! `lineplot`, its default 95% bootstrap interval). While the data keeps changing a bootstrap
//! interval may be recalled from the last scene instead ([`Stats::Recall`]).

use std::collections::BTreeMap;

use super::{Recall, Stats, empty, numbers, series_row, series_titles};
use crate::frame::Frame;
use crate::scene::{Hover, Key, Mark, Scene, Tag, Track};
use crate::semantic::{Levels, tag};
use crate::spec::{ChartError, Mapping, Spec};
use crate::stats::estimate::{ErrorBar, mean_estimate};
use crate::words::{interval_word, number, word};

/// The line chart of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec, stats: Stats<'_>) -> Result<Scene, ChartError> {
    let xs = numbers(frame, spec, Mapping::X)?;
    let ys = numbers(frame, spec, Mapping::Y)?;
    let hues = Levels::hue(frame, spec)?;
    let style = Levels::style(frame, spec)?;
    let mut series: BTreeMap<Tag, Vec<(f64, f64)>> = BTreeMap::new();
    for (row, (x, y)) in xs.iter().zip(ys).enumerate() {
        if let (Some(tag), true) = (tag(&hues, style.as_ref(), row), x.is_finite() && y.is_finite()) {
            series.entry(tag).or_default().push((*x, *y));
        }
    }
    let mut scene = empty(spec, &hues, Key::Stroke);
    let error = spec.options.errorbar;
    let recall = match (stats, error) {
        (Stats::Recall(recall), ErrorBar::Ci { .. }) => Some(recall),
        _ => None,
    };
    let interval = interval_word(error);
    let mut titles = series_titles(spec);
    titles.extend(spec.column(Mapping::Style).map(str::to_owned));
    titles.extend([scene.x_title.clone(), scene.y_title.clone()]);
    if error != ErrorBar::None {
        titles.extend([
            format!("{interval} {}", word("trellis-chart-low")),
            format!("{interval} {}", word("trellis-chart-high")),
        ]);
    }
    titles.push(word("trellis-chart-n"));
    scene.table.titles = titles;
    let mut tracks = Vec::new();
    for (tag, mut pairs) in series {
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let line = estimated(&pairs, error, recall.map(|recall| (recall, tag)))?;
        for point in &line {
            let mut cells: Vec<String> =
                style.iter().map(|style| style.label(tag.style.unwrap_or_default()).to_owned()).collect();
            cells.extend([number(point.x), number(point.value)]);
            if error != ErrorBar::None {
                let (low, high) = point.interval.unwrap_or((f64::NAN, f64::NAN));
                cells.extend([number(low), number(high)]);
            }
            cells.push(point.n.to_string());
            scene.table.rows.push((Some(tag), series_row(spec, &hues, tag, cells)));
        }
        if line.iter().any(|point| point.interval.is_some()) {
            let (low, high) = line.iter().map(|point| point.interval.unwrap_or((point.value, point.value))).unzip();
            scene.marks.push(Mark::Area { tag, x: line.iter().map(|point| point.x).collect(), low, high });
        }
        let points: Vec<[f64; 2]> = line.iter().map(|point| [point.x, point.value]).collect();
        tracks.push(Track { tag, points: points.clone() });
        scene.marks.push(Mark::Path { tag, points, steps: false });
    }
    if let Some(style) = style {
        scene.styles = style.entries;
    }
    scene.hover = Hover::Crosshair(tracks);
    Ok(scene)
}

/// The line's value at one x: the mean of its values, their interval, how many.
struct Point {
    x: f64,
    value: f64,
    interval: Option<(f64, f64)>,
    n: usize,
}

/// The estimate at each distinct x of `pairs` (sorted by x); its interval recalled for the
/// series from `recall` when given, not computed.
fn estimated(pairs: &[(f64, f64)], error: ErrorBar, recall: Option<(&Recall, Tag)>) -> Result<Vec<Point>, ChartError> {
    let mut line = Vec::new();
    let mut start = 0;
    while start < pairs.len() {
        let x = pairs[start].0;
        let end = pairs[start..].iter().position(|pair| pair.0 != x).map_or(pairs.len(), |offset| start + offset);
        let values: Vec<f64> = pairs[start..end].iter().map(|pair| pair.1).collect();
        let several = values.len() > 1;
        let estimate = match recall {
            Some((recall, tag)) => {
                let mut estimate = mean_estimate(&values, ErrorBar::None)?;
                estimate.interval = recall.band(tag, x).filter(|_| several);
                estimate
            }
            None => mean_estimate(&values, if several { error } else { ErrorBar::None })?,
        };
        line.push(Point { x, value: estimate.value, interval: estimate.interval, n: estimate.n });
        start = end;
    }
    Ok(line)
}
