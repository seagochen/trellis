//! The tools fed events directly: each state machine's transitions and what its edits make.

use egui::{Pos2, Rect, pos2, vec2};
use trellis_egui::canvas::View;

use super::*;
use crate::geometry::{Edges, Geometry, box_handles, rotated_corners};
use crate::hit::Handles;
use crate::layer::PixelLayer;
use crate::raster::Raster;
use crate::selection::Combine;

/// Content 200 × 100 at zoom 2, its origin at the screen's (100, 50).
fn view() -> View {
    View {
        rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
        zoom: 2.0,
        origin: pos2(100.0, 50.0),
        size: vec2(200.0, 100.0),
    }
}

/// A content point on the screen.
fn at(x: f32, y: f32) -> Pos2 {
    view().to_screen(pos2(x, y))
}

const PLAIN: Modifiers = Modifiers { shift: false, alt: false };
const SHIFT: Modifiers = Modifiers { shift: true, alt: false };
const ALT: Modifiers = Modifiers { shift: false, alt: true };

fn press(at: Pos2) -> Event {
    Event::Press { at, modifiers: PLAIN }
}

fn moved(at: Pos2) -> Event {
    Event::Move { at, modifiers: PLAIN }
}

fn release(at: Pos2) -> Event {
    Event::Release { at, modifiers: PLAIN }
}

/// A click at `at`: what the release said.
fn click_polygon(tool: &mut PolygonTool, at: Pos2) -> Edit<Geometry> {
    tool.event(&view(), &press(at));
    tool.event(&view(), &release(at))
}

/// A drag from `from` to `to` in a few moves; what each event said.
fn drag<T>(mut send: impl FnMut(&Event) -> Edit<T>, from: Pos2, to: Pos2) -> Vec<Edit<T>> {
    let mut said = vec![send(&press(from))];
    for step in 1..=4 {
        said.push(send(&moved(from.lerp(to, step as f32 / 4.0))));
    }
    said.push(send(&release(to)));
    said
}

#[test]
fn a_polygon_closes_on_its_first_point_or_with_enter() {
    let mut tool = PolygonTool::default();
    assert_eq!(click_polygon(&mut tool, at(10.0, 10.0)), Edit::Started);
    assert_eq!(click_polygon(&mut tool, at(50.0, 10.0)), Edit::Going);
    assert_eq!(click_polygon(&mut tool, at(50.0, 50.0)), Edit::Going);
    assert!(tool.is_placing());
    // Back on the first point, within reach: closed.
    let closed = click_polygon(&mut tool, at(10.0, 10.0) + vec2(3.0, 2.0));
    assert_eq!(closed, Edit::Done(Geometry::Polygon(vec![pos2(10.0, 10.0), pos2(50.0, 10.0), pos2(50.0, 50.0)])));
    assert!(!tool.is_placing());
    // Enter closes too; with fewer than three points it keeps them.
    click_polygon(&mut tool, at(10.0, 10.0));
    click_polygon(&mut tool, at(50.0, 10.0));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Close)), Edit::Nothing);
    assert_eq!(tool.points().len(), 2);
    click_polygon(&mut tool, at(30.0, 60.0));
    assert!(
        matches!(tool.event(&view(), &Event::Key(Key::Close)), Edit::Done(Geometry::Polygon(points)) if points.len() == 3)
    );
}

#[test]
fn a_quad_closes_itself_at_four() {
    let mut tool = PolygonTool::new(PathKind::Quad);
    for (x, y) in [(10.0, 10.0), (50.0, 10.0), (50.0, 50.0)] {
        assert!(click_polygon(&mut tool, at(x, y)).is_going());
    }
    let done = click_polygon(&mut tool, at(10.0, 50.0));
    assert_eq!(
        done,
        Edit::Done(Geometry::Quad([pos2(10.0, 10.0), pos2(50.0, 10.0), pos2(50.0, 50.0), pos2(10.0, 50.0)]))
    );
}

