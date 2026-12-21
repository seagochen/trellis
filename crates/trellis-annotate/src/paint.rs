//! Drawing shapes and what the tools show over a canvas. A shape's outline and fill take the
//! program's ink, its data's as `Ink::Data(ClassColour)` (taken as a hue, as it is:
//! [`Ink::hue_ctx`]); everything else is the look's
//! (`trellis_egui::look::annotate`): outline widths, how translucent a fill is, the light
//! marks with their dark casing (vertex dots, the picked vertex's ring, box handles). Under
//! high contrast outlines are wider and cased, and vertices are squares and the picked one a
//! diamond, so they are told apart by shape too. Each function gives back where it painted
//! ([`Rect::NOTHING`] for nothing).

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::{
    ANNOTATE_EMPHASIS_WIDTH, ANNOTATE_FILL_OPACITY, ANNOTATE_FILL_STRONG_OPACITY, ANNOTATE_HANDLE, ANNOTATE_RING,
    ANNOTATE_RING_WIDTH, ANNOTATE_VERTEX, ANNOTATE_VERTEX_PICKED, AnnotateColours,
};
use trellis_egui::look::{Ink, Palette};

use crate::geometry::{Geometry, box_handles, rotated_corners, triangulate};
use crate::hit::Handles;
use crate::tools::{PolygonTool, RectTool, SelectTool};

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
fn marks(painter: &Painter) -> AnnotateColours {
    Palette::of_ctx(painter.ctx()).annotate()
}

/// `points` (content units) on the screen.
fn on_screen(view: &View, points: &[Pos2]) -> Vec<Pos2> {
    points.iter().map(|point| view.to_screen(*point)).collect()
}

/// A mark in `colour` over its dark casing: `shape(grown, colour)` is the mark grown by
/// `grown` on each side, drawn first grown by the casing width in the casing's colour, then
/// as itself. Every cased mark and outline is drawn here, so the casing is one rule. Where
/// it was painted: the casing's bounds.
fn cased(painter: &Painter, marks: &AnnotateColours, colour: Color32, shape: impl Fn(f32, Color32) -> Shape) -> Rect {
    let casing = shape(marks.casing_width, marks.casing);
    let bounds = casing.visual_bounding_rect();
    painter.add(casing);
    painter.add(shape(0.0, colour));
    bounds
}

/// An outline in `colour`, `width` wide, along `path` (the shape it makes with a stroke);
/// cased in the marks' dark colour under high contrast; where it was painted.
fn outline(
    painter: &Painter,
    marks: &AnnotateColours,
    colour: Color32,
    width: f32,
    path: impl Fn(Stroke) -> Shape,
) -> Rect {
    let line = |grown: f32, colour: Color32| path(Stroke::new(width + 2.0 * grown, colour));
    if marks.high_contrast {
        return cased(painter, marks, colour, line);
    }
    let shape = line(0.0, colour);
    let bounds = shape.visual_bounding_rect();
    painter.add(shape);
    bounds
}

