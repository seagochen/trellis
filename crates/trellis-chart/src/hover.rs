//! Where the pointer finds values, and the tooltip that shows them. Points, bars, boxes and
//! cells are found one by one, each target grown to the look's least size so an 8-point dot
//! is easy to land on (the nearest point within reach wins); lines are read with a crosshair
//! that snaps to the nearest x any shown line has and lists each shown line's value there (a
//! line with no point within half the least target of that x, as one that has ended, is not
//! listed). What a hidden series holds is neither found nor listed.
//!
//! The tooltip only adds to what the table view lists: the value leads in the text colour,
//! what it is follows, quieter, after a short stroke of its series' hue.

use egui::{Color32, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use trellis_egui::look::chart::{CHART_GAP, CHART_GRID_WIDTH, CHART_HIT, CHART_KEY, CHART_LINE_WIDTH};
use trellis_egui::look::{Palette, SPACE_XS};

use crate::paint::{Inks, cell_rect, marker, slot_most, span_px};
use crate::scene::{At, Hit, HitArea, Hover, Scene, Tag, Tip, TipRow, Track};
use crate::spec::Kind;
use crate::view::{Shown, Transform};
use crate::words::{number, pair_words, word_with};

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
        Hover::Crosshair(tracks) => crosshair(tracks, transform, shown, pointer.x),
    }
}

