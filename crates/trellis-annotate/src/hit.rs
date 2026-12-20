//! What the pointer is on: a shape, a vertex, an edge of the selected polygon or a handle of
//! the selected box. Every reach is in screen points, from the look
//! ([`ANNOTATE_GRAB`], [`ANNOTATE_HANDLE_REACH`], [`ANNOTATE_TURN_REACH`]), so what can be
//! grabbed stays the same size on the screen whatever the zoom.

use egui::Pos2;
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::{ANNOTATE_GRAB, ANNOTATE_HANDLE_REACH, ANNOTATE_TURN_REACH};

use crate::geometry::{Edges, Geometry, box_handles, nearest_edge, rotated_corners};

/// What the selected box's handles do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Handles {
    /// Eight handles that resize it.
    #[default]
    Resize,
    /// Its four corners turn it about its centre.
    Turn,
}

/// A handle of the selected box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// Resize: the edges it moves.
    Edges(Edges),
    /// Turn the box about its centre.
    Turn,
}

/// What a press with the select tool is on. Looked for in this order: a handle of the selected
/// box, a vertex of the selected shape, an edge of the selected polygon, a vertex of any shape,
/// the topmost shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// A handle of the selected box.
    Handle(Grip),
    /// Vertex `index` of shape `shape`.
    Vertex {
        /// The shape's index.
        shape: usize,
        /// The vertex's index in [`Geometry::points`].
        index: usize,
    },
    /// The selected polygon's edge from vertex `edge`, at `at` (content units).
    Edge {
        /// The vertex the edge starts from.
        edge: usize,
        /// The point on it nearest the pointer, inside the content.
        at: Pos2,
    },
    /// Inside shape `shape` (the topmost there).
    Shape(usize),
}

/// Of `points` (screen, each with what it stands for), the one nearest `at` (screen) within
/// `reach`: what it stands for. The nearest wins, not the first; between two as near, the
/// earlier.
pub fn nearest_point<T>(points: impl IntoIterator<Item = (T, Pos2)>, at: Pos2, reach: f32) -> Option<T> {
    points
        .into_iter()
        .map(|(item, point)| (item, point.distance(at)))
        .filter(|(_, distance)| *distance <= reach)
        .fold(None, |nearest: Option<(T, f32)>, (item, distance)| match nearest {
            Some((_, best)) if best <= distance => nearest,
            _ => Some((item, distance)),
        })
        .map(|(item, _)| item)
}

/// The edge of the outline `points` (content units; `closed` back to the first) nearest
/// `pointer` (screen) within [`ANNOTATE_GRAB`]: the vertex it starts from and the point on it
/// (content units, inside the content).
pub fn edge_at(points: &[Pos2], closed: bool, view: &View, pointer: Pos2) -> Option<(usize, Pos2)> {
    let screen: Vec<Pos2> = points.iter().map(|point| view.to_screen(*point)).collect();
    nearest_edge(&screen, closed, pointer)
        .filter(|(_, _, distance)| *distance <= ANNOTATE_GRAB)
        .map(|(edge, point, _)| (edge, view.to_content_clamped(point)))
}

/// The vertices of `geometry` (shape `shape`) on the screen, each with what it stands for;
/// none for a box, which has handles instead.
fn vertices(shape: usize, geometry: &Geometry, view: &View) -> Vec<((usize, usize), Pos2)> {
    if !geometry.has_vertices() {
        return Vec::new();
    }
    geometry.points().iter().enumerate().map(|(index, point)| ((shape, index), view.to_screen(*point))).collect()
}

/// The vertex of the selected shape nearest `pointer` (screen) within [`ANNOTATE_GRAB`]: the
/// shape's index and the vertex's.
fn selected_vertex_at(
    shapes: &[Geometry],
    selected: Option<usize>,
    view: &View,
    pointer: Pos2,
) -> Option<(usize, usize)> {
    let index = selected?;
    nearest_point(vertices(index, shapes.get(index)?, view), pointer, ANNOTATE_GRAB)
}

/// The vertex (of a quad, a polygon or a point) nearest `pointer` (screen) within
/// [`ANNOTATE_GRAB`]: the selected shape's first, then the nearest of all the shapes' (the
/// topmost between two as near). The shape's index and the vertex's.
pub fn vertex_at(shapes: &[Geometry], selected: Option<usize>, view: &View, pointer: Pos2) -> Option<(usize, usize)> {
    selected_vertex_at(shapes, selected, view, pointer).or_else(|| {
        let all = shapes.iter().enumerate().rev().flat_map(|(index, geometry)| vertices(index, geometry, view));
        nearest_point(all, pointer, ANNOTATE_GRAB)
    })
}

/// The topmost (last) of `shapes` under `point` (content units).
pub fn shape_at(shapes: &[Geometry], point: Pos2) -> Option<usize> {
    shapes.iter().rposition(|geometry| geometry.contains(point))
}

