//! The rules the tools share: a press becomes a drag past one slop, what is too small to hand
//! over is given up by one rule, keys that take a vertex away wait for the button to be up,
//! and a picked vertex is bound to the outline it was picked on.

use trellis_egui::look::annotate::{ANNOTATE_DRAG_SLOP, ANNOTATE_MIN_BOX};

use super::*;
use crate::geometry::Edges;

/// A polygon tool with `points` (content units) placed, one click each.
fn placed(points: &[(f32, f32)]) -> PolygonTool {
    let mut tool = PolygonTool::default();
    for (x, y) in points {
        click_polygon(&mut tool, at(*x, *y));
    }
    tool
}

/// The handle of `rect` that moves just `edges`.
fn handle_moving(rect: Rect, degrees: f32, edges: Edges) -> Pos2 {
    box_handles(rect, degrees).into_iter().find(|handle| handle.edges == edges).map_or(rect.center(), |h| h.at)
}

const BOTTOM: Edges = Edges { left: false, top: false, right: false, bottom: true };
const LEFT: Edges = Edges { left: true, top: false, right: false, bottom: false };
const RIGHT: Edges = Edges { left: false, top: false, right: true, bottom: false };

#[test]
fn every_tool_starts_a_drag_past_the_same_slop() {
    let within = vec2(ANNOTATE_DRAG_SLOP, 0.0);
    let past = vec2(ANNOTATE_DRAG_SLOP + 0.5, 0.0);

    let mut rect = RectTool::default();
    assert_eq!(rect.event(&view(), &press(at(50.0, 50.0))), Edit::Nothing, "a press is not yet a box");
    assert_eq!(rect.event(&view(), &moved(at(50.0, 50.0) + within)), Edit::Nothing);
    assert_eq!(rect.event(&view(), &moved(at(50.0, 50.0) + past)), Edit::Started);

    let mut polygon = placed(&[(20.0, 20.0), (60.0, 20.0), (60.0, 60.0)]);
    polygon.event(&view(), &press(at(60.0, 20.0)));
    assert_eq!(polygon.event(&view(), &moved(at(60.0, 20.0) + within)), Edit::Nothing);
    assert_eq!(polygon.points()[1], pos2(60.0, 20.0));
    assert_eq!(polygon.event(&view(), &moved(at(60.0, 20.0) + past)), Edit::Going);
    assert_ne!(polygon.points()[1], pos2(60.0, 20.0), "the point follows");

    let shapes = [Geometry::Rect(Rect::from_min_max(pos2(20.0, 20.0), pos2(40.0, 40.0)))];
    let mut select = SelectTool::default();
    select.event(&view(), &shapes, &press(at(30.0, 30.0)));
    assert_eq!(select.event(&view(), &shapes, &moved(at(30.0, 30.0) + within)), Edit::Nothing);
    assert_eq!(select.event(&view(), &shapes, &moved(at(30.0, 30.0) + past)), Edit::Started);
}

#[test]
fn a_click_with_the_box_tool_starts_nothing() {
    let mut tool = RectTool::default();
    assert_eq!(tool.event(&view(), &press(at(50.0, 50.0))), Edit::Nothing);
    assert_eq!(tool.drawing(), None);
    assert_eq!(tool.event(&view(), &release(at(50.0, 50.0))), Edit::Nothing);
    tool.event(&view(), &press(at(50.0, 50.0)));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Cancel)), Edit::Nothing, "nothing started to give up");
}

#[test]
fn a_press_that_slips_past_the_slop_over_nothing_is_no_click() {
    let mut polygon = placed(&[(20.0, 20.0), (60.0, 20.0)]);
    let said = drag(|event| polygon.event(&view(), event), at(100.0, 80.0), at(110.0, 80.0));
    assert!(said.iter().all(|edit| *edit == Edit::Nothing), "{said:?}");
    assert_eq!(polygon.points().len(), 2, "no point placed");

    let shapes = [Geometry::Rect(Rect::from_min_max(pos2(20.0, 20.0), pos2(40.0, 40.0)))];
    let mut select = SelectTool::default();
    select.select(Some(0));
    assert_eq!(select_drag(&mut select, &shapes, at(100.0, 80.0), at(110.0, 80.0)), Edit::Nothing);
    assert_eq!(select.selected(), Some(0), "the selection kept");
}