/// The crosshair at the x of the shown lines' points nearest the pointer's `at` (a screen x),
/// and each shown line's point there: its nearest along x, if within half the least target
/// ([`CHART_HIT`]) of the crosshair on the screen.
fn crosshair(tracks: &[Track], transform: &Transform, shown: &Shown, at: f32) -> Option<Found> {
    let shown: Vec<&Track> = tracks.iter().filter(|track| shown.tag(Some(track.tag))).collect();
    let wanted = transform.x.value(at);
    let x = shown
        .iter()
        .filter_map(|track| nearest(&track.points, wanted))
        .min_by(|a, b| (a[0] - wanted).abs().total_cmp(&(b[0] - wanted).abs()))?[0];
    let line = transform.x.place(x);
    let near = |point: &At| (transform.x.place(point[0]) - line).abs() <= CHART_HIT / 2.0;
    let points = shown
        .iter()
        .filter_map(|track| nearest(&track.points, x).filter(near).map(|point| (track.tag, point)))
        .collect();
    Some(Found::Cross { x, points })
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
    let most = slot_most(kind);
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
pub(crate) fn paint_found(painter: &egui::Painter, scene: &Scene, transform: &Transform, ink: &Inks, found: &Found) {
    match found {
        Found::Item { outline: Outline::Point(centre, size), .. } => {
            painter.circle_stroke(*centre, size / 2.0 + CHART_GAP, Stroke::new(CHART_LINE_WIDTH, ink.text));
        }
        Found::Item { outline: Outline::Rect(rect), .. } => {
            painter.rect_stroke(*rect, 0, Stroke::new(CHART_LINE_WIDTH, ink.text), egui::StrokeKind::Outside);
        }
        Found::Cross { x, points } => {
            let at = transform.x.place(*x);
            let plot = transform.plot;
            painter.line_segment(
                [Pos2::new(at, plot.top()), Pos2::new(at, plot.bottom())],
                Stroke::new(CHART_GRID_WIDTH, ink.text_muted),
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

/// The tooltip of what was found, among the `shown` series: a target's rows of hidden series
/// (a layered histogram's bin lists every series) are left out.
pub(crate) fn tip(scene: &Scene, found: &Found, shown: &Shown) -> Tip {
    match found {
        Found::Item { index, .. } => match &scene.hover {
            Hover::Items(hits) => hits
                .get(*index)
                .map(|hit| Tip {
                    title: hit.tip.title.clone(),
                    rows: hit.tip.rows.iter().filter(|row| shown.tag(row.key)).cloned().collect(),
                })
                .unwrap_or_default(),
            _ => Tip::default(),
        },
        Found::Cross { x, points } => Tip {
            title: word_with("trellis-chart-at", &[("axis", &scene.x_title), ("value", &number(*x))]),
            rows: points
                .iter()
                .map(|(tag, at)| {
                    let name = scene.hues.get(tag.hue).map(|entry| entry.label.clone()).unwrap_or_default();
                    let style = tag.style.and_then(|style| scene.styles.get(style)).map(|entry| entry.label.clone());
                    let label = match (name.is_empty(), style) {
                        (true, None) => scene.y_title.clone(),
                        (true, Some(style)) => style,
                        (false, None) => name,
                        (false, Some(style)) => pair_words(&name, &style),
                    };
                    TipRow { key: Some(*tag), value: number(at[1]), label }
                })
                .collect(),
        },
    }
}

/// Draw `tip` in a tooltip's `ui`.
pub(crate) fn tip_ui(ui: &mut Ui, scene: &Scene, ink: &Inks, tip: &Tip) {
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
    ui.painter()
        .line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(CHART_LINE_WIDTH, colour));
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

    /// A scene of a line chart (or any kind) with `hover`, two series shown as `shown` says.
    fn scene_with(kind: Kind, hover: Hover) -> Scene {
        let spec = crate::spec::Spec { kind, mapped: Default::default(), options: crate::spec::Options::default() };
        let mut scene = crate::kinds::empty(&spec, &crate::semantic::Levels::single(0), crate::scene::Key::Stroke);
        scene.hover = hover;
        scene
    }

    /// x from 0 to 1000 over 400 points, y from 0 to 1 over 300.
    fn transform() -> Transform {
        let plot = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
        let x = crate::view::Scale { low: 0.0, high: 1000.0, from: 0.0, to: 400.0 };
        let y = crate::view::Scale { low: 0.0, high: 1.0, from: 300.0, to: 0.0 };
        Transform { x, y, plot }
    }

    fn shown(hues: [bool; 2]) -> Shown {
        Shown { hues: hues.to_vec(), styles: Vec::new() }
    }

    /// The crosshair lists a line only where it has a point at (or within half a target of)
    /// the crosshair's x: a line that ended far before is not read at its last value. A hidden
    /// line is neither snapped to nor listed.
    #[test]
    fn the_crosshair_lists_only_lines_with_a_point_there() {
        let long = Track { tag: Tag::hue(0), points: (0..=100).map(|i| [f64::from(i) * 10.0, 0.5]).collect() };
        let short = Track { tag: Tag::hue(1), points: (0..=10).map(|i| [f64::from(i), 0.25]).collect() };
        let scene = scene_with(Kind::Line, Hover::Crosshair(vec![long, short]));
        let found = |at: f32, hues: [bool; 2]| find(&scene, &transform(), &shown(hues), Pos2::new(at, 150.0));
        let listed = |found: Option<Found>| match found {
            Some(Found::Cross { x, points }) => Some((x, points.iter().map(|(tag, _)| tag.hue).collect::<Vec<_>>())),
            _ => None,
        };
        assert_eq!(listed(found(400.0, [true, true])), Some((1000.0, vec![0])), "the short line ended at 10");
        assert_eq!(listed(found(4.0, [true, true])), Some((10.0, vec![0, 1])), "both have a point at 10");
        assert_eq!(listed(found(400.0, [false, true])), Some((10.0, vec![1])), "the hidden line is not snapped to");
        assert_eq!(listed(found(400.0, [false, false])), None);
    }

    /// A target's tooltip leaves out the rows of hidden series (a layered histogram's bin).
    #[test]
    fn tips_leave_out_hidden_series() {
        let row = |hue: usize| TipRow { key: Some(Tag::hue(hue)), value: hue.to_string(), label: String::new() };
        let listing = Tip { title: "bin".into(), rows: vec![row(0), row(1), TipRow::plain("all".into(), "")] };
        let hit = Hit { tag: None, area: HitArea::Cell(0, 0), tip: listing };
        let scene = scene_with(Kind::Hist, Hover::Items(vec![hit]));
        let found = Found::Item { index: 0, outline: Outline::Rect(Rect::ZERO) };
        let values = |hues: [bool; 2]| {
            tip(&scene, &found, &shown(hues)).rows.into_iter().map(|row| row.value).collect::<Vec<_>>()
        };
        assert_eq!(values([true, true]), ["0", "1", "all"]);
        assert_eq!(values([true, false]), ["0", "all"]);
        assert_eq!(values([false, false]), ["all"]);
    }

    /// A small mark's target is grown to the least size; a large one keeps its own.
    #[test]
    fn targets_are_at_least_the_least_size() {
        let small = grown(Rect::from_min_size(Pos2::ZERO, Vec2::new(4.0, 100.0)));
        assert_eq!(small.size(), Vec2::new(CHART_HIT, 100.0));
        assert_eq!(small.center(), Pos2::new(2.0, 50.0));
    }
}