#[test]
fn shift_holds_an_edge_to_45_degrees_and_points_stay_inside() {
    let mut tool = PolygonTool::default();
    click_polygon(&mut tool, at(10.0, 10.0));
    tool.event(&view(), &Event::Press { at: at(40.0, 13.0), modifiers: SHIFT });
    tool.event(&view(), &Event::Release { at: at(40.0, 13.0), modifiers: SHIFT });
    assert_eq!(tool.points()[1], pos2(40.0, 10.0), "horizontal");
    tool.event(&view(), &Event::Move { at: at(60.0, 31.0), modifiers: SHIFT });
    assert_eq!(tool.preview(&view()), Some(pos2(60.5, 30.5)), "the preview snaps too");
    click_polygon(&mut tool, at(500.0, -40.0));
    assert_eq!(tool.points()[2], pos2(200.0, 0.0), "held inside the content");
}

#[test]
fn backspace_takes_back_and_escape_gives_up() {
    let mut tool = PolygonTool::default();
    click_polygon(&mut tool, at(10.0, 10.0));
    click_polygon(&mut tool, at(50.0, 10.0));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Back)), Edit::Going);
    assert_eq!(tool.points(), [pos2(10.0, 10.0)]);
    assert_eq!(tool.event(&view(), &Event::Key(Key::Back)), Edit::Cancelled, "the last point gone");
    assert_eq!(tool.event(&view(), &Event::Key(Key::Back)), Edit::Nothing, "nothing to take back");
    click_polygon(&mut tool, at(10.0, 10.0));
    click_polygon(&mut tool, at(50.0, 10.0));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Cancel)), Edit::Cancelled);
    assert!(!tool.is_placing());
    assert_eq!(tool.event(&view(), &Event::Key(Key::Cancel)), Edit::Nothing);
}

#[test]
fn points_are_dragged_picked_deleted_and_inserted_before_closing() {
    let mut tool = PolygonTool::default();
    for (x, y) in [(10.0, 10.0), (50.0, 10.0), (50.0, 50.0)] {
        click_polygon(&mut tool, at(x, y));
    }
    // Dragged: the second point follows the pointer.
    let said = drag(|event| tool.event(&view(), event), at(50.0, 10.0), at(60.0, 20.0));
    assert!(said.contains(&Edit::Going));
    assert_eq!((tool.points()[1], tool.picked()), (pos2(60.0, 20.0), Some(1)));
    // A click on the line between the first two puts a point there, picked.
    assert_eq!(click_polygon(&mut tool, at(35.0, 15.0)), Edit::Going);
    assert_eq!((tool.points().len(), tool.picked()), (4, Some(1)));
    assert!(tool.points()[1].distance(pos2(35.0, 15.0)) < 0.5);
    // Picked with a click, removed with Delete.
    click_polygon(&mut tool, at(50.0, 50.0));
    assert_eq!(tool.picked(), Some(3));
    assert_eq!(tool.event(&view(), &Event::Key(Key::Delete)), Edit::Going);
    assert_eq!(tool.points().len(), 3);
    assert_eq!(tool.event(&view(), &Event::Key(Key::Delete)), Edit::Nothing, "nothing picked");
}

#[test]
fn a_box_is_dragged_out_and_a_slip_makes_nothing() {
    let mut tool = RectTool::default();
    let said = drag(|event| tool.event(&view(), event), at(20.0, 10.0), at(60.0, 40.0));
    assert_eq!(said[0], Edit::Started);
    assert_eq!(said.last(), Some(&Edit::Done(Geometry::Rect(Rect::from_min_max(pos2(20.0, 10.0), pos2(60.0, 40.0))))));
    let said = drag(|event| tool.event(&view(), event), at(20.0, 10.0), at(20.5, 10.5));
    assert_eq!(said.last(), Some(&Edit::Cancelled), "under the least size on the screen");
    tool.event(&view(), &press(at(20.0, 10.0)));
    tool.event(&view(), &moved(at(80.0, 80.0)));
    assert!(tool.drawing().is_some());
    assert_eq!(tool.event(&view(), &Event::Key(Key::Cancel)), Edit::Cancelled);
    assert_eq!(tool.drawing(), None);
    // Past the content's edge: held inside.
    let said = drag(|event| tool.event(&view(), event), at(150.0, 50.0), at(400.0, 400.0));
    assert_eq!(
        said.last(),
        Some(&Edit::Done(Geometry::Rect(Rect::from_min_max(pos2(150.0, 50.0), pos2(200.0, 100.0)))))
    );
}

