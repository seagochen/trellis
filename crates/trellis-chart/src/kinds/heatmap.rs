//! A heatmap: a cell for each pair of x and y categories that has values, coloured by their
//! mean on the look's sequential scale, or on its diverging scale around a given midpoint, or on
//! a colour map when the chart names one.

use super::{categories, empty, numbers};
use crate::colormap::Shading;
use crate::frame::Frame;
use crate::scene::{Axis, ColourScale, Hit, HitArea, Hover, Key, Mark, Scene, Tip, TipRow};
use crate::semantic::Levels;
use crate::spec::{ChartError, Mapping, Spec};
use crate::stats::mean;
use crate::words::{number, word};

/// The heatmap of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let (columns, x_codes) = categories(frame, spec, Mapping::X)?;
    let (rows, y_codes) = categories(frame, spec, Mapping::Y)?;
    let values = numbers(frame, spec, Mapping::Value)?;
    let mut cells = vec![vec![Vec::new(); columns.len()]; rows.len()];
    for ((x, y), value) in x_codes.iter().zip(&y_codes).zip(values) {
        if let (Some(x), Some(y), true) = (x, y, value.is_finite())
            && let Some(cell) = cells.get_mut(*y).and_then(|row| row.get_mut(*x))
        {
            cell.push(*value);
        }
    }
    let means: Vec<(usize, usize, f64, usize)> = cells
        .iter()
        .enumerate()
        .flat_map(|(y, row)| row.iter().enumerate().filter_map(move |(x, cell)| Some((x, y, mean(cell)?, cell.len()))))
        .collect();
    let scale = colour_scale(&means, spec.options.center, spec.colormap).ok_or(ChartError::NoData)?;
    let value_title = spec.column(Mapping::Value).unwrap_or_default().to_owned();
    let mut scene = empty(spec, &Levels::single(0), Key::Swatch);
    scene.table.titles =
        vec![scene.y_title.clone(), scene.x_title.clone(), value_title.clone(), word("trellis-chart-n")];
    let mut hits = Vec::new();
    for (x, y, value, n) in means {
        let place = if scale.high > scale.low { ((value - scale.low) / (scale.high - scale.low)) as f32 } else { 0.5 };
        let label = number(value);
        let written = if spec.options.annotate { label.clone() } else { String::new() };
        scene.marks.push(Mark::Cell { x, y, place: place.clamp(0.0, 1.0), label: written });
        let title = format!("{} · {}", rows[y], columns[x]);
        let tip_rows = vec![
            TipRow::plain(label.clone(), value_title.clone()),
            TipRow::plain(n.to_string(), word("trellis-chart-n")),
        ];
        hits.push(Hit { tag: None, area: HitArea::Cell(x, y), tip: Tip { title, rows: tip_rows } });
        scene.table.rows.push((None, vec![rows[y].clone(), columns[x].clone(), label, n.to_string()]));
    }
    scene.x = Axis::Categorical(columns);
    scene.y = Axis::Categorical(rows);
    scene.scale = Some(scale);
    scene.hover = Hover::Items(hits);
    Ok(scene)
}

/// The colour scale over the cells' means: least to greatest, or symmetric around `center`; in
/// `map` when given, else the look's ramps.
fn colour_scale(
    means: &[(usize, usize, f64, usize)],
    center: Option<f64>,
    map: Option<Shading>,
) -> Option<ColourScale> {
    let (low, high) =
        means.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), cell| (lo.min(cell.2), hi.max(cell.2)));
    if low > high {
        return None;
    }
    Some(match center {
        Some(center) if center.is_finite() => {
            let reach = (high - center).abs().max((center - low).abs());
            let reach = if reach > 0.0 { reach } else { 1.0 };
            ColourScale { low: center - reach, high: center + reach, diverging: true, map }
        }
        _ => ColourScale { low, high, diverging: false, map },
    })
}