#[test]
fn every_tool_gives_up_what_is_too_small_by_one_rule() {
    // At zoom 2 the least size on the screen is half as much in content units.
    let least = ANNOTATE_MIN_BOX / view().zoom;

    let mut rect = RectTool::default();
    let said = drag(|event| rect.event(&view(), event), at(20.0, 20.0), at(40.0, 20.0 + least));
    assert!(matches!(said.last(), Some(Edit::Done(_))), "just big enough: {said:?}");
    let said = drag(|event| rect.event(&view(), event), at(20.0, 20.0), at(40.0, 20.0 + least - 0.1));
    assert_eq!(said.last(), Some(&Edit::Cancelled));

    // Points placed by clicks are a grab apart, more than the least size: what is left to give
    // up is an outline with no area.
    let mut polygon = placed(&[(20.0, 20.0), (60.0, 20.0), (100.0, 20.0)]);
    assert_eq!(polygon.points().len(), 3);
    assert_eq!(polygon.event(&view(), &Event::Key(Key::Close)), Edit::Cancelled);
    assert!(!polygon.is_placing(), "the outline with no area given up");
    let mut polygon = placed(&[(20.0, 20.0), (60.0, 20.0), (100.0, 30.0)]);
    assert!(matches!(polygon.event(&view(), &Event::Key(Key::Close)), Edit::Done(_)));

    let boxed = Rect::from_min_max(pos2(40.0, 30.0), pos2(80.0, 60.0));
    let shapes = [Geometry::Rect(boxed)];
    let bottom = handle_moving(boxed, 0.0, BOTTOM);
    for (to, done) in [(30.0 + least, true), (30.0 + least - 0.1, false)] {
        let mut select = SelectTool::default();
        select.select(Some(0));
        let edit = select_drag(&mut select, &shapes, at(bottom.x, bottom.y), at(bottom.x, to));
        assert_eq!(matches!(edit, Edit::Done(_)), done, "{to}: {edit:?}");
        assert_eq!(edit == Edit::Cancelled, !done, "{to}: {edit:?}");
    }
}

#[test]
fn a_resize_that_leaves_no_area_is_given_up_at_the_content_edge() {
    // An upright box against the right edge, its left handle pulled past it.
    let boxed = Rect::from_min_max(pos2(180.0, 20.0), pos2(200.0, 40.0));
    let shapes = [Geometry::Rect(boxed)];
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    let left = handle_moving(boxed, 0.0, LEFT);
    assert_eq!(select_drag(&mut tool, &shapes, at(left.x, left.y), at(260.0, left.y)), Edit::Cancelled);

    // A turned box's right edge pulled past its left one.
    let boxed = Rect::from_min_max(pos2(80.0, 40.0), pos2(120.0, 60.0));
    let shapes = [Geometry::Rotated { rect: boxed, angle: 90.0 }];
    let right = handle_moving(boxed, 90.0, RIGHT);
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    assert_eq!(select_drag(&mut tool, &shapes, at(right.x, right.y), at(right.x, 5.0)), Edit::Cancelled);

    // A triangle's vertex dragged onto the line through the other two.
    let shapes = [Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(40.0, 50.0)])];
    let mut tool = SelectTool::default();
    assert_eq!(select_drag(&mut tool, &shapes, at(40.0, 50.0), at(40.0, 20.0)), Edit::Cancelled);

    // A vertex deleted, leaving the rest on one line.
    let shapes = [Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(40.0, 20.0), pos2(60.0, 20.0), pos2(40.0, 40.0)])];
    let mut tool = SelectTool::default();
    tool.event(&view(), &shapes, &press(at(40.0, 40.0)));
    tool.event(&view(), &shapes, &release(at(40.0, 40.0)));
    assert_eq!(tool.picked_vertex(), Some(3));
    assert_eq!(tool.event(&view(), &shapes, &Event::Key(Key::Delete)), Edit::Nothing);
}

