use egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::*;

fn square() -> [Pos2; 4] {
    [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)]
}

#[test]
fn a_point_is_inside_and_its_nearest_point_on_an_edge_is_found() {
    let square = square();
    assert!(contains(&square, pos2(5.0, 5.0)));
    assert!(!contains(&square, pos2(15.0, 5.0)));
    // An L: the notch is outside.
    let l = [pos2(0.0, 0.0), pos2(2.0, 0.0), pos2(2.0, 1.0), pos2(1.0, 1.0), pos2(1.0, 2.0), pos2(0.0, 2.0)];
    assert!(contains(&l, pos2(0.5, 1.5)) && !contains(&l, pos2(1.5, 1.5)));
    assert_eq!(project(pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(4.0, 3.0)), (pos2(4.0, 0.0), 3.0));
    assert_eq!(project(pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(-4.0, 3.0)), (pos2(0.0, 0.0), 5.0), "held to the ends");
    assert_eq!(project(pos2(1.0, 1.0), pos2(1.0, 1.0), pos2(4.0, 5.0)).1, 5.0, "a segment of no length");
    let (edge, at, distance) = nearest_edge(&square, true, pos2(-2.0, 6.0)).unwrap_or_default();
    assert_eq!((edge, at, distance), (3, pos2(0.0, 6.0), 2.0), "the closing edge");
    assert_eq!(nearest_edge(&square, false, pos2(-2.0, 6.0)).map(|(edge, ..)| edge), Some(2), "open: no closing edge");
    assert_eq!(nearest_edge(&square[..1], true, pos2(0.0, 0.0)), None);
}

#[test]
fn area_bounds_and_turning_follow_the_screen() {
    let square = square();
    // Clockwise on screen is positive; the bounds hold every point.
    assert_eq!(twice_area(&square), 200.0);
    assert_eq!(twice_area(&[square[3], square[2], square[1], square[0]]), -200.0);
    assert_eq!(area(&square), 100.0);
    assert_eq!(bounds_of(square), Rect::from_min_max(square[0], square[2]));
    assert_eq!(bounds_of([]), Rect::NOTHING);
    assert_eq!(rect_corners(bounds_of(square)), square);
    assert_eq!(Geometry::Polygon(square.to_vec()).area(), 100.0);
    assert_eq!(Geometry::Rotated { rect: Rect::from_min_size(Pos2::ZERO, vec2(4.0, 5.0)), angle: 30.0 }.area(), 20.0);
    assert_eq!(Geometry::Point(pos2(1.0, 1.0)).area(), 0.0);
    assert_eq!(
        [normal_degrees(180.0), normal_degrees(-180.0), normal_degrees(270.0), normal_degrees(1e-6)],
        [180.0, 180.0, -90.0, 0.0]
    );
    let corners =
        rotated_corners(Rect::from_min_size(Pos2::ZERO, vec2(2.0, 2.0)), 90.0).map(|p| pos2(p.x.round(), p.y.round()));
    assert_eq!(corners, [pos2(2.0, 0.0), pos2(2.0, 2.0), pos2(0.0, 2.0), pos2(0.0, 0.0)]);
    assert!((bearing(Pos2::ZERO, pos2(0.0, 1.0)) - 90.0).abs() < 1e-4, "clockwise, y down");
}

#[test]
fn a_box_area_is_finite_and_never_negative() {
    let inverted = Rect { min: pos2(10.0, 0.0), max: pos2(0.0, 10.0) };
    assert_eq!(Geometry::Rect(inverted).area(), 100.0);
    assert_eq!(Geometry::Rotated { rect: inverted, angle: 30.0 }.area(), 100.0);
    let huge = Geometry::Rect(Rect::from_min_max(Pos2::ZERO, pos2(1e20, 1e20)));
    assert!(huge.area().is_finite() && huge.area() > 0.0, "{}", huge.area());
    let widest = Geometry::Rect(Rect::from_min_max(pos2(-f32::MAX, -f32::MAX), pos2(f32::MAX, f32::MAX)));
    assert!(widest.area().is_finite() && widest.area() > 0.0, "{}", widest.area());
}

#[test]
fn an_angle_that_is_no_number_is_upright() {
    for degrees in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(normal_degrees(degrees), 0.0, "{degrees}");
    }
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(4.0, 5.0));
    assert_eq!(box_at_angle(rect, f32::NAN), Geometry::Rect(rect));
}

#[test]
fn a_dragged_edge_stops_at_the_opposite_one() {
    let rect = Rect::from_min_max(pos2(40.0, 40.0), pos2(60.0, 50.0));
    let past = resized_edges(rect, 0.0, Edges::from([true, false, false, false]), pos2(90.0, 45.0));
    assert_eq!((past.min.x, past.max.x, past.width()), (60.0, 60.0, 0.0), "no size floor of its own");
    let corner = resized_from_corner(rect, 30.0, 2, rotated_corners(rect, 30.0)[0]);
    assert!(corner.width().abs() < 1e-3 && corner.height().abs() < 1e-3, "{corner:?}");
}

