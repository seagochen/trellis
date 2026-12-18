//! A scatter plot: a point per row where x and y are both present, its colour from hue, its
//! diameter from size and its marker from style.

use trellis_egui::look::chart::CHART_MARKER;

use super::{empty, numbers, series_name, series_row, series_titles};
use crate::frame::Frame;
use crate::scene::{Hit, HitArea, Hover, Key, Mark, Scene, Tip, TipRow};
use crate::semantic::{Levels, Sizes, tag};
use crate::spec::{ChartError, Mapping, Spec};
use crate::words::number;

/// The scatter plot of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let hues = Levels::hue(frame, spec)?;
    let mut scene = empty(spec, &hues, Key::Marker);
    let (marks, hits, table) = points(frame, spec, &hues)?;
    scene.marks = marks;
    scene.hover = Hover::Items(hits);
    scene.table = table;
    if let Some(style) = Levels::style(frame, spec)? {
        scene.styles = style.entries;
    }
    scene.sizes = Sizes::of(frame, spec)?.map(|sizes| sizes.key);
    Ok(scene)
}

/// The points of `spec` over `frame` (shared with the regression plot): their marks, hover
/// targets and table.
pub(crate) fn points(
    frame: &Frame,
    spec: &Spec,
    hues: &Levels,
) -> Result<(Vec<Mark>, Vec<crate::scene::Hit>, crate::scene::Table), ChartError> {
    let xs = numbers(frame, spec, Mapping::X)?;
    let ys = numbers(frame, spec, Mapping::Y)?;
    let style = Levels::style(frame, spec)?;
    let sizes = Sizes::of(frame, spec)?;
    let x_title = spec.column(Mapping::X).unwrap_or_default();
    let y_title = spec.column(Mapping::Y).unwrap_or_default();
    let mut titles = series_titles(spec);
    titles.extend([x_title.to_owned(), y_title.to_owned()]);
    let size_title = spec.column(Mapping::Size);
    let style_title = spec.column(Mapping::Style);
    titles.extend(size_title.map(str::to_owned));
    titles.extend(style_title.map(str::to_owned));
    let mut table = crate::scene::Table { titles, rows: Vec::new() };
    let mut marks = Vec::new();
    let mut hits = Vec::new();
    for (row, (x, y)) in xs.iter().zip(ys).enumerate() {
        let (Some(tag), true) = (tag(hues, style.as_ref(), row), x.is_finite() && y.is_finite()) else {
            continue;
        };
        let size = match &sizes {
            Some(sizes) => match sizes.at(row) {
                Some(size) => size,
                None => continue,
            },
            None => CHART_MARKER,
        };
        let at = [*x, *y];
        marks.push(Mark::Point { tag, at, size });
        let mut rows = vec![TipRow::plain(number(*x), x_title), TipRow::plain(number(*y), y_title)];
        let mut cells = vec![number(*x), number(*y)];
        if let (Some(title), Some(column)) = (size_title, size_title.and_then(|name| frame.column(name).ok())) {
            let shown = cell_text(column, row);
            rows.push(TipRow::plain(shown.clone(), title));
            cells.push(shown);
        }
        if let (Some(title), Some(style)) = (style_title, &style) {
            let shown = style.label(tag.style.unwrap_or_default()).to_owned();
            rows.push(TipRow::plain(shown.clone(), title));
            cells.push(shown);
        }
        let title = series_name(hues, tag, "");
        hits.push(Hit { tag: Some(tag), area: HitArea::Point(at, size), tip: Tip { title, rows } });
        table.rows.push((Some(tag), series_row(spec, hues, tag, cells)));
    }
    Ok((marks, hits, table))
}

/// A cell of `column` at `row` as text.
fn cell_text(column: &crate::frame::Column, row: usize) -> String {
    match column {
        crate::frame::Column::Numeric(values) => values.get(row).map_or_else(String::new, |value| number(*value)),
        crate::frame::Column::Categorical(categories) => categories.get(row).unwrap_or_default().to_owned(),
    }
}