#[test]
fn a_point_dragged_in_a_polygon_stays_while_delete_waits() {
    let mut tool = placed(&[(20.0, 20.0), (60.0, 20.0), (60.0, 60.0), (20.0, 60.0)]);
    tool.event(&view(), &press(at(60.0, 20.0)));
    tool.event(&view(), &moved(at(70.0, 20.0)));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Delete)), Edit::Nothing);
    assert_eq!(tool.event(&view(), &Event::Key(Key::Back)), Edit::Nothing);
    tool.event(&view(), &moved(at(100.0, 80.0)));
    assert_eq!(tool.points(), [pos2(20.0, 20.0), pos2(100.0, 80.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    assert_eq!(tool.event(&view(), &release(at(100.0, 80.0))), Edit::Going);
    // With the button up, Delete takes the dragged (picked) point away.
    assert_eq!(tool.event(&view(), &Event::Key(Key::Delete)), Edit::Going);
    assert_eq!(tool.points(), [pos2(20.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
}

#[test]
fn delete_waits_for_the_select_tool_button_to_be_up() {
    let square = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    let shapes = [square];
    let mut tool = SelectTool::default();
    let mut said = vec![tool.event(&view(), &shapes, &press(at(60.0, 20.0)))];
    said.push(tool.event(&view(), &shapes, &moved(at(70.0, 20.0))));
    said.push(tool.event(&view(), &shapes, &Event::Key(Key::Delete)));
    said.push(tool.event(&view(), &shapes, &moved(at(80.0, 30.0))));
    said.push(tool.event(&view(), &shapes, &release(at(80.0, 30.0))));
    let moved_vertex = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(80.0, 30.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    assert_eq!(
        said,
        [
            Edit::Nothing,
            Edit::Started,
            Edit::Nothing,
            Edit::Going,
            Edit::Done(ShapeEdit { index: 0, geometry: moved_vertex.clone() })
        ]
    );
    // Stored, and the button up: Delete takes the vertex away.
    let shapes = [moved_vertex];
    assert!(matches!(tool.event(&view(), &shapes, &Event::Key(Key::Delete)), Edit::Done(_)));
}

#[test]
fn a_turned_box_keeps_its_last_size_when_its_centre_would_leave_the_content() {
    let boxed = Rect::from_min_max(pos2(150.0, 40.0), pos2(190.0, 60.0));
    let shapes = [Geometry::Rotated { rect: boxed, angle: 30.0 }];
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    let right = handle_moving(boxed, 30.0, RIGHT);
    tool.event(&view(), &shapes, &press(at(right.x, right.y)));
    let mut widths = Vec::new();
    for dx in [20.0, 40.0, 60.0, 80.0, 90.0, 100.0, 140.0] {
        tool.event(&view(), &shapes, &moved(at(right.x + dx, right.y)));
        widths.extend(tool.preview().and_then(|(_, geometry)| geometry.as_box()).map(|(rect, _)| rect.width()));
    }
    assert_eq!(widths.len(), 7);
    assert!(widths.windows(2).all(|pair| pair[1] >= pair[0]), "never back: {widths:?}");
    assert!(widths[0] > 40.0, "{widths:?}");
    let last = widths[6];
    let Edit::Done(ShapeEdit { geometry, .. }) = tool.event(&view(), &shapes, &release(at(right.x + 140.0, right.y)))
    else {
        panic!("not resized");
    };
    assert_eq!(geometry.as_box().map(|(rect, _)| rect.width()), Some(last));
}

#[test]
fn a_picked_vertex_goes_with_the_outline_it_was_picked_on() {
    let square = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    let mut shapes = vec![square];
    let mut tool = SelectTool::default();
    tool.event(&view(), &shapes, &press(at(60.0, 60.0)));
    tool.event(&view(), &shapes, &release(at(60.0, 60.0)));
    assert_eq!((tool.picked_vertex(), tool.picked_point(&shapes)), (Some(2), Some(pos2(60.0, 60.0))));
    // The vertex moved by the program: the same outline, still picked.
    shapes[0] = shapes[0].with_vertex(2, pos2(65.0, 65.0));
    assert_eq!(tool.picked_point(&shapes), Some(pos2(65.0, 65.0)));
    // An undo made it a box: no ring, before the next event and after it.
    shapes[0] = Geometry::Rect(Rect::from_min_max(pos2(20.0, 20.0), pos2(60.0, 60.0)));
    assert_eq!(tool.picked_point(&shapes), None);
    tool.event(&view(), &shapes, &moved(at(150.0, 80.0)));
    assert_eq!((tool.selected(), tool.picked_vertex()), (None, None));

    // An undo took back an inserted vertex: the index is into another outline.
    let five = Geometry::Polygon(vec![
        pos2(20.0, 20.0),
        pos2(40.0, 20.0),
        pos2(60.0, 20.0),
        pos2(60.0, 60.0),
        pos2(20.0, 60.0),
    ]);
    let mut shapes = vec![five];
    let mut tool = SelectTool::default();
    tool.event(&view(), &shapes, &press(at(40.0, 20.0)));
    tool.event(&view(), &shapes, &release(at(40.0, 20.0)));
    assert_eq!(tool.picked_vertex(), Some(1));
    shapes[0] = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    assert_eq!(tool.picked_point(&shapes), None);
    assert_eq!(tool.event(&view(), &shapes, &Event::Key(Key::Delete)), Edit::Nothing);
}

#[test]
fn a_vertex_dragged_out_of_an_edge_is_ringed_on_the_preview_and_picked_when_dropped() {
    let square = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    let shapes = [square];
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    tool.event(&view(), &shapes, &press(at(40.0, 20.0)));
    tool.event(&view(), &shapes, &moved(at(40.0, 10.0)));
    assert_eq!((tool.picked_vertex(), tool.picked_point(&shapes)), (Some(1), Some(pos2(40.0, 10.0))));
    let Edit::Done(ShapeEdit { geometry, .. }) = tool.event(&view(), &shapes, &release(at(40.0, 10.0))) else {
        panic!("no vertex dragged out");
    };
    let shapes = [geometry];
    assert_eq!(tool.picked_point(&shapes), Some(pos2(40.0, 10.0)));
}

#[test]
fn no_rubber_band_while_a_placed_point_is_dragged() {
    let mut tool = placed(&[(20.0, 20.0), (60.0, 20.0), (60.0, 60.0)]);
    tool.event(&view(), &moved(at(100.0, 80.0)));
    assert!(tool.preview(&view()).is_some());
    tool.event(&view(), &press(at(60.0, 20.0)));
    tool.event(&view(), &moved(at(70.0, 25.0)));
    assert_eq!(tool.preview(&view()), None);
    tool.event(&view(), &release(at(70.0, 25.0)));
    tool.event(&view(), &moved(at(100.0, 80.0)));
    assert_eq!(tool.preview(&view()), Some(pos2(100.0, 80.0)));
}
