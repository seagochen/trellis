//! Each kind of chart turned from a frame and a spec into a [`Scene`], one module a kind, the
//! statistics all [`crate::stats`]'s. What they share is here: reading the mapped columns,
//! laying categories' slots out, and the axes' extents read off the marks.

mod bar;
mod boxplot;
mod distribution;
mod heatmap;
mod line;
mod recall;
mod reg;
mod scatter;

pub(crate) use recall::{Recall, Stats};

use trellis_egui::look::chart::CHART_BAND_FILL;

use crate::frame::Frame;
use crate::scene::{At, Axis, Hover, Key, Mark, Scene, Span, Table, Tag};
use crate::semantic::Levels;
use crate::spec::{ChartError, Kind, Mapping, Spec};
use crate::stats::Extent;

/// What `spec` draws of `frame`, or why it cannot be drawn.
pub(crate) fn build(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    build_with(frame, spec, Stats::Compute)
}

/// What `spec` draws of `frame`, its costly statistics computed or recalled as `stats` says.
pub(crate) fn build_with(frame: &Frame, spec: &Spec, stats: Stats<'_>) -> Result<Scene, ChartError> {
    #[cfg(test)]
    tally::count(matches!(stats, Stats::Compute));
    spec.check(frame)?;
    let scene = match spec.kind {
        Kind::Scatter => scatter::build(frame, spec)?,
        Kind::Line => line::build(frame, spec, stats)?,
        Kind::Hist => distribution::hist(frame, spec)?,
        Kind::Kde => distribution::kde(frame, spec)?,
        Kind::Ecdf => distribution::ecdf(frame, spec)?,
        Kind::Bar => bar::bars(frame, spec, stats)?,
        Kind::Count => bar::counts(frame, spec)?,
        Kind::Box | Kind::Violin => boxplot::build(frame, spec, stats)?,
        Kind::Heatmap => heatmap::build(frame, spec)?,
        Kind::Reg => reg::build(frame, spec)?,
    }
    .finite();
    if scene.marks.is_empty() {
        return Err(ChartError::NoData);
    }
    Ok(with_extents(scene, spec.options.follow_span()))
}

/// How many scenes were built on this thread, and how many of them in full, for tests that
/// check what is not recomputed.
#[cfg(test)]
pub(crate) mod tally {
    use std::cell::Cell;

    thread_local! {
        static BUILDS: Cell<usize> = const { Cell::new(0) };
        static FULL: Cell<usize> = const { Cell::new(0) };
    }

    /// Count a scene built, `full` when its costly statistics were computed.
    pub fn count(full: bool) {
        BUILDS.with(|count| count.set(count.get() + 1));
        if full {
            FULL.with(|count| count.set(count.get() + 1));
        }
    }

    /// The scenes built on this thread so far.
    pub fn builds() -> usize {
        BUILDS.with(Cell::get)
    }

    /// The scenes built in full on this thread so far.
    pub fn full() -> usize {
        FULL.with(Cell::get)
    }
}

/// A scene of `spec`'s kind with nothing in it yet: its titles the mapped columns', its hues
/// `hues`, its axes numbers.
pub(crate) fn empty(spec: &Spec, hues: &Levels, key: Key) -> Scene {
    let title = |mapping| spec.column(mapping).unwrap_or_default().to_owned();
    Scene {
        kind: spec.kind,
        x: Axis::Continuous { low: 0.0, high: 0.0 },
        y: Axis::Continuous { low: 0.0, high: 0.0 },
        x_title: title(Mapping::X),
        y_title: title(Mapping::Y),
        hues: hues.entries.clone(),
        styles: Vec::new(),
        sizes: None,
        marks: Vec::new(),
        hover: Hover::None,
        table: Table::default(),
        scale: None,
        key,
        hue_column: spec.column(Mapping::Hue).map(str::to_owned),
        style_column: spec.column(Mapping::Style).map(str::to_owned),
        follow: None,
        version: 0,
    }
}

