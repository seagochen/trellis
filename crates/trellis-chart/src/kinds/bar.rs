//! Bars over categories: a bar chart's estimate of y in each category (its mean, with an
//! error bar) or a count chart's rows in each; with hue, the series' bars side by side in the
//! category's band. While the data keeps changing a bootstrap error bar may be recalled from
//! the last scene instead ([`Stats::Recall`]).

use super::{Stats, categories, empty, grouped, numbers, series_name, series_row, series_titles, slot, stat_title};
use crate::frame::Frame;
use crate::scene::{Axis, Hit, HitArea, Hover, Key, Mark, Scene, Span, Tag, Tip, TipRow};
use crate::semantic::Levels;
use crate::spec::{ChartError, Kind, Mapping, Spec};
use crate::stats::estimate::{ErrorBar, mean_estimate};
use crate::words::{interval_word, number, word};

/// The bar or count chart of `spec` over `frame`.
pub(crate) fn build(frame: &Frame, spec: &Spec, stats: Stats<'_>) -> Result<Scene, ChartError> {
    let (levels, codes) = categories(frame, spec, Mapping::X)?;
    let hues = Levels::hue(frame, spec)?;
    let counting = spec.kind == Kind::Count;
    let values = if counting { None } else { Some(numbers(frame, spec, Mapping::Y)?) };
    let groups = grouped(&codes, levels.len(), &hues, values);
    let mut scene = empty(spec, &hues, Key::Swatch);
    let error = if counting { ErrorBar::None } else { spec.options.errorbar };
    let recall = match (stats, error) {
        (Stats::Recall(recall), ErrorBar::Ci { .. }) => Some(recall),
        _ => None,
    };
    if counting {
        scene.y_title = stat_title("trellis-chart-count-label");
    }
    let interval = interval_word(error);
    let mut titles = series_titles(spec);
    titles.extend([scene.x_title.clone(), scene.y_title.clone()]);
    if error != ErrorBar::None {
        titles.extend([
            format!("{interval} {}", word("trellis-chart-low")),
            format!("{interval} {}", word("trellis-chart-high")),
        ]);
    }
    if !counting {
        titles.push(word("trellis-chart-n"));
    }
    scene.table.titles = titles;
    let mut hits = Vec::new();
    let series = hues.entries.len();
    for (level, by_hue) in groups.iter().enumerate() {
        for (hue, values) in by_hue.iter().enumerate() {
            if values.is_empty() {
                continue;
            }
            let tag = Tag::hue(hue);
            let (centre, width) = slot(level, hue, series);
            let (value, interval_ends, n) = if counting {
                (values.len() as f64, None, values.len())
            } else if let Some(recall) = recall {
                let estimate = mean_estimate(values, ErrorBar::None)?;
                (estimate.value, recall.error(centre), estimate.n)
            } else {
                let estimate = mean_estimate(values, error)?;
                (estimate.value, estimate.interval, estimate.n)
            };
            let span = Span::Slot { centre, width };
            scene.marks.push(Mark::Bar { tag, span, base: 0.0, tip: value });
            let mut rows =
                vec![TipRow { key: Some(tag), value: number(value), label: series_name(&hues, tag, &scene.y_title) }];
            let mut cells = vec![levels[level].clone(), number(value)];
            if let Some((low, high)) = interval_ends {
                scene.marks.push(Mark::ErrorBar { x: centre, low, high });
                rows.push(TipRow::plain(format!("{} – {}", number(low), number(high)), interval.clone()));
            }
            if error != ErrorBar::None {
                let (low, high) = interval_ends.unwrap_or((f64::NAN, f64::NAN));
                cells.extend([number(low), number(high)]);
            }
            if !counting {
                rows.push(TipRow::plain(n.to_string(), word("trellis-chart-n")));
                cells.push(n.to_string());
            }
            let (low, high) = interval_ends
                .map_or((value.min(0.0), value.max(0.0)), |(lo, hi)| (lo.min(0.0).min(value), hi.max(0.0).max(value)));
            hits.push(Hit {
                tag: Some(tag),
                area: HitArea::Span { span, low, high },
                tip: Tip { title: levels[level].clone(), rows },
            });
            scene.table.rows.push((Some(tag), series_row(spec, &hues, tag, cells)));
        }
    }
    scene.x = Axis::Categorical(levels);
    scene.hover = Hover::Items(hits);
    Ok(scene)
}
