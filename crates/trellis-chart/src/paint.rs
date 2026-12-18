//! A scene's marks painted in the look: series hues from their slots, the marks' sizes from
//! [`trellis_egui::look::chart`] (2-point lines, markers of at least 8 points in a 2-point
//! surface ring, bars no thicker than 24 points with a rounded data end and square baseline,
//! a 2-point surface gap between touching fills, areas as a wash).
//!
//! Marks are painted in layers whatever their order in the scene: washes, cells, bars, boxes
//! and violins, error bars, lines, points.

use egui::epaint::{Mesh, PathShape, PathStroke};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use trellis_egui::look::chart::data_colour;
use trellis_egui::look::chart::{
    CHART_BAR_MAX, CHART_BAR_RADIUS, CHART_BOX_MAX, CHART_GAP, CHART_LINE, CHART_MARKER, CHART_RULE, CHART_WASH,
};
use trellis_egui::look::{ChartColors, MarkerShape, Palette};

use crate::scene::{At, ColourScale, Mark, Scene, Span, Tag};
use crate::stats::boxplot::BoxStats;
use crate::view::{Shown, Transform};

/// What marks are painted with: the theme's chart colours and inks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ink {
    pub colours: ChartColors,
    /// Text, error bars and the hovered mark's outline.
    pub text: Color32,
    /// Axis ticks' and titles' text, the legend's hidden entries.
    pub text_muted: Color32,
}

impl Ink {
    /// The inks of `palette`.
    pub fn of(palette: &Palette) -> Ink {
        Ink { colours: palette.chart(), text: palette.text, text_muted: palette.text_muted }
    }

    /// The hue of `tag`'s series in `scene`: its slot's, or "Other"'s grey.
    pub fn hue(&self, scene: &Scene, tag: Tag) -> Color32 {
        let slot = scene.hues.get(tag.hue).and_then(|entry| entry.slot);
        slot.and_then(|slot| self.colours.series(slot)).unwrap_or(self.colours.other)
    }

    /// The marker of `tag`'s series: its style's when style is mapped, its hue's under high
    /// contrast, else a circle.
    pub fn marker(&self, scene: &Scene, tag: Tag) -> MarkerShape {
        match self.style_index(scene, tag) {
            Some(index) => ChartColors::marker(index),
            None => MarkerShape::Circle,
        }
    }

    /// The dash of `tag`'s series, as [`Ink::marker`] chooses.
    pub fn dash(&self, scene: &Scene, tag: Tag) -> &'static [f32] {
        match self.style_index(scene, tag) {
            Some(index) => ChartColors::dash(index),
            None => &[],
        }
    }

    fn style_index(&self, scene: &Scene, tag: Tag) -> Option<usize> {
        match tag.style {
            Some(style) => scene.styles.get(style).map(crate::scene::Entry::style_index),
            None if self.colours.redundant => scene.hues.get(tag.hue).map(crate::scene::Entry::style_index),
            None => None,
        }
    }

    /// The colour of a heatmap value placed `place` (0 to 1) on `scale`: its colour map's when
    /// it has one, else the look's diverging or sequential ramp. The heatmap's cells and its
    /// colour bar both take their colours here.
    pub fn scale_colour(&self, place: f32, scale: ColourScale) -> Color32 {
        match scale.map {
            Some(map) => data_colour(map.mapped(f64::from(place))),
            None if scale.diverging => ramp(&self.colours.diverging, place),
            None => ramp(&self.colours.sequential, place),
        }
    }
}

/// The colour `place` (0 to 1) along `stops`, between its two nearest stops.
pub(crate) fn ramp(stops: &[Color32], place: f32) -> Color32 {
    let Some(last) = stops.len().checked_sub(1) else {
        return Color32::TRANSPARENT;
    };
    let along = place.clamp(0.0, 1.0) * last as f32;
    let below = (along.floor() as usize).min(last);
    let above = (below + 1).min(last);
    match (stops.get(below), stops.get(above)) {
        (Some(low), Some(high)) => low.lerp_to_gamma(*high, along - below as f32),
        _ => Color32::TRANSPARENT,
    }
}

