//! Drawing shapes and what the tools show over a canvas. A shape's outline and fill take the
//! program's colour ([`ClassColour`]: data); everything else is the look's
//! (`trellis_egui::look::annotate`): outline widths, how translucent a fill is, the light
//! marks with their dark casing (vertex dots, the picked vertex's ring, box handles, the
//! brush's circle, a marquee). Under high contrast outlines are wider and cased, and vertices
//! are squares and the picked one a diamond, so they are told apart by shape too.

use egui::{Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use trellis_egui::canvas::View;
use trellis_egui::look::Palette;
use trellis_egui::look::annotate::{
    ANNOTATE_CURSOR, ANNOTATE_DASH, ANNOTATE_EMPHASIS, ANNOTATE_FILL, ANNOTATE_FILL_STRONG, ANNOTATE_HANDLE,
    ANNOTATE_RING, ANNOTATE_RING_WIDTH, ANNOTATE_VERTEX, ANNOTATE_VERTEX_PICKED, AnnotateColors,
};

use crate::colour::ClassColour;
use crate::geometry::{Geometry, box_handles, rotated_corners, triangulate};
use crate::hit::Handles;
use crate::tools::{MarqueeTool, PolygonTool, RectTool, SelectTool};

/// How a shape stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Emphasis {
    /// Like the others.
    #[default]
    Plain,
    /// Under the pointer: a wider outline, a firmer fill.
    Hovered,
    /// Selected: as hovered, its vertices dotted.
    Selected,
}

/// The marks' colours and widths of the theme `painter` draws in.
fn marks(painter: &Painter) -> AnnotateColors {
    Palette::of_ctx(painter.ctx()).annotate()
}

/// `points` (content units) on the screen.
fn on_screen(view: &View, points: &[Pos2]) -> Vec<Pos2> {
    points.iter().map(|point| view.to_screen(*point)).collect()
}

/// An outline through `points` (screen; `closed` back to the first) in `colour`, `width` wide;
/// cased in the marks' dark colour under high contrast.
fn outline(
    painter: &Painter,
    points: Vec<Pos2>,
    closed: bool,
    colour: egui::Color32,
    width: f32,
    marks: &AnnotateColors,
) {
    let line = |stroke: Stroke| {
        if closed { Shape::closed_line(points.clone(), stroke) } else { Shape::line(points.clone(), stroke) }
    };
    if marks.high {
        painter.add(line(Stroke::new(width + 2.0 * marks.casing_width(), marks.casing)));
    }
    painter.add(line(Stroke::new(width, colour)));
}

