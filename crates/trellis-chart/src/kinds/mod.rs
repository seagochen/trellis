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
use crate::scene::{Axis, Hover, Key, Mark, Scene, Span, Table, Tag};
use crate::semantic::Levels;
use crate::spec::{ChartError, Kind, Mapping, Spec};
use crate::words::word;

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
        Kind::Bar | Kind::Count => bar::build(frame, spec, stats)?,
        Kind::Box | Kind::Violin => boxplot::build(frame, spec, stats)?,
        Kind::Heatmap => heatmap::build(frame, spec)?,
        Kind::Reg => reg::build(frame, spec)?,
    };
    if scene.marks.is_empty() {
        return Err(ChartError::NoData);
    }
    Ok(with_extents(scene, spec.follow_span()))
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

/// The words a statistic's axis title takes.
pub(crate) fn stat_title(id: &str) -> String {
    word(id)
}

/// `scene` with its numeric axes' extents read off its marks (every series', hidden or not, so
/// hiding one does not move the axes); following the newest `follow` of x, its view too.
fn with_extents(mut scene: Scene, follow: Option<f64>) -> Scene {
    let mut x = Extent::default();
    let mut y = Extent::default();
    for mark in &scene.marks {
        extent_of(mark, &mut x, &mut y);
    }
    // Points are padded off the plot's edges, so none sits half cut on the frame.
    if matches!(scene.kind, Kind::Scatter | Kind::Reg) {
        x.pad(POINT_MARGIN);
        y.pad(POINT_MARGIN);
    }
    if scene.x.is_continuous() {
        scene.x = x.axis();
    }
    if scene.y.is_continuous() {
        scene.y = y.axis();
    }
    if let (Some(span), Axis::Continuous { high, .. }) = (follow, &scene.x) {
        scene.follow = Some(followed(&scene, (*high - span, *high)));
    }
    scene
}

/// A following view of `scene`: x's `window`, and y's extent over the marks in it (all of y's
/// when none is, or when y is categorical).
fn followed(scene: &Scene, window: (f64, f64)) -> ((f64, f64), (f64, f64)) {
    let mut y = Extent::default();
    let inside = |x: f64| x >= window.0 && x <= window.1;
    for mark in &scene.marks {
        match mark {
            Mark::Point { at, .. } if inside(at[0]) => y.add(at[1]),
            Mark::Path { points, .. } => points.iter().filter(|at| inside(at[0])).for_each(|at| y.add(at[1])),
            Mark::Area { x, low, high, .. } => {
                for ((x, low), high) in x.iter().zip(low).zip(high) {
                    if inside(*x) {
                        y.add(*low);
                        y.add(*high);
                    }
                }
            }
            Mark::Bar { span: Span::Edges(left, right), base, tip, .. } if *right >= window.0 && *left <= window.1 => {
                y.add(*base);
                y.add(*tip);
            }
            _ => {}
        }
    }
    if matches!(scene.kind, Kind::Scatter | Kind::Reg) {
        y.pad(POINT_MARGIN);
    }
    let y = match (y.low <= y.high, &scene.y) {
        (true, _) => (y.low, y.high),
        (false, Axis::Continuous { low, high }) => (*low, *high),
        (false, Axis::Categorical(_)) => (0.0, 1.0),
    };
    (window, y)
}

/// The share of their spread points' axes reach past the data each way.
const POINT_MARGIN: f64 = 0.03;

/// The least and greatest finite values seen.
#[derive(Clone, Copy, Debug)]
struct Extent {
    low: f64,
    high: f64,
}

impl Default for Extent {
    fn default() -> Extent {
        Extent { low: f64::INFINITY, high: f64::NEG_INFINITY }
    }
}

impl Extent {
    fn add(&mut self, value: f64) {
        if value.is_finite() {
            self.low = self.low.min(value);
            self.high = self.high.max(value);
        }
    }

    /// Widen both ends by `share` of the spread.
    fn pad(&mut self, share: f64) {
        let reach = (self.high - self.low) * share;
        if reach.is_finite() && reach > 0.0 {
            self.low -= reach;
            self.high += reach;
        }
    }

    fn add_all(&mut self, values: &[f64]) {
        values.iter().for_each(|value| self.add(*value));
    }

    fn axis(self) -> Axis {
        if self.low <= self.high {
            Axis::Continuous { low: self.low, high: self.high }
        } else {
            Axis::Continuous { low: 0.0, high: 1.0 }
        }
    }
}

/// Add what `mark` reaches along each axis to `x` and `y`.
fn extent_of(mark: &Mark, x: &mut Extent, y: &mut Extent) {
    match mark {
        Mark::Point { at, .. } => {
            x.add(at[0]);
            y.add(at[1]);
        }
        Mark::Path { points, .. } => points.iter().for_each(|at| {
            x.add(at[0]);
            y.add(at[1]);
        }),
        Mark::Area { x: along, low, high, .. } => {
            x.add_all(along);
            y.add_all(low);
            y.add_all(high);
        }
        Mark::Bar { span, base, tip, .. } => {
            if let Span::Edges(left, right) = span {
                x.add(*left);
                x.add(*right);
            }
            y.add(*base);
            y.add(*tip);
        }
        Mark::ErrorBar { low, high, .. } => {
            y.add(*low);
            y.add(*high);
        }
        Mark::Box { stats, .. } => {
            y.add(stats.whisker_low);
            y.add(stats.whisker_high);
            y.add_all(&stats.outliers);
        }
        Mark::Violin { support, inner, .. } => {
            y.add_all(support);
            y.add(inner.whisker_low);
            y.add(inner.whisker_high);
        }
        Mark::Cell { .. } => {}
    }
}

#[cfg(test)]
mod tests;