#[test]
fn a_bow_tie_is_not_simple() {
    assert!(is_simple(&square()));
    assert!(!is_simple(&[pos2(0.0, 0.0), pos2(10.0, 10.0), pos2(10.0, 0.0), pos2(0.0, 10.0)]));
    assert!(is_simple(&[pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(2.0, 3.0)]));
}

#[test]
fn vertices_are_inserted_removed_and_moved() {
    let polygon = Geometry::Polygon(square().to_vec());
    let inserted = polygon.with_inserted(0, pos2(5.0, 0.0));
    assert_eq!(inserted.points()[1], pos2(5.0, 0.0));
    assert_eq!(inserted.points().len(), 5);
    assert_eq!(polygon.with_inserted(9, pos2(5.0, 0.0)), polygon, "no such edge");
    let fewer = inserted.without_vertex(1);
    assert_eq!(fewer, Some(polygon.clone()));
    let triangle = Geometry::Polygon(square()[..3].to_vec());
    assert_eq!(triangle.without_vertex(0), None, "three are kept");
    assert_eq!(Geometry::Quad(square()).without_vertex(0), None, "a quad keeps its four");
    assert_eq!(polygon.with_vertex(2, pos2(12.0, 12.0)).points()[2], pos2(12.0, 12.0));
    assert_eq!(Geometry::Quad(square()).with_vertex(0, pos2(1.0, 1.0)).points()[0], pos2(1.0, 1.0));
    assert_eq!(Geometry::Point(pos2(1.0, 1.0)).with_vertex(0, pos2(3.0, 3.0)), Geometry::Point(pos2(3.0, 3.0)));
    let rect = Geometry::Rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 4.0)));
    assert_eq!(rect.with_vertex(0, pos2(9.0, 9.0)), rect, "a box has handles");
    // A turned box's corner resizes it, the opposite corner staying put.
    let turned = Geometry::Rotated { rect: Rect::from_min_max(pos2(40.0, 40.0), pos2(60.0, 50.0)), angle: 30.0 };
    let fixed = turned.points()[2];
    let moved = turned.with_vertex(0, turned.points()[0] + vec2(-3.0, -2.0));
    assert!(moved.points()[2].distance(fixed) < 1e-3, "{moved:?}");
}

#[test]
fn shapes_move_and_boxes_resize_without_leaving_the_content() {
    let size = vec2(100.0, 50.0);
    let rect = Rect::from_min_max(pos2(80.0, 10.0), pos2(95.0, 20.0));
    assert_eq!(move_within(rect, vec2(30.0, -40.0), size), Rect::from_min_max(pos2(85.0, 0.0), pos2(100.0, 10.0)));
    let grown = resize(rect, Edges::from([false, false, true, true]), vec2(30.0, 5.0), size);
    assert_eq!(grown, Rect::from_min_max(pos2(80.0, 10.0), pos2(100.0, 25.0)));
    // Dragging the left edge past the right one flips the box, never inverts it.
    let flipped = resize(rect, Edges::from([true, false, false, false]), vec2(20.0, 0.0), size);
    assert!(flipped.min.x <= flipped.max.x);
    let too_big = Rect::from_min_max(pos2(-5.0, 0.0), pos2(120.0, 10.0));
    assert!(move_within(too_big, vec2(3.0, 0.0), size).min.x.is_finite());
    let polygon = Geometry::Polygon(vec![pos2(90.0, 40.0), pos2(98.0, 40.0), pos2(98.0, 48.0)]);
    let moved = polygon.moved_within(vec2(10.0, 10.0), size);
    assert_eq!(moved.bounds().max, pos2(100.0, 50.0), "kept inside by its bounds");
    assert_eq!(Geometry::Point(pos2(1.0, 1.0)).moved_within(vec2(-5.0, 0.0), size), Geometry::Point(pos2(0.0, 1.0)));
    let quad = Geometry::Quad(square());
    assert_eq!(quad.moved_within(vec2(2.0, 3.0), size).points()[0], pos2(2.0, 3.0));
}

