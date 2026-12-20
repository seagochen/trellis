//! A regression plot: the scatter of x and y and, per hue series, its least-squares line with
//! the confidence band of the mean response (seaborn's `regplot`, its band analytic here).

use super::scatter::points;
use super::{empty, series_name};
use crate::frame::Frame;
use crate::scene::{Hover, Key, Mark, Scene, Tag, TipRow};
use crate::semantic::Levels;
use crate::spec::{ChartError, Spec};
use crate::stats::StatError;
use crate::stats::regression::{LinearFit, linear_fit};
use crate::words::{interval_titles, number, word, word_with};

/// How many points a fitted line is drawn through.
const LINE_POINTS: usize = 100;

/// The marks of `fit` for series `tag`: its band at `level` where it has one (from three
/// points; the level is checked with the spec), then its line.
fn fitted(fit: &LinearFit, tag: Tag, level: f64) -> Result<Vec<Mark>, ChartError> {
    let path = |x: &[f64], y: &[f64]| Mark::Path {
        tag,
        points: x.iter().zip(y).map(|(x, y)| [*x, *y]).collect(),
        steps: false,
    };
    match fit.curve(LINE_POINTS, level) {
        Ok(curve) => {
            let line = path(&curve.x, &curve.y);
            Ok(vec![Mark::Area { tag, x: curve.x, low: curve.low, high: curve.high }, line])
        }
        // Two points: no degrees of freedom left for a band.
        Err(StatError::TooFew { .. }) => {
            let (x, y) = fit.line(LINE_POINTS)?;
            Ok(vec![path(&x, &y)])
        }
        Err(error) => Err(error.into()),
    }
}

/// The regression plot of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec) -> Result<Scene, ChartError> {
    let hues = Levels::hue(frame, spec)?;
    let mut scene = empty(spec, &hues, Key::Marker);
    let (marks, mut hits, mut table) = points(frame, spec, &hues)?;
    let level = spec.options.level;
    let band_word = word_with("trellis-chart-ci", &[("level", &number(level))]);
    let fitted_word = word("trellis-chart-fitted");
    table.titles.push(fitted_word.clone());
    table.titles.extend(interval_titles(&band_word));
    let mut lines = Vec::new();
    for hue in 0..hues.entries.len() {
        let tag = Tag::hue(hue);
        let (xs, ys): (Vec<f64>, Vec<f64>) = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Point { tag: of, at, .. } if of.hue == hue => Some((at[0], at[1])),
                _ => None,
            })
            .unzip();
        // A series with too few points, or x that does not vary, has no line: its points stay.
        let Ok(fit) = linear_fit(&xs, &ys) else {
            continue;
        };
        lines.extend(fitted(&fit, tag, level)?);
        // Each point's row and tooltip also give the line and its band at its x.
        let rows = table.rows.iter_mut().filter(|(of, _)| of.is_some_and(|of| of.hue == hue));
        for ((_, cells), (hit, x)) in
            rows.zip(hits.iter_mut().filter(|hit| hit.tag.is_some_and(|of| of.hue == hue)).zip(&xs))
        {
            let predicted = fit.predict(*x);
            let half = fit.half_width(*x, level).unwrap_or(f64::NAN);
            cells.extend([number(predicted), number(predicted - half), number(predicted + half)]);
            hit.tip.rows.push(TipRow::plain(number(predicted), fitted_word.clone()));
            if hit.tip.title.is_empty() {
                hit.tip.title = series_name(&hues, tag, "");
            }
        }
    }
    // Bands under the points, lines over the bands.
    lines.extend(marks);
    scene.marks = lines;
    scene.hover = Hover::Items(hits);
    scene.table = table;
    Ok(scene)
}