/// Paint `scene`'s shown marks with `ink` through `transform`.
pub(crate) fn marks(painter: &Painter, scene: &Scene, transform: &Transform, ink: &Ink, shown: &Shown) {
    let visible = |mark: &&Mark| shown.tag(mark.tag());
    for layer in 0..LAYERS {
        for mark in scene.marks.iter().filter(visible).filter(|mark| layer_of(mark) == layer) {
            mark_shape(painter, scene, transform, ink, mark);
        }
    }
}

/// How many layers marks are painted in.
const LAYERS: usize = 7;

/// The layer `mark` is painted in, bottom first.
fn layer_of(mark: &Mark) -> usize {
    match mark {
        Mark::Area { .. } => 0,
        Mark::Cell { .. } => 1,
        Mark::Bar { .. } => 2,
        Mark::Box { .. } | Mark::Violin { .. } => 3,
        Mark::ErrorBar { .. } => 4,
        Mark::Path { .. } => 5,
        Mark::Point { .. } => 6,
    }
}

/// Paint one mark.
fn mark_shape(painter: &Painter, scene: &Scene, transform: &Transform, ink: &Ink, mark: &Mark) {
    match mark {
        Mark::Point { tag, at, size } => {
            marker(painter, transform.pos(*at), *size, ink.marker(scene, *tag), ink.hue(scene, *tag), ink.colours.plot);
        }
        Mark::Path { tag, points, steps } => {
            path(painter, transform, points, *steps, ink.hue(scene, *tag), ink.dash(scene, *tag))
        }
        Mark::Area { tag, x, low, high } => {
            let lows: Vec<Pos2> = x.iter().zip(low).map(|(x, y)| transform.pos([*x, *y])).collect();
            let highs: Vec<Pos2> = x.iter().zip(high).map(|(x, y)| transform.pos([*x, *y])).collect();
            painter.add(strip(&lows, &highs, ink.hue(scene, *tag).gamma_multiply(CHART_WASH)));
        }
        Mark::Bar { tag, span, base, tip } => {
            bar(painter, bar_rect(transform, *span, *base, *tip), *tip < *base, ink.hue(scene, *tag))
        }
        Mark::ErrorBar { x, low, high } => {
            let (a, b) = (transform.pos([*x, *low]), transform.pos([*x, *high]));
            painter.line_segment([a, b], Stroke::new(CHART_RULE, ink.text));
        }
        Mark::Box { tag, centre, width, stats } => {
            box_glyph(
                painter,
                transform,
                slot_px(transform, *centre, *width, CHART_BOX_MAX),
                stats,
                ink.hue(scene, *tag),
                ink,
            );
        }
        Mark::Violin { tag, centre, width, support, half, inner } => {
            let (mid, room) = slot_px(transform, *centre, *width, CHART_BOX_MAX);
            violin(painter, transform, (mid, room / 2.0), support, half, ink.hue(scene, *tag));
            inner_box(painter, transform, mid, inner, ink.hue(scene, *tag), ink.colours.plot);
        }
        Mark::Cell { x, y, place, label } => {
            if let Some(scale) = scene.scale {
                cell(painter, cell_rect(transform, *x, *y), ink.scale_colour(*place, scale), label);
            }
        }
    }
}

/// A slot's centre and width on the screen: the slot's width less the gap, no wider than
/// `most`.
pub(crate) fn slot_px(transform: &Transform, centre: f64, width: f64, most: f32) -> (f32, f32) {
    let mid = transform.x.place(centre);
    let room = (width as f32 * transform.x.points_per_unit() - CHART_GAP).clamp(1.0, most);
    (mid, room)
}