/// A turned box keeps the edges a handle does not move where they are; its corners turn about
/// its centre, and its eight handles turn with it.
#[test]
fn a_turned_box_resizes_along_its_own_axes() {
    let rect = Rect::from_min_max(pos2(40.0, 40.0), pos2(60.0, 50.0));
    let degrees = 30.0_f32;
    let handles = box_handles(rect, degrees);
    assert_eq!(handles.len(), 8);
    assert!(handles[0].at.distance(rotated_corners(rect, degrees)[0]) < 1e-4, "the first handle is the top left");
    assert_eq!(handles[3].edges, Edges::from([false, false, true, false]));
    assert_eq!(handles.iter().filter(|handle| handle.edges.left).count(), 3);
    let right = handles[3].at;
    let out = right + vec2(degrees.to_radians().cos(), degrees.to_radians().sin()) * 10.0;
    let resized = resized_edges(rect, degrees, handles[3].edges, out);
    assert!((resized.width() - 30.0).abs() < 1e-3 && (resized.height() - 10.0).abs() < 1e-3, "{resized:?}");
    let (before, after) = (rotated_corners(rect, degrees), rotated_corners(resized, degrees));
    assert!(before[0].distance(after[0]) < 1e-3 && before[3].distance(after[3]) < 1e-3, "{before:?} {after:?}");
    // Upright at a full turn; one reaching past the content is not inside it.
    assert_eq!(box_at_angle(rect, 360.0), Geometry::Rect(rect));
    let wide = Rect::from_min_max(Pos2::ZERO, pos2(100.0, 10.0));
    assert!(inside(rect, 45.0, Vec2::splat(100.0)) && !inside(wide, 45.0, Vec2::splat(100.0)));
    assert!(
        centre_inside(wide, Vec2::splat(100.0)) && !centre_inside(wide.translate(vec2(0.0, -20.0)), Vec2::splat(100.0))
    );
    // A turned box moves by its centre, which stays on the content.
    let moved = Geometry::Rotated { rect: wide, angle: 45.0 }.moved_within(vec2(-500.0, 0.0), Vec2::splat(100.0));
    assert_eq!(moved.as_box().map(|(rect, _)| rect.center()), Some(pos2(0.0, 5.0)));
    assert_eq!(handles_of_upright(), 8);
}

fn handles_of_upright() -> usize {
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 2.0));
    let handles = handles(rect);
    assert_eq!(handles[1].at, pos2(2.0, 0.0));
    assert_eq!(handles[7].at, pos2(0.0, 1.0));
    handles.len()
}

#[test]
fn shapes_are_picked_inside_and_touched_by_a_circle() {
    let rect = Geometry::Rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0)));
    assert!(rect.contains(pos2(5.0, 5.0)) && !rect.contains(pos2(11.0, 5.0)));
    assert!(rect.touches_circle(pos2(12.0, 5.0), 2.5) && !rect.touches_circle(pos2(13.0, 5.0), 2.5));
    let point = Geometry::Point(pos2(3.0, 3.0));
    assert!(!point.contains(pos2(3.0, 3.0)) && point.touches_circle(pos2(4.0, 3.0), 1.0));
    let polygon = Geometry::Polygon(square().to_vec());
    assert!(polygon.touches_circle(pos2(-1.0, 5.0), 1.5) && polygon.touches_circle(pos2(5.0, 5.0), 0.1));
    assert!(!polygon.touches_circle(pos2(-3.0, 5.0), 1.5));
    assert!(rect.as_box().is_some() && polygon.as_box().is_none() && polygon.has_vertices() && !rect.has_vertices());
}

#[test]
fn edges_snap_to_the_nearest_eighth_of_a_turn() {
    let from = pos2(10.0, 10.0);
    assert_eq!(snap_45(from, pos2(30.0, 13.0)), pos2(30.0, 10.0), "horizontal");
    assert_eq!(snap_45(from, pos2(8.0, -20.0)), pos2(10.0, -20.0), "vertical");
    assert_eq!(snap_45(from, pos2(20.0, 22.0)), pos2(21.0, 21.0), "down-right");
    assert_eq!(snap_45(from, pos2(0.0, 21.0)), pos2(-0.5, 20.5), "down-left");
    assert_eq!(snap_45(from, pos2(-10.0, 7.0)), pos2(-10.0, 10.0), "left");
    assert_eq!(snap_45(from, pos2(-5.0, -3.0)), pos2(-4.0, -4.0), "up-left");
    assert_eq!(snap_45(from, from), from);
}

#[test]
fn a_polygon_fills_the_pixels_whose_centres_it_covers() {
    let mut raster = vec![0u8; 12];
    fill_polygon(&mut raster, 4, 3, &[pos2(1.0, 0.0), pos2(3.0, 0.0), pos2(3.0, 2.0), pos2(1.0, 2.0)], 7);
    assert_eq!(raster, [0, 7, 7, 0, 0, 7, 7, 0, 0, 0, 0, 0]);
    // Past the edges: clipped, never out of bounds.
    let mut raster = vec![0u8; 12];
    fill_polygon(&mut raster, 4, 3, &[pos2(-5.0, -5.0), pos2(9.0, -5.0), pos2(9.0, 9.0), pos2(-5.0, 9.0)], 1);
    assert_eq!(raster, [1; 12]);
}