/// The handle of the box `geometry` under `pointer` (screen): the edges it moves, or a corner
/// that turns it, as `handles` says; `None` for a shape that is not a box.
pub fn handle_at(geometry: &Geometry, handles: Handles, view: &View, pointer: Pos2) -> Option<Grip> {
    let (rect, degrees) = geometry.as_box()?;
    match handles {
        Handles::Resize => nearest_point(
            box_handles(rect, degrees).map(|handle| (handle.edges, view.to_screen(handle.at))),
            pointer,
            ANNOTATE_HANDLE_REACH,
        )
        .map(Grip::Edges),
        Handles::Turn => nearest_point(
            rotated_corners(rect, degrees).map(|corner| ((), view.to_screen(corner))),
            pointer,
            ANNOTATE_TURN_REACH,
        )
        .map(|()| Grip::Turn),
    }
}

/// What `pointer` (screen) is on, looked for in this order: a handle of the selected box, a
/// vertex of the selected shape, an edge of the selected polygon, a vertex of any shape, the
/// topmost shape. What is drawn on the selected shape comes before the other shapes' vertices,
/// which are not drawn.
pub fn hit(shapes: &[Geometry], selected: Option<usize>, handles: Handles, view: &View, pointer: Pos2) -> Option<Hit> {
    let chosen = selected.and_then(|index| shapes.get(index));
    if let Some(grip) = chosen.and_then(|geometry| handle_at(geometry, handles, view, pointer)) {
        return Some(Hit::Handle(grip));
    }
    if let Some((shape, index)) = selected_vertex_at(shapes, selected, view, pointer) {
        return Some(Hit::Vertex { shape, index });
    }
    if let Some(Geometry::Polygon(points)) = chosen
        && let Some((edge, at)) = edge_at(points, true, view, pointer)
    {
        return Some(Hit::Edge { edge, at });
    }
    if let Some((shape, index)) = vertex_at(shapes, selected, view, pointer) {
        return Some(Hit::Vertex { shape, index });
    }
    shape_at(shapes, view.to_content(pointer)).map(Hit::Shape)
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2, vec2};

    use super::*;

    /// Content 100 × 100 at `zoom`, its origin at the screen's (10, 20).
    fn view(zoom: f32) -> View {
        View {
            rect: Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1000.0)),
            zoom,
            origin: pos2(10.0, 20.0),
            size: vec2(100.0, 100.0),
        }
    }

    #[test]
    fn the_nearest_point_within_reach_wins_not_the_first() {
        let points = [("far", pos2(6.0, 0.0)), ("near", pos2(0.0, 1.0)), ("out", pos2(20.0, 0.0))];
        assert_eq!(nearest_point(points, Pos2::ZERO, ANNOTATE_GRAB), Some("near"));
        assert_eq!(nearest_point(points, pos2(40.0, 0.0), ANNOTATE_GRAB), None, "none within reach");
        let tie = [("first", pos2(3.0, 0.0)), ("second", pos2(-3.0, 0.0))];
        assert_eq!(nearest_point(tie, Pos2::ZERO, ANNOTATE_GRAB), Some("first"), "between two as near, the earlier");
    }

    #[test]
    fn reaches_stay_the_same_on_the_screen_at_every_zoom() {
        let shapes = [Geometry::Polygon(vec![pos2(10.0, 10.0), pos2(50.0, 10.0), pos2(50.0, 50.0)])];
        for zoom in [0.25, 1.0, 4.0, 16.0] {
            let view = view(zoom);
            let corner = view.to_screen(pos2(10.0, 10.0));
            let near = corner + vec2(-(ANNOTATE_GRAB - 0.5), 0.0);
            let far = corner + vec2(0.0, -(ANNOTATE_GRAB + 0.5));
            assert_eq!(vertex_at(&shapes, None, &view, near), Some((0, 0)), "zoom {zoom}");
            assert_eq!(vertex_at(&shapes, None, &view, far), None, "zoom {zoom}");
            // Off the top edge's middle by just under and just over the reach.
            let middle = view.to_screen(pos2(30.0, 10.0));
            let on = edge_at(&shapes[0].points(), true, &view, middle + vec2(0.0, -(ANNOTATE_GRAB - 0.5)));
            assert!(on.is_some_and(|(edge, at)| edge == 0 && (at - pos2(30.0, 10.0)).length() < 1e-3), "zoom {zoom}");
            assert_eq!(edge_at(&shapes[0].points(), true, &view, middle + vec2(0.0, -(ANNOTATE_GRAB + 0.5))), None);
            let rect = Geometry::Rect(Rect::from_min_max(pos2(20.0, 20.0), pos2(60.0, 60.0)));
            let handle = view.to_screen(pos2(60.0, 60.0)) + vec2(ANNOTATE_HANDLE_REACH - 0.5, 0.0);
            let grip = Grip::Edges(Edges::from([false, false, true, true]));
            assert_eq!(handle_at(&rect, Handles::Resize, &view, handle), Some(grip), "zoom {zoom}");
            let beyond = handle + vec2(1.0, 0.0);
            assert_eq!(handle_at(&rect, Handles::Resize, &view, beyond), None, "zoom {zoom}");
        }
    }

    #[test]
    fn a_vertex_of_the_selected_shape_comes_first_then_the_nearest_of_all() {
        let triangle = |x: f32| Geometry::Polygon(vec![pos2(x, 10.0), pos2(x, 40.0), pos2(x + 30.0, 40.0)]);
        let shapes = [triangle(14.0), triangle(8.0)];
        let view = view(1.0);
        let at = view.to_screen(pos2(13.0, 10.0));
        assert_eq!(vertex_at(&shapes, None, &view, at), Some((0, 0)), "the nearer, lower one");
        assert_eq!(vertex_at(&shapes, Some(1), &view, at), Some((1, 0)), "the selected one");
        // A box has no vertices: it is resized by its handles.
        let boxed = [Geometry::Rect(Rect::from_min_max(pos2(10.0, 10.0), pos2(20.0, 20.0)))];
        assert_eq!(vertex_at(&boxed, None, &view, view.to_screen(pos2(10.0, 10.0))), None);
    }

    #[test]
    fn hits_are_looked_for_handle_vertex_edge_then_shape() {
        let rect = Geometry::Rect(Rect::from_min_max(pos2(10.0, 10.0), pos2(30.0, 30.0)));
        let polygon = Geometry::Polygon(vec![pos2(50.0, 50.0), pos2(90.0, 50.0), pos2(90.0, 90.0), pos2(50.0, 90.0)]);
        let shapes = [rect, polygon];
        let view = view(2.0);
        let screen = |x: f32, y: f32| view.to_screen(pos2(x, y));
        let handle = hit(&shapes, Some(0), Handles::Resize, &view, screen(30.0, 20.0));
        assert_eq!(handle, Some(Hit::Handle(Grip::Edges(Edges::from([false, false, true, false])))));
        let turn = hit(&shapes, Some(0), Handles::Turn, &view, screen(30.0, 30.0));
        assert_eq!(turn, Some(Hit::Handle(Grip::Turn)));
        assert_eq!(
            hit(&shapes, Some(1), Handles::Resize, &view, screen(90.0, 50.0)),
            Some(Hit::Vertex { shape: 1, index: 1 })
        );
        assert!(matches!(
            hit(&shapes, Some(1), Handles::Resize, &view, screen(70.0, 50.0)),
            Some(Hit::Edge { edge: 0, .. })
        ));
        assert_eq!(hit(&shapes, None, Handles::Resize, &view, screen(70.0, 50.0)), Some(Hit::Shape(1)), "unselected");
        assert_eq!(hit(&shapes, None, Handles::Resize, &view, screen(20.0, 20.0)), Some(Hit::Shape(0)));
        assert_eq!(hit(&shapes, None, Handles::Resize, &view, screen(40.0, 5.0)), None);
        // A turned box's handles turn with it.
        let turned = Geometry::Rotated { rect: Rect::from_min_max(pos2(40.0, 40.0), pos2(60.0, 50.0)), angle: 90.0 };
        let right = box_handles(Rect::from_min_max(pos2(40.0, 40.0), pos2(60.0, 50.0)), 90.0)[3].at;
        let grip = handle_at(&turned, Handles::Resize, &view, view.to_screen(right));
        assert_eq!(grip, Some(Grip::Edges(Edges::from([false, false, true, false]))));
    }

    #[test]
    fn the_selected_polygons_edge_comes_before_another_shapes_hidden_vertex() {
        let square = Geometry::Polygon(vec![pos2(50.0, 50.0), pos2(90.0, 50.0), pos2(90.0, 90.0), pos2(50.0, 90.0)]);
        // Another shape, above it, with a vertex on the square's top edge.
        let triangle = Geometry::Polygon(vec![pos2(70.0, 50.0), pos2(70.0, 20.0), pos2(95.0, 20.0)]);
        let shapes = [square, triangle];
        let view = view(2.0);
        let on = view.to_screen(pos2(70.0, 50.0));
        assert!(matches!(hit(&shapes, Some(0), Handles::Resize, &view, on), Some(Hit::Edge { edge: 0, .. })));
        assert_eq!(hit(&shapes, None, Handles::Resize, &view, on), Some(Hit::Vertex { shape: 1, index: 0 }));
        assert_eq!(hit(&shapes, Some(1), Handles::Resize, &view, on), Some(Hit::Vertex { shape: 1, index: 0 }));
        // The selected shape's own vertex still comes before its edges.
        let corner = view.to_screen(pos2(90.0, 50.0));
        assert_eq!(hit(&shapes, Some(0), Handles::Resize, &view, corner), Some(Hit::Vertex { shape: 0, index: 1 }));
    }
}