/// The select tool's edit after dragging from `from` to `to` over `shapes`.
fn select_drag(tool: &mut SelectTool, shapes: &[Geometry], from: Pos2, to: Pos2) -> Edit<ShapeEdit> {
    drag(|event| tool.event(&view(), shapes, event), from, to).pop().unwrap_or(Edit::Nothing)
}

#[test]
fn a_shape_is_selected_and_moved_in_one_step() {
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(40.0, 40.0));
    let shapes = [Geometry::Rect(rect)];
    let mut tool = SelectTool::default();
    tool.event(&view(), &shapes, &press(at(30.0, 30.0)));
    assert_eq!(tool.selected(), Some(0), "selected on the press");
    assert_eq!(tool.event(&view(), &shapes, &moved(at(40.0, 35.0))), Edit::Started);
    assert_eq!(tool.preview(), Some((0, &Geometry::Rect(rect.translate(vec2(10.0, 5.0))))));
    let done = tool.event(&view(), &shapes, &release(at(40.0, 35.0)));
    assert_eq!(done, Edit::Done(ShapeEdit { index: 0, geometry: Geometry::Rect(rect.translate(vec2(10.0, 5.0))) }));
    assert_eq!(tool.preview(), None);
    // Escape gives a drag up; a click on nothing clears the selection.
    tool.event(&view(), &shapes, &press(at(30.0, 30.0)));
    tool.event(&view(), &shapes, &moved(at(60.0, 60.0)));
    assert_eq!(tool.event(&view(), &shapes, &Event::Key(Key::Cancel)), Edit::Cancelled);
    assert_eq!(tool.event(&view(), &shapes, &release(at(60.0, 60.0))), Edit::Nothing);
    tool.event(&view(), &shapes, &press(at(150.0, 80.0)));
    tool.event(&view(), &shapes, &release(at(150.0, 80.0)));
    assert_eq!(tool.selected(), None);
}

#[test]
fn eight_handles_resize_a_box() {
    let rect = Rect::from_min_max(pos2(40.0, 30.0), pos2(80.0, 60.0));
    let shapes = [Geometry::Rect(rect)];
    let pull = vec2(5.0, 4.0);
    for handle in box_handles(rect, 0.0) {
        let mut tool = SelectTool::default();
        tool.select(Some(0));
        let to = handle.at + pull;
        let Edit::Done(ShapeEdit { geometry: Geometry::Rect(resized), .. }) =
            select_drag(&mut tool, &shapes, at(handle.at.x, handle.at.y), at(to.x, to.y))
        else {
            panic!("handle {:?} resized nothing", handle.edges);
        };
        let Edges { left, top, right, bottom } = handle.edges;
        let expected = Rect::from_min_max(
            pos2(rect.min.x + if left { pull.x } else { 0.0 }, rect.min.y + if top { pull.y } else { 0.0 }),
            pos2(rect.max.x + if right { pull.x } else { 0.0 }, rect.max.y + if bottom { pull.y } else { 0.0 }),
        );
        assert!(
            (resized.min - expected.min).length() < 1e-3 && (resized.max - expected.max).length() < 1e-3,
            "{:?}: {resized:?}",
            handle.edges
        );
    }
}

