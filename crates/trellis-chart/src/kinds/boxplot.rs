//! Box and violin plots: per category (and hue series, side by side) the box summary of y,
//! or its density mirrored around the slot's centre with the box inside (Tukey's whiskers;
//! violins scaled by area, as seaborn's `density_norm="area"`). While the data keeps changing
//! the violins' shapes may be recalled from the last scene instead ([`Stats::Recall`]), round
//! boxes from the new data.

use super::{Stats, categories, empty, grouped, numbers, series_name, series_row, series_titles, slot};
use crate::frame::Frame;
use crate::scene::{Axis, Hit, HitArea, Hover, Key, Mark, Scene, Span, Tag, Tip, TipRow};
use crate::semantic::Levels;
use crate::spec::{ChartError, Kind, Mapping, Spec};
use crate::stats::StatError;
use crate::stats::boxplot::{BoxStats, box_stats};
use crate::stats::kde::KdeOptions;
use crate::stats::violin::{area_scaled, violins};
use crate::words::{number, pair_words, word};

/// The words of a box's numbers, in the order its tooltip and table list them.
const NUMBERS: [&str; 7] = [
    "trellis-chart-median",
    "trellis-chart-q1",
    "trellis-chart-q3",
    "trellis-chart-whisker-low",
    "trellis-chart-whisker-high",
    "trellis-chart-outliers",
    "trellis-chart-n",
];

/// A box's numbers as text, in [`NUMBERS`]' order.
fn numbers_of(stats: &BoxStats) -> [String; 7] {
    [
        number(stats.median),
        number(stats.q1),
        number(stats.q3),
        number(stats.whisker_low),
        number(stats.whisker_high),
        stats.outliers.len().to_string(),
        stats.n.to_string(),
    ]
}

/// The box or violin plot of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec, stats: Stats<'_>) -> Result<Scene, ChartError> {
    let (levels, codes) = categories(frame, spec, Mapping::X)?;
    let ys = numbers(frame, spec, Mapping::Y)?;
    let hues = Levels::hue(frame, spec)?;
    let groups = grouped(&codes, levels.len(), &hues, Some(ys));
    let mut scene = empty(spec, &hues, Key::Outline);
    let mut titles = series_titles(spec);
    titles.push(scene.x_title.clone());
    titles.extend(NUMBERS.iter().map(|id| word(id)));
    scene.table.titles = titles;
    let mut hits = Vec::new();
    let series = hues.entries.len();
    // Every violin is scaled against the densest of all of them, so equal areas look equal.
    let shapes = match (spec.kind, stats) {
        (Kind::Violin, Stats::Compute) => {
            violin_shapes(&groups.iter().flatten().cloned().collect::<Vec<_>>(), spec.options.bw_adjust)
        }
        (Kind::Violin, Stats::Recall(recall)) => (0..levels.len() * series)
            .map(|index| recall.violin(slot(index / series, index % series, series).0))
            .collect(),
        _ => Vec::new(),
    };
    for (level, by_hue) in groups.iter().enumerate() {
        for (hue, values) in by_hue.iter().enumerate() {
            let shape = shapes.get(level * series + hue).and_then(Option::as_ref);
            let Ok(stats) = box_stats(values) else {
                continue;
            };
            let tag = Tag::hue(hue);
            let (centre, width) = slot(level, hue, series);
            match shape {
                Some((support, half)) => scene.marks.push(Mark::Violin {
                    tag,
                    centre,
                    width,
                    support: support.clone(),
                    half: half.clone(),
                    inner: stats.clone(),
                }),
                _ => scene.marks.push(Mark::Box { tag, centre, width, stats: stats.clone() }),
            }
            let text = numbers_of(&stats);
            let mut rows: Vec<TipRow> =
                NUMBERS.iter().zip(&text).map(|(id, value)| TipRow::plain(value.clone(), word(id))).collect();
            if let Some(first) = rows.first_mut() {
                first.key = Some(tag);
            }
            let title = match series_name(&hues, tag, "").as_str() {
                "" => levels[level].clone(),
                name => pair_words(&levels[level], name),
            };
            let (low, high) = reach(&stats, shape.map(|(support, _)| support.as_slice()));
            hits.push(Hit {
                tag: Some(tag),
                area: HitArea::Span { span: Span::Slot { centre, width }, low, high },
                tip: Tip { title, rows },
            });
            let mut cells = vec![levels[level].clone()];
            cells.extend(text);
            scene.table.rows.push((Some(tag), series_row(spec, &hues, tag, cells)));
        }
    }
    scene.x = Axis::Categorical(levels);
    scene.hover = Hover::Items(hits);
    Ok(scene)
}

/// How far a box (or violin, its density's support) reaches along y.
fn reach(stats: &BoxStats, support: Option<&[f64]>) -> (f64, f64) {
    let low = stats.outliers.first().copied().unwrap_or(stats.whisker_low).min(stats.whisker_low);
    let high = stats.outliers.last().copied().unwrap_or(stats.whisker_high).max(stats.whisker_high);
    match support {
        Some(support) => {
            (support.first().copied().unwrap_or(low).min(low), support.last().copied().unwrap_or(high).max(high))
        }
        None => (low, high),
    }
}

/// A violin's support and half-widths (0 to 1); `None` where it has no density (too few
/// values, no spread), which draws its box instead.
type Shape = Option<(Vec<f64>, Vec<f64>)>;

/// The violins of `groups`, in order, their bandwidth `bw_adjust` times seaborn's, scaled by
/// area over all of them.
fn violin_shapes(by_hue: &[Vec<f64>], bw_adjust: f64) -> Vec<Shape> {
    let options = KdeOptions { bw_adjust, ..KdeOptions::VIOLIN };
    let found: Vec<Result<crate::stats::violin::Violin, StatError>> = violins(by_hue, options);
    let halves = area_scaled(&found);
    found
        .iter()
        .zip(halves)
        .map(|(violin, half)| {
            let density = violin.as_ref().ok()?.density.as_ref().ok()?;
            Some((density.support.clone(), half))
        })
        .collect()
}