/// A bar's rectangle on the screen: between its edges less the surface gap, or in its slot no
/// thicker than the look allows; from its base to its tip.
pub(crate) fn bar_rect(transform: &Transform, span: Span, base: f64, tip: f64) -> Rect {
    let (left, right) = span_px(transform, span, CHART_BAR_MAX);
    let (a, b) = (transform.y.place(base), transform.y.place(tip));
    Rect::from_x_y_ranges(left..=right, a.min(b)..=a.max(b))
}

/// A span's left and right on the screen, a slot no wider than `most`.
pub(crate) fn span_px(transform: &Transform, span: Span, most: f32) -> (f32, f32) {
    match span {
        Span::Edges(left, right) => {
            let (a, b) = (transform.x.place(left), transform.x.place(right));
            let half_gap = (CHART_GAP / 2.0).min((b - a).abs() / 4.0);
            (a.min(b) + half_gap, a.max(b) - half_gap)
        }
        Span::Slot { centre, width } => {
            let (mid, room) = slot_px(transform, centre, width, most);
            (mid - room / 2.0, mid + room / 2.0)
        }
    }
}

/// A heatmap cell's rectangle: its band on each axis less the surface gap.
pub(crate) fn cell_rect(transform: &Transform, x: usize, y: usize) -> Rect {
    let (x, y) = (x as f64, y as f64);
    let a = transform.pos([x - 0.5, y - 0.5]);
    let b = transform.pos([x + 0.5, y + 0.5]);
    Rect::from_two_pos(a, b).shrink(CHART_GAP / 2.0)
}

/// A bar: its data end rounded (the top, or the bottom of a negative bar), its base square.
fn bar(painter: &Painter, rect: Rect, negative: bool, fill: Color32) {
    let r = CHART_BAR_RADIUS;
    let radius = if negative {
        CornerRadius { nw: 0, ne: 0, sw: r, se: r }
    } else {
        CornerRadius { nw: r, ne: r, sw: 0, se: 0 }
    };
    painter.rect_filled(rect, radius, fill);
}

/// A line through `points`, as stairs when `steps`, solid or in `dash`.
fn path(painter: &Painter, transform: &Transform, points: &[At], steps: bool, colour: Color32, dash: &[f32]) {
    let mut screen: Vec<Pos2> = Vec::with_capacity(points.len() * if steps { 2 } else { 1 });
    for at in points {
        let pos = transform.pos(*at);
        if steps && let Some(last) = screen.last().copied() {
            screen.push(Pos2::new(pos.x, last.y));
        }
        screen.push(pos);
    }
    line(painter, screen, colour, dash);
}

/// A line through screen points, 2 points wide, solid or dashed.
pub(crate) fn line(painter: &Painter, points: Vec<Pos2>, colour: Color32, dash: &[f32]) {
    let stroke = Stroke::new(CHART_LINE, colour);
    if dash.len() < 2 {
        painter.add(PathShape::line(points, PathStroke::from(stroke)));
        return;
    }
    let dashes: Vec<f32> = dash.iter().step_by(2).copied().collect();
    let gaps: Vec<f32> = dash.iter().skip(1).step_by(2).copied().collect();
    painter.extend(Shape::dashed_line_with_offset(&points, stroke, &dashes, &gaps, 0.0));
}