#[test]
fn a_turned_box_resizes_along_its_axes_and_turns_by_its_corners() {
    let rect = Rect::from_min_max(pos2(80.0, 40.0), pos2(120.0, 60.0));
    let shapes = [Geometry::Rotated { rect, angle: 90.0 }];
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    // The right edge's handle, turned a quarter, sits below the centre; pulling it down widens.
    let right = box_handles(rect, 90.0)[3].at;
    let Edit::Done(ShapeEdit { geometry: Geometry::Rotated { rect: wider, angle }, .. }) =
        select_drag(&mut tool, &shapes, at(right.x, right.y), at(right.x, right.y + 6.0))
    else {
        panic!("not resized");
    };
    assert!((wider.width() - 46.0).abs() < 1e-3 && (wider.height() - 20.0).abs() < 1e-3 && angle == 90.0, "{wider:?}");
    // Turning by a corner, snapped to 15° with Shift.
    tool.set_handles(Handles::Turn);
    let corner = rotated_corners(rect, 90.0)[1];
    tool.event(&view(), &shapes, &press(at(corner.x, corner.y)));
    let centre = rect.center();
    let turned = centre - (corner - centre).rot90();
    tool.event(&view(), &shapes, &Event::Move { at: at(turned.x + 1.0, turned.y), modifiers: SHIFT });
    let done = tool.event(&view(), &shapes, &Event::Release { at: at(turned.x + 1.0, turned.y), modifiers: SHIFT });
    let Edit::Done(ShapeEdit { geometry, .. }) = done else { panic!("not turned") };
    assert_eq!(geometry.as_box().map(|(_, angle)| angle), Some(180.0), "{geometry:?}");
}

#[test]
fn vertices_are_inserted_on_an_edge_and_deleted_while_three_are_left() {
    let square = Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]);
    let shapes = [square.clone()];
    let mut tool = SelectTool::default();
    tool.select(Some(0));
    // A click on the top edge inserts a vertex, picked.
    tool.event(&view(), &shapes, &press(at(40.0, 20.0)));
    let Edit::Done(ShapeEdit { geometry: five, .. }) = tool.event(&view(), &shapes, &release(at(40.0, 20.0))) else {
        panic!("no vertex inserted");
    };
    assert_eq!((five.points().len(), five.points()[1], tool.picked_vertex()), (5, pos2(40.0, 20.0), Some(1)));
    // A drag from an edge inserts one and moves it, in one step.
    let shapes = [five];
    let Edit::Done(ShapeEdit { geometry: six, .. }) = select_drag(&mut tool, &shapes, at(60.0, 40.0), at(70.0, 40.0))
    else {
        panic!("no vertex dragged out");
    };
    assert_eq!((six.points().len(), six.points()[3]), (6, pos2(70.0, 40.0)));
    // A vertex dragged moves.
    let shapes = [six];
    let Edit::Done(ShapeEdit { geometry: moved_vertex, .. }) =
        select_drag(&mut tool, &shapes, at(20.0, 60.0), at(25.0, 70.0))
    else {
        panic!("vertex not moved");
    };
    assert_eq!(moved_vertex.points()[5], pos2(25.0, 70.0));
    // Delete removes the picked vertex, down to three.
    let mut shapes = vec![moved_vertex];
    for left in [5, 4, 3] {
        tool.event(&view(), &shapes, &press(view().to_screen(shapes[0].points()[0])));
        tool.event(&view(), &shapes, &release(view().to_screen(shapes[0].points()[0])));
        assert_eq!(tool.picked_vertex(), Some(0));
        let Edit::Done(ShapeEdit { geometry, .. }) = tool.event(&view(), &shapes, &Event::Key(Key::Delete)) else {
            panic!("not deleted at {left}");
        };
        assert_eq!(geometry.points().len(), left);
        shapes[0] = geometry;
    }
    tool.event(&view(), &shapes, &press(view().to_screen(shapes[0].points()[0])));
    tool.event(&view(), &shapes, &release(view().to_screen(shapes[0].points()[0])));
    assert_eq!(tool.event(&view(), &shapes, &Event::Key(Key::Delete)), Edit::Nothing, "three are kept");
}