/// Fill the polygon `points` (screen) in `colour`, convex or not.
fn fill(painter: &Painter, points: &[Pos2], colour: Color32) {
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
/// high contrast; where it was painted.
pub fn paint_vertex(painter: &Painter, at: Pos2, radius: f32) -> Rect {
    let marks = marks(painter);
    if marks.high_contrast {
        cased(painter, &marks, marks.mark, |grown, colour| {
            Shape::rect_filled(Rect::from_center_size(at, Vec2::splat(2.0 * (radius + grown))), 0.0, colour)
        })
    } else {
        cased(painter, &marks, marks.mark, |grown, colour| Shape::circle_filled(at, radius + grown, colour))
    }
}

/// The ring round a picked vertex at `at` (screen); a diamond under high contrast. Where it
/// was painted.
pub fn paint_ring(painter: &Painter, at: Pos2) -> Rect {
    let marks = marks(painter);
    let ring = |grown: f32, colour: Color32| Stroke::new(ANNOTATE_RING_WIDTH + 2.0 * grown, colour);
    if marks.high_contrast {
        let diamond: Vec<Pos2> = [Vec2::new(0.0, -1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0)]
            .iter()
            .map(|direction| at + *direction * (ANNOTATE_RING + marks.casing_width))
            .collect();
        cased(painter, &marks, marks.mark, |grown, colour| Shape::closed_line(diamond.clone(), ring(grown, colour)))
    } else {
        cased(painter, &marks, marks.mark, |grown, colour| Shape::circle_stroke(at, ANNOTATE_RING, ring(grown, colour)))
    }
}

/// The vertices `points` (content units) marked, `picked` ringed; where they were painted.
pub fn paint_vertices(painter: &Painter, view: &View, points: &[Pos2], picked: Option<usize>) -> Rect {
    let mut painted = Rect::NOTHING;
    for point in on_screen(view, points) {
        painted = painted.union(paint_vertex(painter, point, ANNOTATE_VERTEX_PICKED));
    }
    if let Some(point) = picked.and_then(|index| points.get(index)) {
        painted = painted.union(paint_ring(painter, view.to_screen(*point)));
    }
    painted
}

/// A shape in the program's `ink` (data as it is), standing out as `emphasis` says: a
/// translucent fill, its outline, and the selected one's vertices; where it was painted.
pub fn paint_shape(painter: &Painter, view: &View, geometry: &Geometry, ink: Ink, emphasis: Emphasis) -> Rect {
    let marks = marks(painter);
    let colour = ink.hue_ctx(painter.ctx());
    let strong = emphasis != Emphasis::Plain;
    let width = marks.line_width + if strong { ANNOTATE_EMPHASIS_WIDTH } else { 0.0 };
    if let Geometry::Point(point) = geometry {
        let at = view.to_screen(*point);
        let painted = paint_vertex(painter, at, if strong { ANNOTATE_VERTEX_PICKED } else { ANNOTATE_VERTEX });
        painter.circle_filled(at, ANNOTATE_VERTEX, colour);
        return painted;
    }
    let points = on_screen(view, &geometry.points());
    fill(
        painter,
        &points,
        colour.gamma_multiply(if strong { ANNOTATE_FILL_STRONG_OPACITY } else { ANNOTATE_FILL_OPACITY }),
    );
    let painted = outline(painter, &marks, colour, width, |stroke| Shape::closed_line(points.clone(), stroke));
    if emphasis == Emphasis::Selected && geometry.has_vertices() {
        return painted.union(paint_vertices(painter, view, &geometry.points(), None));
    }
    painted
}

/// The handles of the box `geometry`: eight squares that resize it, or (turning) a ring on
/// each corner. Nothing for a shape that is not a box. Where they were painted.
pub fn paint_handles(painter: &Painter, view: &View, geometry: &Geometry, handles: Handles) -> Rect {
    let Some((rect, degrees)) = geometry.as_box() else { return Rect::NOTHING };
    let marks = marks(painter);
    let mut painted = Rect::NOTHING;
    match handles {
        Handles::Resize => {
            for handle in box_handles(rect, degrees) {
                let at = view.to_screen(handle.at);
                painted = painted.union(cased(painter, &marks, marks.mark, |grown, colour| {
                    Shape::rect_filled(
                        Rect::from_center_size(at, Vec2::splat(ANNOTATE_HANDLE + 2.0 * grown)),
                        0.0,
                        colour,
                    )
                }));
            }
        }
        Handles::Turn => {
            for corner in rotated_corners(rect, degrees) {
                painted = painted.union(paint_vertex(painter, view.to_screen(corner), ANNOTATE_HANDLE / 2.0));
                painted = painted.union(paint_ring(painter, view.to_screen(corner)));
            }
        }
    }
    painted
}

/// What the select tool shows of the selected shape among `shapes`: its handles (a box) or
/// its picked vertex's ring. The shapes themselves are the program's to draw, the selected
/// one with [`Emphasis::Selected`] and, while dragged, as [`SelectTool::preview`] says.
/// Where the marks were painted.
pub fn paint_selection_marks(painter: &Painter, view: &View, tool: &SelectTool, shapes: &[Geometry]) -> Rect {
    let Some((index, stored)) = tool.selection(shapes) else { return Rect::NOTHING };
    let geometry = match tool.preview() {
        Some((dragged, geometry)) if dragged == index => geometry,
        _ => stored,
    };
    let painted = paint_handles(painter, view, geometry, tool.handles());
    match tool.picked_point(shapes) {
        Some(point) => painted.union(paint_ring(painter, view.to_screen(point))),
        None => painted,
    }
}

/// The outline a polygon tool is placing, in the program's `ink` (data as it is): its points,
/// the line through them and on to where the next point would go, the picked point ringed.
/// Where it was painted.
pub fn paint_placing(painter: &Painter, view: &View, tool: &PolygonTool, ink: Ink) -> Rect {
    if !tool.is_placing() {
        return Rect::NOTHING;
    }
    let marks = marks(painter);
    let mut points = tool.points().to_vec();
    points.extend(tool.preview(view));
    let points = on_screen(view, &points);
    let colour = ink.hue_ctx(painter.ctx());
    let painted = outline(painter, &marks, colour, marks.line_width, |stroke| Shape::line(points.clone(), stroke));
    painted.union(paint_vertices(painter, view, tool.points(), tool.picked()))
}

/// The box a rect tool is dragging out, in the program's `ink` (data as it is); where it was
/// painted.
pub fn paint_drawing(painter: &Painter, view: &View, tool: &RectTool, ink: Ink) -> Rect {
    let Some(rect) = tool.drawing() else { return Rect::NOTHING };
    let marks = marks(painter);
    let screen = view.rect_to_screen(rect);
    outline(painter, &marks, ink.hue_ctx(painter.ctx()), marks.line_width, |stroke| {
        Shape::rect_stroke(screen, 0.0, stroke, StrokeKind::Middle)
    })
}