#[test]
fn polygons_that_are_not_convex_are_filled_by_triangles() {
    let l = [pos2(0.0, 0.0), pos2(2.0, 0.0), pos2(2.0, 1.0), pos2(1.0, 1.0), pos2(1.0, 2.0), pos2(0.0, 2.0)];
    let triangles = triangulate(&l);
    assert_eq!(triangles.len(), 4);
    let covered: f64 = triangles.iter().map(|[a, b, c]| area(&[l[*a as usize], l[*b as usize], l[*c as usize]])).sum();
    assert!((covered - 3.0).abs() < 1e-4, "{covered}");
    let mut reversed = l;
    reversed.reverse();
    assert_eq!(triangulate(&reversed).len(), 4);
    assert_eq!(triangulate(&l[..3]).len(), 1);
    assert!(triangulate(&l[..2]).is_empty());
}

/// The awkward numbers a program may hand the geometry: NaN, the infinities, negatives,
/// subnormals and a huge size.
const AWKWARD: [f32; 8] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0, 0.0, 1e-45, 7.0, 1e30];

/// Every rect corner the awkward numbers make: ordered, out of order, NaN, `Rect::NOTHING`.
fn awkward_rects() -> Vec<Rect> {
    let mut rects = vec![Rect::NOTHING, Rect::EVERYTHING, Rect::from_min_max(pos2(10.0, 10.0), pos2(0.0, 0.0))];
    for a in AWKWARD {
        for b in AWKWARD {
            rects.push(Rect::from_min_max(pos2(a, 0.0), pos2(b, 10.0)));
            rects.push(Rect::from_min_max(pos2(0.0, a), pos2(10.0, b)));
        }
    }
    rects
}

/// No rect, however out of order or NaN, makes a circle's hit test panic; one out of order
/// (`Rect::NOTHING` among them) holds nothing and is touched by nothing, as `Rect::contains`
/// has it.
#[test]
fn any_rect_is_hit_tested_without_panicking() {
    for rect in awkward_rects() {
        for centre in [pos2(5.0, 5.0), pos2(f32::NAN, 1.0), pos2(f32::INFINITY, 0.0)] {
            let hit = circle_hits_rect(centre, 2.0, rect);
            assert_eq!(hit, Geometry::Rect(rect).touches_circle(centre, 2.0), "{rect:?}");
            if rect.min.x > rect.max.x || rect.min.y > rect.max.y {
                assert!(!hit, "{rect:?} is empty");
            }
        }
    }
    assert!(!circle_hits_rect(pos2(5.0, 5.0), 100.0, Rect::NOTHING));
    assert!(!circle_hits_rect(pos2(5.0, 5.0), 1.0, Rect::from_min_max(pos2(10.0, 10.0), pos2(0.0, 0.0))));
    assert!(circle_hits_rect(pos2(12.0, 5.0), 2.5, Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0))));
}

/// Whatever the content's size, a shape moved within it never panics, and a box (turned or
/// not) ends inside it; a negative or NaN size counts as none.
#[test]
fn shapes_move_within_any_content_without_panicking() {
    let rect = Rect::from_min_max(pos2(1.0, 1.0), pos2(3.0, 3.0));
    let shapes = [
        Geometry::Rect(rect),
        Geometry::Rotated { rect, angle: 10.0 },
        Geometry::Point(pos2(2.0, 2.0)),
        Geometry::Polygon(vec![pos2(1.0, 1.0), pos2(3.0, 1.0), pos2(2.0, 3.0)]),
    ];
    for (width, height) in AWKWARD.iter().flat_map(|a| AWKWARD.iter().map(move |b| (*a, *b))) {
        let size = vec2(width, height);
        let extent = vec2(width.max(0.0), height.max(0.0));
        for delta in [vec2(1.0, 1.0), vec2(f32::NAN, -2.0), vec2(f32::INFINITY, f32::NEG_INFINITY)] {
            for shape in &shapes {
                let moved = shape.moved_within(delta, size);
                if let Geometry::Rotated { rect, .. } = moved {
                    let centre = rect.center();
                    assert!(centre.x >= 0.0 && centre.x <= extent.x, "{size:?} {delta:?}: {centre:?}");
                    assert!(centre.y >= 0.0 && centre.y <= extent.y, "{size:?} {delta:?}: {centre:?}");
                }
            }
            let held = clamp_rect(Rect::from_min_max(pos2(-5.0, 2.0), pos2(f32::NAN, 9.0)), size);
            assert!(held.min.x >= 0.0 && held.max.x <= extent.x && held.max.y <= extent.y, "{size:?}: {held:?}");
        }
    }
}