/// Fill the polygon `points` (screen) in `colour`, convex or not.
fn fill(painter: &Painter, points: &[Pos2], colour: egui::Color32) {
    let mut mesh = Mesh::default();
    for point in points {
        mesh.colored_vertex(*point, colour);
    }
    for [a, b, c] in triangulate(points) {
        mesh.add_triangle(a, b, c);
    }
    if !mesh.indices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// A vertex mark of `radius` at `at` (screen): a light dot on a dark casing; a square under
/// high contrast.
pub fn paint_vertex(painter: &Painter, at: Pos2, radius: f32) {
    let marks = marks(painter);
    let casing = radius + marks.casing_width();
    if marks.high {
        painter.rect_filled(Rect::from_center_size(at, Vec2::splat(2.0 * casing)), 0.0, marks.casing);
        painter.rect_filled(Rect::from_center_size(at, Vec2::splat(2.0 * radius)), 0.0, marks.mark);
    } else {
        painter.circle_filled(at, casing, marks.casing);
        painter.circle_filled(at, radius, marks.mark);
    }
}

/// The ring round a picked vertex at `at` (screen); a diamond under high contrast.
pub fn paint_ring(painter: &Painter, at: Pos2) {
    let marks = marks(painter);
    let casing = Stroke::new(ANNOTATE_RING_WIDTH + 2.0 * marks.casing_width(), marks.casing);
    let ring = Stroke::new(ANNOTATE_RING_WIDTH, marks.mark);
    if marks.high {
        let diamond: Vec<Pos2> = [Vec2::new(0.0, -1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0)]
            .iter()
            .map(|direction| at + *direction * (ANNOTATE_RING + marks.casing_width()))
            .collect();
        painter.add(Shape::closed_line(diamond.clone(), casing));
        painter.add(Shape::closed_line(diamond, ring));
    } else {
        painter.circle_stroke(at, ANNOTATE_RING, casing);
        painter.circle_stroke(at, ANNOTATE_RING, ring);
    }
}

/// The vertices `points` (content units) marked, `picked` ringed.
pub fn paint_vertices(painter: &Painter, view: &View, points: &[Pos2], picked: Option<usize>) {
    for point in on_screen(view, points) {
        paint_vertex(painter, point, ANNOTATE_VERTEX_PICKED);
    }
    if let Some(point) = picked.and_then(|index| points.get(index)) {
        paint_ring(painter, view.to_screen(*point));
    }
}

/// A shape in the program's `colour`, standing out as `emphasis` says: a translucent fill, its
/// outline, and the selected one's vertices.
pub fn paint_shape(painter: &Painter, view: &View, geometry: &Geometry, colour: ClassColour, emphasis: Emphasis) {
    let marks = marks(painter);
    let colour = colour.colour();
    let strong = emphasis != Emphasis::Plain;
    let width = marks.line() + if strong { ANNOTATE_EMPHASIS } else { 0.0 };
    if let Geometry::Point(point) = geometry {
        let at = view.to_screen(*point);
        paint_vertex(painter, at, if strong { ANNOTATE_VERTEX_PICKED } else { ANNOTATE_VERTEX });
        painter.circle_filled(at, ANNOTATE_VERTEX, colour);
        return;
    }
    let points = on_screen(view, &geometry.points());
    fill(painter, &points, colour.gamma_multiply(if strong { ANNOTATE_FILL_STRONG } else { ANNOTATE_FILL }));
    outline(painter, points, true, colour, width, &marks);
    if emphasis == Emphasis::Selected && geometry.has_vertices() {
        paint_vertices(painter, view, &geometry.points(), None);
    }
}

/// A region's outlines (content units, as `Mask::outline` gives them) in the program's
/// `colour`.
pub fn paint_rings(painter: &Painter, view: &View, rings: &[Vec<Pos2>], colour: ClassColour, emphasis: Emphasis) {
    let marks = marks(painter);
    let width = marks.line() + if emphasis == Emphasis::Plain { 0.0 } else { ANNOTATE_EMPHASIS };
    for ring in rings {
        outline(painter, on_screen(view, ring), true, colour.colour(), width, &marks);
    }
}

/// The handles of the box `geometry`: eight squares that resize it, or (turning) a ring on
/// each corner. Nothing for a shape that is not a box.
pub fn paint_handles(painter: &Painter, view: &View, geometry: &Geometry, handles: Handles) {
    let Some((rect, degrees)) = geometry.as_box() else { return };
    let marks = marks(painter);
    match handles {
        Handles::Resize => {
            for handle in box_handles(rect, degrees) {
                let at = view.to_screen(handle.at);
                let casing = ANNOTATE_HANDLE + 2.0 * marks.casing_width();
                painter.rect_filled(Rect::from_center_size(at, Vec2::splat(casing)), 0.0, marks.casing);
                painter.rect_filled(Rect::from_center_size(at, Vec2::splat(ANNOTATE_HANDLE)), 0.0, marks.mark);
            }
        }
        Handles::Turn => {
            for corner in rotated_corners(rect, degrees) {
                paint_vertex(painter, view.to_screen(corner), ANNOTATE_HANDLE / 2.0);
                paint_ring(painter, view.to_screen(corner));
            }
        }
    }
}

/// What the select tool shows of the selected shape among `shapes`: its handles (a box) or
/// its picked vertex's ring. The shapes themselves are the program's to draw, the selected
/// one with [`Emphasis::Selected`] and, while dragged, as [`SelectTool::preview`] says.
pub fn paint_selection_marks(painter: &Painter, view: &View, tool: &SelectTool, shapes: &[Geometry]) {
    let Some(index) = tool.selected() else { return };
    let geometry = match tool.preview() {
        Some((dragged, geometry)) if dragged == index => geometry,
        _ => match shapes.get(index) {
            Some(geometry) => geometry,
            None => return,
        },
    };
    paint_handles(painter, view, geometry, tool.handles());
    if let Some(point) = tool.picked_vertex().and_then(|vertex| geometry.points().get(vertex).copied()) {
        paint_ring(painter, view.to_screen(point));
    }
}

/// The outline a polygon tool is placing, in the program's `colour`: its points, the line
/// through them and on to where the next point would go, the picked point ringed.
pub fn paint_placing(painter: &Painter, view: &View, tool: &PolygonTool, colour: ClassColour) {
    if !tool.is_placing() {
        return;
    }
    let marks = marks(painter);
    let mut points = tool.points().to_vec();
    points.extend(tool.preview(view));
    outline(painter, on_screen(view, &points), false, colour.colour(), marks.line(), &marks);
    paint_vertices(painter, view, tool.points(), tool.picked());
}

/// The box a rect tool is dragging out, in the program's `colour`.
pub fn paint_drawing(painter: &Painter, view: &View, tool: &RectTool, colour: ClassColour) {
    if let Some(rect) = tool.drawing() {
        let marks = marks(painter);
        let screen = view.rect_to_screen(rect);
        if marks.high {
            let casing = Stroke::new(marks.line() + 2.0 * marks.casing_width(), marks.casing);
            painter.rect_stroke(screen, 0.0, casing, StrokeKind::Middle);
        }
        painter.rect_stroke(screen, 0.0, Stroke::new(marks.line(), colour.colour()), StrokeKind::Middle);
    }
}

/// The outline a marquee is drawing: dashed light on a dark casing.
pub fn paint_marquee(painter: &Painter, view: &View, tool: &MarqueeTool) {
    let Some(points) = tool.outline() else { return };
    let mut path = match points {
        [a, b] => crate::geometry::rect_corners(Rect::from_two_pos(view.to_screen(*a), view.to_screen(*b))).to_vec(),
        _ => on_screen(view, points),
    };
    if path.len() < 2 {
        return;
    }
    if let Some(first) = path.first().copied() {
        path.push(first);
    }
    let marks = marks(painter);
    painter.add(Shape::line(path.clone(), Stroke::new(ANNOTATE_CURSOR + 2.0 * marks.casing_width(), marks.casing)));
    let [dash, gap] = ANNOTATE_DASH;
    painter.extend(Shape::dashed_line(&path, Stroke::new(ANNOTATE_CURSOR, marks.mark), dash, gap));
}

/// A round brush's reach: a light circle on a dark casing, `radius` screen points round `at`
/// (a brush's radius in content units times the view's zoom).
pub fn paint_brush_cursor(painter: &Painter, at: Pos2, radius: f32) {
    let marks = marks(painter);
    painter.circle_stroke(at, radius, Stroke::new(ANNOTATE_CURSOR + 2.0 * marks.casing_width(), marks.casing));
    painter.circle_stroke(at, radius, Stroke::new(ANNOTATE_CURSOR, marks.mark));
}