/// A filled band between two edges point by point, as a strip of quads (the edges may
/// cross or bend: never one convex polygon).
pub(crate) fn strip(low: &[Pos2], high: &[Pos2], fill: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    for (index, (a, b)) in low.iter().zip(high).enumerate() {
        mesh.colored_vertex(*a, fill);
        mesh.colored_vertex(*b, fill);
        if index > 0 {
            let at = (index * 2) as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    mesh
}

/// A box summary in the slot (`mid`, `room`): its body from Q1 to Q3 as a wash with an
/// outline, the median across it, whiskers to their ends, outliers as points.
fn box_glyph(
    painter: &Painter,
    transform: &Transform,
    (mid, room): (f32, f32),
    stats: &BoxStats,
    colour: Color32,
    ink: &Ink,
) {
    let y = |value: f64| transform.y.place(value);
    let body = Rect::from_x_y_ranges(mid - room / 2.0..=mid + room / 2.0, y(stats.q3)..=y(stats.q1));
    painter.rect_filled(body, 0, colour.gamma_multiply(CHART_WASH));
    let outline = Stroke::new(CHART_LINE, colour);
    painter.rect_stroke(body, 0, outline, egui::StrokeKind::Inside);
    painter.line_segment([Pos2::new(body.left(), y(stats.median)), Pos2::new(body.right(), y(stats.median))], outline);
    let rule = Stroke::new(CHART_RULE, colour);
    painter.line_segment([Pos2::new(mid, y(stats.q3)), Pos2::new(mid, y(stats.whisker_high))], rule);
    painter.line_segment([Pos2::new(mid, y(stats.q1)), Pos2::new(mid, y(stats.whisker_low))], rule);
    let cap = room / 4.0;
    for end in [stats.whisker_low, stats.whisker_high] {
        painter.line_segment([Pos2::new(mid - cap, y(end)), Pos2::new(mid + cap, y(end))], rule);
    }
    for outlier in &stats.outliers {
        marker(painter, Pos2::new(mid, y(*outlier)), CHART_MARKER, MarkerShape::Circle, colour, ink.colours.plot);
    }
}

/// A violin around `mid`, `half` its greatest half-width on the screen: a wash with an outline.
fn violin(
    painter: &Painter,
    transform: &Transform,
    (mid, half): (f32, f32),
    support: &[f64],
    widths: &[f64],
    colour: Color32,
) {
    let left: Vec<Pos2> =
        support.iter().zip(widths).map(|(y, w)| Pos2::new(mid - half * *w as f32, transform.y.place(*y))).collect();
    let right: Vec<Pos2> =
        support.iter().zip(widths).map(|(y, w)| Pos2::new(mid + half * *w as f32, transform.y.place(*y))).collect();
    painter.add(strip(&left, &right, colour.gamma_multiply(CHART_WASH)));
    let mut outline = left;
    outline.extend(right.into_iter().rev());
    painter.add(PathShape::closed_line(outline, PathStroke::from(Stroke::new(CHART_LINE, colour))));
}

/// A violin's inner box: the whiskers' reach as a rule, the quartiles as a thick bar, the median
/// a dot in the plot's ground.
fn inner_box(painter: &Painter, transform: &Transform, mid: f32, stats: &BoxStats, colour: Color32, ground: Color32) {
    let y = |value: f64| transform.y.place(value);
    painter.line_segment(
        [Pos2::new(mid, y(stats.whisker_low)), Pos2::new(mid, y(stats.whisker_high))],
        Stroke::new(CHART_RULE, colour),
    );
    painter.line_segment(
        [Pos2::new(mid, y(stats.q1)), Pos2::new(mid, y(stats.q3))],
        Stroke::new(CHART_LINE * 2.0, colour),
    );
    painter.circle_filled(Pos2::new(mid, y(stats.median)), CHART_GAP, ground);
}

/// A heatmap cell, its value written in it when given and it fits, in white or near-black by
/// the fill's lightness.
fn cell(painter: &Painter, rect: Rect, fill: Color32, label: &str) {
    painter.rect_filled(rect, 0, fill);
    if label.is_empty() {
        return;
    }
    let font = egui::FontId::proportional(trellis_egui::look::LABEL_SIZE);
    let ink = trellis_egui::look::ink_on(fill);
    let galley = painter.layout_no_wrap(label.to_owned(), font, ink);
    if galley.size().x + CHART_GAP * 2.0 <= rect.width() && galley.size().y <= rect.height() {
        painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
}

/// A marker of `diameter` at `centre` in `fill`, ringed in `ground` (the plot's) so it stays
/// legible where it crosses a line or another point.
pub(crate) fn marker(
    painter: &Painter,
    centre: Pos2,
    diameter: f32,
    shape: MarkerShape,
    fill: Color32,
    ground: Color32,
) {
    painter.extend(marker_shapes(centre, diameter / 2.0 + CHART_GAP, shape, ground));
    painter.extend(marker_shapes(centre, diameter / 2.0, shape, fill));
}

/// The shapes of a filled marker of radius `r`.
pub(crate) fn marker_shapes(centre: Pos2, r: f32, shape: MarkerShape, fill: Color32) -> Vec<Shape> {
    let polygon = |corners: &[(f32, f32)]| {
        let points = corners.iter().map(|(x, y)| centre + Vec2::new(*x, *y) * r).collect();
        vec![Shape::convex_polygon(points, fill, Stroke::NONE)]
    };
    match shape {
        MarkerShape::Circle => vec![Shape::circle_filled(centre, r, fill)],
        MarkerShape::Square => vec![Shape::rect_filled(Rect::from_center_size(centre, Vec2::splat(r * 1.8)), 0, fill)],
        MarkerShape::Diamond => polygon(&[(0.0, -1.2), (1.2, 0.0), (0.0, 1.2), (-1.2, 0.0)]),
        MarkerShape::TriangleUp => polygon(&[(0.0, -1.25), (1.15, 0.85), (-1.15, 0.85)]),
        MarkerShape::TriangleDown => polygon(&[(0.0, 1.25), (-1.15, -0.85), (1.15, -0.85)]),
        MarkerShape::Hexagon => polygon(&HEXAGON),
        MarkerShape::Plus => bars(centre, r, fill, false),
        MarkerShape::Cross => bars(centre, r, fill, true),
    }
}

/// A hexagon's corners on the unit circle, pointy at the top.
const HEXAGON: [(f32, f32); 6] = [(0.0, -1.1), (0.95, -0.55), (0.95, 0.55), (0.0, 1.1), (-0.95, 0.55), (-0.95, -0.55)];

/// A thick + (or × when `turned`) of radius `r`: two bars as wide as a third of its span.
fn bars(centre: Pos2, r: f32, fill: Color32, turned: bool) -> Vec<Shape> {
    let reach = if turned { r * 1.15 } else { r * 1.25 };
    let half = r * 0.42;
    let arms: [(Vec2, Vec2); 2] = if turned {
        let d = std::f32::consts::FRAC_1_SQRT_2;
        [(Vec2::new(d, d), Vec2::new(-d, d)), (Vec2::new(d, -d), Vec2::new(d, d))]
    } else {
        [(Vec2::X, Vec2::Y), (Vec2::Y, Vec2::X)]
    };
    arms.iter()
        .map(|(along, across)| {
            let corners = vec![
                centre - *along * reach - *across * half,
                centre + *along * reach - *across * half,
                centre + *along * reach + *across * half,
                centre - *along * reach + *across * half,
            ];
            Shape::convex_polygon(corners, fill, Stroke::NONE)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ramp's ends are its first and last stops, its middle between the two middle ones.
    #[test]
    fn ramps_run_between_their_stops() {
        let stops = [Color32::BLACK, Color32::WHITE];
        assert_eq!(ramp(&stops, 0.0), Color32::BLACK);
        assert_eq!(ramp(&stops, 1.0), Color32::WHITE);
        assert_eq!(ramp(&stops, 2.0), Color32::WHITE);
        assert_eq!(ramp(&[], 0.5), Color32::TRANSPARENT);
    }

    /// A strip of n pairs is 2(n − 1) triangles.
    #[test]
    fn strips_are_quads() {
        let low = [Pos2::new(0.0, 10.0), Pos2::new(5.0, 10.0), Pos2::new(10.0, 10.0)];
        let high = [Pos2::new(0.0, 0.0), Pos2::new(5.0, 2.0), Pos2::new(10.0, 0.0)];
        let mesh = strip(&low, &high, Color32::WHITE);
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.indices.len(), 12);
    }
}
