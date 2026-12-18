//! Where the pointer finds values, and the tooltip that shows them. Points, bars, boxes and
//! cells are found one by one, each target grown to the look's least size so an 8-point dot
//! is easy to land on (the nearest point within reach wins); lines are read with a crosshair
//! that snaps to the nearest x any line has and lists every shown line's value there.
//!
//! The tooltip only adds to what the table view lists: the value leads in the text colour,
//! what it is follows, quieter, after a short stroke of its series' hue.

use egui::{Color32, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use trellis_egui::look::chart::{
    CHART_BAR_MAX, CHART_BOX_MAX, CHART_GAP, CHART_GRID, CHART_HIT, CHART_KEY, CHART_LINE,
};
use trellis_egui::look::{Palette, SPACE_XS};

use crate::paint::{Ink, cell_rect, marker, span_px};
use crate::scene::{At, Hit, HitArea, Hover, Scene, Tag, Tip, TipRow};
use crate::spec::Kind;
use crate::view::{Shown, Transform};
use crate::words::number;

/// What the pointer is over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Found {
    /// A mark: its hover target's index, and where to outline it on the screen.
    Item { index: usize, outline: Outline },
    /// The crosshair at data x `x`, and each shown line's point there.
    Cross { x: f64, points: Vec<(Tag, At)> },
}

/// How a hovered mark is outlined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Outline {
    Point(Pos2, f32),
    Rect(Rect),
}

/// What is under `pointer` in `scene`, among the shown series.
pub(crate) fn find(scene: &Scene, transform: &Transform, shown: &Shown, pointer: Pos2) -> Option<Found> {
    if !transform.plot.contains(pointer) {
        return None;
    }
    match &scene.hover {
        Hover::None => None,
        Hover::Items(hits) => find_item(scene.kind, hits, transform, shown, pointer),
        Hover::Crosshair(tracks) => {
            let shown: Vec<&crate::scene::Track> = tracks.iter().filter(|track| shown.tag(Some(track.tag))).collect();
            let wanted = transform.x.value(pointer.x);
            let x = shown
                .iter()
                .filter_map(|track| nearest(&track.points, wanted))
                .min_by(|a, b| (a[0] - wanted).abs().total_cmp(&(b[0] - wanted).abs()))?[0];
            let points = shown.iter().filter_map(|track| nearest(&track.points, x).map(|at| (track.tag, at))).collect();
            Some(Found::Cross { x, points })
        }
    }
}

/// The point of `points` (ascending in x) nearest `x` along x.
fn nearest(points: &[At], x: f64) -> Option<At> {
    let after = points.partition_point(|at| at[0] < x);
    let candidates = [after.checked_sub(1), Some(after)];
    candidates
        .into_iter()
        .flatten()
        .filter_map(|index| points.get(index).copied())
        .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
}