#[test]
fn a_brush_stroke_is_one_patch_and_the_eraser_writes_zero() {
    let mut layer = PixelLayer::new(Raster::new(200, 100, 0), "brush");
    let mut tool = BrushTool::default();
    (tool.radius, tool.value) = (4.0, 3);
    let said = drag(|event| tool.event(&view(), event, &mut layer), at(20.0, 20.0), at(60.0, 20.0));
    assert_eq!(said[0], Edit::Started);
    let Some(Edit::Done(mut patch)) = said.last().cloned() else { panic!("no patch") };
    assert_eq!(layer.raster().get(40, 20), Some(3));
    assert_eq!(layer.raster().get(40, 30), Some(0));
    let painted = layer.raster().clone();
    patch.swap(&mut layer);
    assert_eq!(layer.raster().count_set(), 0, "undone");
    patch.swap(&mut layer);
    assert_eq!(layer.raster(), &painted, "redone");
    tool.erase = true;
    let said = drag(|event| tool.event(&view(), event, &mut layer), at(40.0, 20.0), at(41.0, 20.0));
    assert!(matches!(said.last(), Some(Edit::Done(_))));
    assert_eq!(layer.raster().get(40, 20), Some(0));
    // Escape mid-stroke puts the pixels back.
    tool.erase = false;
    let before = layer.raster().clone();
    tool.event(&view(), &press(at(100.0, 50.0)), &mut layer);
    tool.event(&view(), &moved(at(120.0, 50.0)), &mut layer);
    assert!(tool.is_stroking());
    assert_eq!(tool.event(&view(), &Event::Key(Key::Cancel), &mut layer), Edit::Cancelled);
    assert_eq!(layer.raster(), &before);
}

#[test]
fn selections_replace_add_and_subtract() {
    let mut selection = PixelLayer::new(Raster::new(200, 100, 0), "selection");
    let mut tool = MarqueeTool::default();
    let said = drag(|event| tool.event(&view(), event, &mut selection), at(10.0, 10.0), at(20.0, 20.0));
    assert_eq!(said.last(), Some(&Edit::Done(Combine::Replace)));
    assert_eq!(selection.raster().count_set(), 100);
    // Shift adds a second rect.
    tool.event(&view(), &Event::Press { at: at(30.0, 10.0), modifiers: SHIFT }, &mut selection);
    assert_eq!(tool.combine(), Some(Combine::Add));
    tool.event(&view(), &moved(at(40.0, 20.0)), &mut selection);
    tool.event(&view(), &release(at(40.0, 20.0)), &mut selection);
    assert_eq!(selection.raster().count_set(), 200);
    // Alt takes the middle away.
    tool.event(&view(), &Event::Press { at: at(15.0, 0.0), modifiers: ALT }, &mut selection);
    tool.event(&view(), &moved(at(35.0, 30.0)), &mut selection);
    assert_eq!(tool.event(&view(), &release(at(35.0, 30.0)), &mut selection), Edit::Done(Combine::Subtract));
    assert_eq!(selection.raster().count_set(), 100);
    // A lasso replaces it.
    tool.mode = MarqueeMode::Lasso;
    tool.event(&view(), &press(at(100.0, 10.0)), &mut selection);
    for (x, y) in [(140.0, 10.0), (140.0, 50.0), (100.0, 50.0)] {
        tool.event(&view(), &moved(at(x, y)), &mut selection);
    }
    assert_eq!(tool.outline().map(<[Pos2]>::len), Some(4));
    tool.event(&view(), &release(at(100.0, 50.0)), &mut selection);
    assert_eq!(selection.raster().count_set(), 1600);
    assert_eq!(selection.raster().get(10, 10), Some(0));
    // A brush adds.
    tool.mode = MarqueeMode::Brush;
    tool.radius = 2.0;
    tool.event(&view(), &Event::Press { at: at(10.0, 80.0), modifiers: SHIFT }, &mut selection);
    assert!(tool.painted().is_some_and(|painted| painted.count_set() > 0));
    tool.event(&view(), &release(at(10.0, 80.0)), &mut selection);
    assert!(selection.raster().count_set() > 1600 && selection.raster().get(10, 80) == Some(1));
    // A plain click with the rect clears.
    tool.mode = MarqueeMode::Rect;
    tool.event(&view(), &press(at(150.0, 90.0)), &mut selection);
    tool.event(&view(), &release(at(150.0, 90.0)), &mut selection);
    assert_eq!(selection.raster().count_set(), 0);
}