/// The numbers of the column mapped to `mapping` (checked to be there by [`Spec::check`]).
pub(crate) fn numbers<'f>(frame: &'f Frame, spec: &Spec, mapping: Mapping) -> Result<&'f [f64], ChartError> {
    let name = spec.column(mapping).ok_or(ChartError::Missing(mapping))?;
    Ok(frame.numeric(name)?)
}

/// The levels of the categorical column mapped to `mapping`, unfolded: a categorical axis
/// shows every level.
pub(crate) fn categories(
    frame: &Frame,
    spec: &Spec,
    mapping: Mapping,
) -> Result<(Vec<String>, Vec<Option<usize>>), ChartError> {
    let name = spec.column(mapping).ok_or(ChartError::Missing(mapping))?;
    let categories = frame.categorical(name)?;
    Ok((categories.levels().to_vec(), categories.codes().to_vec()))
}

/// The table's first column, the series, when hue is mapped; nothing otherwise.
pub(crate) fn series_titles(spec: &Spec) -> Vec<String> {
    spec.column(Mapping::Hue).map(|name| vec![name.to_owned()]).into_iter().flatten().collect()
}

/// A row's series cell when hue is mapped, followed by `cells`.
pub(crate) fn series_row(spec: &Spec, hues: &Levels, tag: Tag, cells: Vec<String>) -> Vec<String> {
    let mut row = Vec::with_capacity(cells.len() + 1);
    if spec.column(Mapping::Hue).is_some() {
        row.push(hues.label(tag.hue).to_owned());
    }
    row.extend(cells);
    row
}

/// The name a tooltip gives a series: its level, or `fallback` without hue.
pub(crate) fn series_name(hues: &Levels, tag: Tag, fallback: &str) -> String {
    let label = hues.label(tag.hue);
    if label.is_empty() { fallback.to_owned() } else { label.to_owned() }
}

/// The slot of hue entry `hue` of `hues` in category `level`'s band: its centre and width, the
/// band's share split evenly between the hues (seaborn's dodge).
pub(crate) fn slot(level: usize, hue: usize, hues: usize) -> (f64, f64) {
    let band = f64::from(CHART_BAND_FILL);
    let width = band / hues.max(1) as f64;
    (level as f64 - band / 2.0 + width * (hue as f64 + 0.5), width)
}

/// The rows of each (category, hue entry) pair: the `values` present, grouped.
pub(crate) fn grouped(
    codes: &[Option<usize>],
    levels: usize,
    hues: &Levels,
    values: Option<&[f64]>,
) -> Vec<Vec<Vec<f64>>> {
    let mut groups = vec![vec![Vec::new(); hues.entries.len()]; levels];
    for (row, code) in codes.iter().enumerate() {
        let value = values.map_or(Some(0.0), |values| values.get(row).copied().filter(|v| v.is_finite()));
        if let (Some(code), Some(hue), Some(value)) = (code, hues.at(row), value)
            && let Some(group) = groups.get_mut(*code).and_then(|groups| groups.get_mut(hue))
        {
            group.push(value);
        }
    }
    groups
}

/// `scene` with its numeric axes' extents read off its marks (every series', hidden or not, so
/// hiding one does not move the axes); following the newest `follow` of x, its view too.
fn with_extents(mut scene: Scene, follow: Option<f64>) -> Scene {
    let (mut x, mut y) = (Extent::default(), Extent::default());
    for mark in &scene.marks {
        mark.reach(None, &mut x, &mut y);
    }
    let padded = |extent: Extent| padded(scene.kind, extent.range());
    let continuous = scene.x.is_continuous();
    if continuous {
        scene.x = axis(padded(x));
    }
    if scene.y.is_continuous() {
        scene.y = axis(padded(y));
    }
    // The newest span of the data itself, not of the padded axis (whose padding grows with
    // the whole history); the window is then padded as the axis is.
    if let (Some(span), Some((_, newest)), true) = (follow, x.range(), continuous) {
        let window = padded_range(scene.kind, (newest - span, newest));
        scene.follow = Some(followed(&scene, window));
    }
    scene
}