/// The hover target under `pointer`: of the targets that hold it, the one whose mark is
/// nearest.
fn find_item(kind: Kind, hits: &[Hit], transform: &Transform, shown: &Shown, pointer: Pos2) -> Option<Found> {
    let most = if matches!(kind, Kind::Box | Kind::Violin) { CHART_BOX_MAX } else { CHART_BAR_MAX };
    hits.iter()
        .enumerate()
        .filter(|(_, hit)| shown.tag(hit.tag))
        .filter_map(|(index, hit)| {
            let (outline, target, centre) = area_on_screen(hit.area, transform, most);
            target.contains(pointer).then(|| (index, outline, centre.distance_sq(pointer)))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(index, outline, _)| Found::Item { index, outline })
}

/// A hover target on the screen: its mark's outline, the target (grown to the least size) and
/// the mark's centre.
fn area_on_screen(area: HitArea, transform: &Transform, most: f32) -> (Outline, Rect, Pos2) {
    match area {
        HitArea::Point(at, size) => {
            let centre = transform.pos(at);
            let reach = (size / 2.0 + CHART_GAP).max(CHART_HIT / 2.0);
            (Outline::Point(centre, size), Rect::from_center_size(centre, Vec2::splat(reach * 2.0)), centre)
        }
        HitArea::Span { span, low, high } => {
            let (left, right) = span_px(transform, span, most);
            let (a, b) = (transform.y.place(low), transform.y.place(high));
            let rect = Rect::from_x_y_ranges(left..=right, a.min(b)..=a.max(b));
            (Outline::Rect(rect), grown(rect), rect.center())
        }
        HitArea::Cell(x, y) => {
            let rect = cell_rect(transform, x, y);
            (Outline::Rect(rect), rect.expand(CHART_GAP / 2.0), rect.center())
        }
    }
}

/// `rect` grown to the least target size each way, about its centre.
fn grown(rect: Rect) -> Rect {
    let size = Vec2::new(rect.width().max(CHART_HIT), rect.height().max(CHART_HIT));
    Rect::from_center_size(rect.center(), size)
}

/// Paint what shows the pointer was found: the hovered mark outlined in the text colour, or
/// the crosshair's hairline and a marker on each line.
pub(crate) fn paint_found(painter: &egui::Painter, scene: &Scene, transform: &Transform, ink: &Ink, found: &Found) {
    match found {
        Found::Item { outline: Outline::Point(centre, size), .. } => {
            painter.circle_stroke(*centre, size / 2.0 + CHART_GAP, Stroke::new(CHART_LINE, ink.text));
        }
        Found::Item { outline: Outline::Rect(rect), .. } => {
            painter.rect_stroke(*rect, 0, Stroke::new(CHART_LINE, ink.text), egui::StrokeKind::Outside);
        }
        Found::Cross { x, points } => {
            let at = transform.x.place(*x);
            let plot = transform.plot;
            painter.line_segment(
                [Pos2::new(at, plot.top()), Pos2::new(at, plot.bottom())],
                Stroke::new(CHART_GRID, ink.text_muted),
            );
            for (tag, point) in points {
                let pos = transform.pos(*point);
                marker(
                    painter,
                    pos,
                    trellis_egui::look::chart::CHART_MARKER,
                    ink.marker(scene, *tag),
                    ink.hue(scene, *tag),
                    ink.colours.plot,
                );
            }
        }
    }
}

/// The tooltip of what was found.
pub(crate) fn tip(scene: &Scene, found: &Found) -> Tip {
    match found {
        Found::Item { index, .. } => match &scene.hover {
            Hover::Items(hits) => hits.get(*index).map(|hit| hit.tip.clone()).unwrap_or_default(),
            _ => Tip::default(),
        },
        Found::Cross { x, points } => Tip {
            title: format!("{} {}", scene.x_title, number(*x)),
            rows: points
                .iter()
                .map(|(tag, at)| {
                    let name = scene.hues.get(tag.hue).map(|entry| entry.label.clone()).unwrap_or_default();
                    let style = tag.style.and_then(|style| scene.styles.get(style)).map(|entry| entry.label.clone());
                    let label = match (name.is_empty(), style) {
                        (true, None) => scene.y_title.clone(),
                        (true, Some(style)) => style,
                        (false, None) => name,
                        (false, Some(style)) => format!("{name} · {style}"),
                    };
                    TipRow { key: Some(*tag), value: number(at[1]), label }
                })
                .collect(),
        },
    }
}

/// Draw `tip` in a tooltip's `ui`.
pub(crate) fn tip_ui(ui: &mut Ui, scene: &Scene, ink: &Ink, tip: &Tip) {
    let palette = Palette::of(ui);
    if !tip.title.is_empty() {
        ui.label(RichText::new(&tip.title).color(palette.text_muted));
    }
    for row in &tip.rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_XS;
            if let Some(tag) = row.key {
                line_key(ui, ink.hue(scene, tag));
            }
            ui.label(RichText::new(&row.value).strong().color(palette.text));
            ui.label(RichText::new(&row.label).color(palette.text_muted));
        });
    }
}

/// A tooltip row's key: a short stroke of the series' hue.
fn line_key(ui: &mut Ui, colour: Color32) {
    let height = ui.spacing().interact_size.y.min(ui.text_style_height(&egui::TextStyle::Body));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(CHART_KEY, height), egui::Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(CHART_LINE, colour));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nearest point along x, either side of the asked x, ends included.
    #[test]
    fn nearest_finds_either_neighbour() {
        let points = [[0.0, 1.0], [1.0, 2.0], [3.0, 4.0]];
        assert_eq!(nearest(&points, 1.8), Some([1.0, 2.0]));
        assert_eq!(nearest(&points, 2.2), Some([3.0, 4.0]));
        assert_eq!(nearest(&points, -5.0), Some([0.0, 1.0]));
        assert_eq!(nearest(&points, 9.0), Some([3.0, 4.0]));
        assert_eq!(nearest(&[], 1.0), None);
    }

    /// A small mark's target is grown to the least size; a large one keeps its own.
    #[test]
    fn targets_are_at_least_the_least_size() {
        let small = grown(Rect::from_min_size(Pos2::ZERO, Vec2::new(4.0, 100.0)));
        assert_eq!(small.size(), Vec2::new(CHART_HIT, 100.0));
        assert_eq!(small.center(), Pos2::new(2.0, 50.0));
    }
}
