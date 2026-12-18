//! The distributions of one numeric column, per hue series: histograms (bins shared by every
//! series), kernel density curves and empirical cumulative distributions.
//!
//! A histogram of one series draws touching bars; with hue each series is a stair outline over
//! its wash, so overlapping series stay readable (seaborn's `element="step"`). Density curves
//! with hue are each scaled by their series' share of the rows (seaborn's `common_norm`), so
//! their areas add up to one.

use super::{empty, numbers, series_name, series_row, series_titles, stat_title};
use crate::frame::Frame;
use crate::scene::{Hit, HitArea, Hover, Key, Mark, Scene, Span, Tag, Tip, TipRow, Track};
use crate::semantic::Levels;
use crate::spec::{ChartError, Mapping, Spec};
use crate::stats::StatError;
use crate::stats::ecdf::{EcdfStat, ecdf as ecdf_of};
use crate::stats::hist::{Bins, HistStat, bin_edges, histogram};
use crate::stats::kde::{KdeOptions, kde as kde_of};
use crate::words::{number, word};

/// The finite values of `xs` of each hue series, in the hues' order.
fn by_hue(xs: &[f64], hues: &Levels) -> Vec<Vec<f64>> {
    let mut groups = vec![Vec::new(); hues.entries.len()];
    for (row, x) in xs.iter().enumerate() {
        if let (Some(hue), true) = (hues.at(row), x.is_finite())
            && let Some(group) = groups.get_mut(hue)
        {
            group.push(*x);
        }
    }
    groups
}

/// The series and their values, those with none left out.
fn present(xs: &[f64], hues: &Levels) -> Result<Vec<(Tag, Vec<f64>)>, ChartError> {
    let groups: Vec<(Tag, Vec<f64>)> = by_hue(xs, hues)
        .into_iter()
        .enumerate()
        .filter(|(_, values)| !values.is_empty())
        .map(|(hue, values)| (Tag::hue(hue), values))
        .collect();
    if groups.is_empty() { Err(ChartError::NoData) } else { Ok(groups) }
}

/// The translation key of what a histogram's heights say.
fn hist_word(stat: HistStat) -> &'static str {
    match stat {
        HistStat::Count => "trellis-chart-count-label",
        HistStat::Density => "trellis-chart-density",
        HistStat::Probability => "trellis-chart-probability",
    }
}

/// The histogram of `spec` over `frame`.
pub(crate) fn hist(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let xs = numbers(frame, spec, Mapping::X)?;
    let hues = Levels::hue(frame, spec)?;
    let groups = present(xs, &hues)?;
    let all: Vec<f64> = groups.iter().flat_map(|(_, values)| values.iter().copied()).collect();
    let edges = bin_edges(&all, spec.options.bins, None)?;
    let (Some(first), Some(last)) = (edges.first().copied(), edges.last().copied()) else {
        return Err(ChartError::NoData);
    };
    let bins = Bins::Count(edges.len() - 1);
    let stat = spec.options.hist_stat;
    let mut scene = empty(spec, &hues, Key::Swatch);
    scene.y_title = stat_title(hist_word(stat));
    let mut titles = series_titles(spec);
    titles.extend([word("trellis-chart-bin-start"), word("trellis-chart-bin-end"), word("trellis-chart-count-label")]);
    if stat != HistStat::Count {
        titles.push(scene.y_title.clone());
    }
    scene.table.titles = titles;
    let layered = groups.len() > 1 || spec.column(Mapping::Hue).is_some();
    let mut tips: Vec<Tip> = edges
        .windows(2)
        .map(|edge| Tip { title: format!("{} – {}", number(edge[0]), number(edge[1])), rows: Vec::new() })
        .collect();
    for (tag, values) in &groups {
        let histogram = histogram(values, bins, stat, Some((first, last)))?;
        for (bin, edge) in histogram.edges.windows(2).enumerate() {
            let (count, height) = (histogram.counts[bin], histogram.heights[bin]);
            if !layered && count > 0 {
                scene.marks.push(Mark::Bar { tag: *tag, span: Span::Edges(edge[0], edge[1]), base: 0.0, tip: height });
            }
            let mut cells = vec![number(edge[0]), number(edge[1]), count.to_string()];
            if stat != HistStat::Count {
                cells.push(number(height));
            }
            scene.table.rows.push((Some(*tag), series_row(spec, &hues, *tag, cells)));
            if let Some(tip) = tips.get_mut(bin) {
                tip.rows.push(TipRow {
                    key: layered.then_some(*tag),
                    value: number(height),
                    label: series_name(&hues, *tag, &scene.y_title),
                });
            }
        }
        if layered {
            scene.marks.extend(stairs(*tag, &histogram.edges, &histogram.heights));
        }
    }
    let tallest = scene.marks.iter().fold(0.0f64, |most, mark| most.max(mark_top(mark)));
    let hits = edges
        .windows(2)
        .zip(tips)
        .map(|(edge, tip)| Hit {
            tag: None,
            area: HitArea::Span { span: Span::Edges(edge[0], edge[1]), low: 0.0, high: tallest },
            tip,
        })
        .collect();
    scene.hover = Hover::Items(hits);
    Ok(scene)
}