/// A following view of `scene`: x's `window`, and y's extent over the marks in it (all of y's
/// when none is, or when y is categorical).
fn followed(scene: &Scene, window: (f64, f64)) -> ((f64, f64), (f64, f64)) {
    let (mut x, mut y) = (Extent::default(), Extent::default());
    for mark in &scene.marks {
        mark.reach(Some(window), &mut x, &mut y);
    }
    let y = match (padded(scene.kind, y.range()), &scene.y) {
        (Some(range), _) => range,
        (None, Axis::Continuous { low, high }) => (*low, *high),
        (None, Axis::Categorical(_)) => (0.0, 1.0),
    };
    (window, y)
}

/// The share of their spread points' axes reach past the data each way.
const POINT_MARGIN: f64 = 0.03;

/// `range` as a chart of `kind` shows it ([`padded_range`]), when there is one.
fn padded(kind: Kind, range: Option<(f64, f64)>) -> Option<(f64, f64)> {
    range.map(|range| padded_range(kind, range))
}

/// `(low, high)` as a chart of `kind` shows it: points are padded off the plot's edges, so
/// none sits half cut on the frame.
fn padded_range(kind: Kind, (low, high): (f64, f64)) -> (f64, f64) {
    let reach = (high - low) * POINT_MARGIN;
    if matches!(kind, Kind::Scatter | Kind::Reg) && reach.is_finite() && reach > 0.0 {
        (low - reach, high + reach)
    } else {
        (low, high)
    }
}

/// A numeric axis over `range`; 0 to 1 when there is none.
fn axis(range: Option<(f64, f64)>) -> Axis {
    let (low, high) = range.unwrap_or((0.0, 1.0));
    Axis::Continuous { low, high }
}

impl Mark {
    /// Add what it reaches along each axis to `x` and `y`; with `window`, only its parts whose
    /// x lies in that window (a following view's).
    fn reach(&self, window: Option<(f64, f64)>, x: &mut Extent, y: &mut Extent) {
        let inside = |at: f64| window.is_none_or(|(low, high)| at >= low && at <= high);
        match self {
            Mark::Point { at, .. } => reach_points(std::slice::from_ref(at), inside, x, y),
            Mark::Path { points, .. } => reach_points(points, inside, x, y),
            Mark::Area { x: along, low, high, .. } => {
                for ((at, low), high) in along.iter().zip(low).zip(high).filter(|((at, _), _)| inside(**at)) {
                    x.add(*at);
                    y.add_all(&[*low, *high]);
                }
            }
            Mark::Bar { span: Span::Edges(left, right), base, tip, .. } => {
                if window.is_none_or(|(low, high)| *right >= low && *left <= high) {
                    x.add_all(&[*left, *right]);
                    y.add_all(&[*base, *tip]);
                }
            }
            // Marks in a category's slot: y only (a categorical x does not follow).
            Mark::Bar { span: Span::Slot { centre, .. }, base, tip, .. } if inside(*centre) => {
                y.add_all(&[*base, *tip])
            }
            Mark::ErrorBar { x: centre, low, high, .. } if inside(*centre) => y.add_all(&[*low, *high]),
            Mark::Box { centre, stats, .. } if inside(*centre) => {
                y.add_all(&[stats.whisker_low, stats.whisker_high]);
                y.add_all(&stats.outliers);
            }
            Mark::Violin { centre, support, inner, .. } if inside(*centre) => {
                y.add_all(support);
                y.add_all(&[inner.whisker_low, inner.whisker_high]);
            }
            Mark::Bar { .. } | Mark::ErrorBar { .. } | Mark::Box { .. } | Mark::Violin { .. } | Mark::Cell { .. } => {}
        }
    }
}

/// Add the `points` whose x is `inside` to `x` and `y`.
fn reach_points(points: &[At], inside: impl Fn(f64) -> bool, x: &mut Extent, y: &mut Extent) {
    for at in points.iter().filter(|at| inside(at[0])) {
        x.add(at[0]);
        y.add(at[1]);
    }
}

#[cfg(test)]
mod tests;