/// The highest a mark reaches.
fn mark_top(mark: &Mark) -> f64 {
    match mark {
        Mark::Bar { tip, .. } => *tip,
        Mark::Area { high, .. } => high.iter().copied().fold(0.0, f64::max),
        _ => 0.0,
    }
}

/// A layered histogram's series: its wash and its stair outline.
fn stairs(tag: Tag, edges: &[f64], heights: &[f64]) -> [Mark; 2] {
    let mut x = Vec::with_capacity(heights.len() * 2);
    let mut high = Vec::with_capacity(heights.len() * 2);
    for (edge, height) in edges.windows(2).zip(heights) {
        x.extend([edge[0], edge[1]]);
        high.extend([*height, *height]);
    }
    let mut outline: Vec<[f64; 2]> = Vec::with_capacity(x.len() + 2);
    outline.push([x.first().copied().unwrap_or_default(), 0.0]);
    outline.extend(x.iter().zip(&high).map(|(x, y)| [*x, *y]));
    outline.push([x.last().copied().unwrap_or_default(), 0.0]);
    let low = vec![0.0; x.len()];
    [Mark::Area { tag, x, low, high }, Mark::Path { tag, points: outline, steps: false }]
}

/// The density curves of `spec` over `frame`.
pub(crate) fn kde(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let xs = numbers(frame, spec, Mapping::X)?;
    let hues = Levels::hue(frame, spec)?;
    let groups = present(xs, &hues)?;
    let total: usize = groups.iter().map(|(_, values)| values.len()).sum();
    let options = KdeOptions { bw_adjust: spec.options.bw_adjust, ..KdeOptions::KDEPLOT };
    let mut scene = empty(spec, &hues, Key::Stroke);
    scene.y_title = stat_title("trellis-chart-density");
    let mut titles = series_titles(spec);
    titles.extend([scene.x_title.clone(), scene.y_title.clone()]);
    scene.table.titles = titles;
    let mut tracks = Vec::new();
    let mut failure = None;
    for (tag, values) in &groups {
        let density = match kde_of(values, options) {
            Ok(density) => density,
            Err(error) => {
                failure = Some(error);
                continue;
            }
        };
        let share = values.len() as f64 / total as f64;
        let points: Vec<[f64; 2]> =
            density.support.iter().zip(&density.density).map(|(x, y)| [*x, y * share]).collect();
        for at in &points {
            scene.table.rows.push((Some(*tag), series_row(spec, &hues, *tag, vec![number(at[0]), number(at[1])])));
        }
        tracks.push(Track { tag: *tag, points: points.clone() });
        scene.marks.push(Mark::Path { tag: *tag, points, steps: false });
    }
    no_curve(&scene, failure)?;
    scene.hover = Hover::Crosshair(tracks);
    Ok(scene)
}

/// An error when no series has a curve: the last series' reason.
fn no_curve(scene: &Scene, failure: Option<StatError>) -> Result<(), ChartError> {
    match (scene.marks.is_empty(), failure) {
        (true, Some(error)) => Err(error.into()),
        _ => Ok(()),
    }
}

/// The empirical cumulative distributions of `spec` over `frame`.
pub(crate) fn ecdf(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let xs = numbers(frame, spec, Mapping::X)?;
    let hues = Levels::hue(frame, spec)?;
    let groups = present(xs, &hues)?;
    let stat = spec.options.ecdf_stat;
    let mut scene = empty(spec, &hues, Key::Stroke);
    scene.y_title = stat_title(match stat {
        EcdfStat::Proportion => "trellis-chart-proportion",
        EcdfStat::Count => "trellis-chart-count-label",
    });
    let mut titles = series_titles(spec);
    titles.extend([scene.x_title.clone(), scene.y_title.clone()]);
    scene.table.titles = titles;
    let mut tracks = Vec::new();
    for (tag, values) in &groups {
        let curve = ecdf_of(values, stat, spec.options.complementary)?;
        let points: Vec<[f64; 2]> = curve.x.iter().zip(&curve.y).map(|(x, y)| [*x, *y]).collect();
        for at in &points {
            scene.table.rows.push((Some(*tag), series_row(spec, &hues, *tag, vec![number(at[0]), number(at[1])])));
        }
        let mut path = Vec::with_capacity(points.len() + 1);
        if let Some(first) = points.first() {
            path.push([first[0], curve.start]);
        }
        path.extend(points.iter().copied());
        tracks.push(Track { tag: *tag, points });
        scene.marks.push(Mark::Path { tag: *tag, points: path, steps: true });
    }
    scene.hover = Hover::Crosshair(tracks);
    Ok(scene)
}
