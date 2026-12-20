//! Plane geometry of the shapes drawn over a canvas, in content units (an image's pixels)
//! unless a name says screen: the shapes ([`Geometry`]), boxes upright and turned with their
//! eight handles, keeping shapes inside the content, point in polygon, the nearest point on
//! an edge, area, simplicity, and a polygon filled into pixels.
//!
//! Only egui's value types (`Pos2`, `Rect`, `Vec2`) and the canvas's rule of keeping a
//! point on the content ([`point_within`]) are used here: nothing draws or reads input, so
//! every rule can be tested on its own. A size or rect given by the program is taken as it
//! comes (a negative or NaN size holds nothing, a rect out of order touches nothing): no
//! number makes these panic.
//!
//! Pixels are row-major, one byte each; a pixel `(column, row)` covers
//! `[column, column + 1) × [row, row + 1)` and its centre is at `+ 0.5`.

use egui::{Pos2, Rect, Vec2};
use trellis_egui::canvas::{content_size, point_within};

/// What a box's turn snaps to with Shift held, degrees.
pub const TURN_SNAP: f32 = 15.0;

/// A shape's outline, in content units.
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    /// An upright box.
    Rect(Rect),
    /// A box turned `angle` degrees clockwise (the content's y points down) about its centre.
    /// Its corners are its vertices: dragging one resizes it, the opposite one staying put.
    Rotated {
        /// The box before it is turned.
        rect: Rect,
        /// Degrees clockwise, in (-180, 180].
        angle: f32,
    },
    /// Four points in the order they were placed.
    Quad([Pos2; 4]),
    /// Three or more points, closed.
    Polygon(Vec<Pos2>),
    /// One point.
    Point(Pos2),
}

impl Geometry {
    /// The outline's points: a box's corners clockwise from its top left (before any turn).
    pub fn points(&self) -> Vec<Pos2> {
        match self {
            Geometry::Rect(rect) => rect_corners(*rect).to_vec(),
            Geometry::Rotated { rect, angle } => rotated_corners(*rect, *angle).to_vec(),
            Geometry::Quad(points) => points.to_vec(),
            Geometry::Polygon(points) => points.clone(),
            Geometry::Point(point) => vec![*point],
        }
    }

    /// A box's rect and angle (degrees): an upright one's angle is 0; `None` for any other
    /// shape.
    pub fn as_box(&self) -> Option<(Rect, f32)> {
        match self {
            Geometry::Rect(rect) => Some((*rect, 0.0)),
            Geometry::Rotated { rect, angle } => Some((*rect, *angle)),
            _ => None,
        }
    }

    /// Whether its vertices are grabbed one by one (quads, polygons, points); a box is
    /// resized by its handles instead.
    pub fn has_vertices(&self) -> bool {
        matches!(self, Geometry::Quad(_) | Geometry::Polygon(_) | Geometry::Point(_))
    }

    /// The smallest rect holding the shape.
    pub fn bounds(&self) -> Rect {
        match self {
            Geometry::Rect(rect) => *rect,
            _ => bounds_of(self.points()),
        }
    }

    /// The area it encloses (a point's is 0), never negative: a box's corners out of order
    /// span as much, and it is worked in f64 so a box past f32's range is not infinite.
    pub fn area(&self) -> f64 {
        match self {
            Geometry::Rect(rect) | Geometry::Rotated { rect, .. } => {
                let span = |low: f32, high: f32| (f64::from(high) - f64::from(low)).abs();
                span(rect.min.x, rect.max.x) * span(rect.min.y, rect.max.y)
            }
            Geometry::Point(_) => 0.0,
            _ => area(&self.points()),
        }
    }

    /// Whether `point` is inside the shape, for picking it (a point has no inside: it is
    /// picked by its vertex).
    pub fn contains(&self, point: Pos2) -> bool {
        match self {
            Geometry::Rect(rect) => rect.contains(point),
            Geometry::Point(_) => false,
            _ => contains(&self.points(), point),
        }
    }

    /// Whether a circle touches the shape: its inside or any edge.
    pub fn touches_circle(&self, centre: Pos2, radius: f32) -> bool {
        match self {
            Geometry::Rect(rect) => circle_hits_rect(centre, radius, *rect),
            Geometry::Point(point) => point.distance(centre) <= radius,
            _ => {
                let points = self.points();
                contains(&points, centre)
                    || (0..points.len())
                        .any(|index| project(points[index], points[(index + 1) % points.len()], centre).1 <= radius)
            }
        }
    }

    /// Moved by `delta`, kept inside content of `size` by its bounds; a turned box (which may
    /// reach past the edge while edited) by its centre.
    pub fn moved_within(&self, delta: Vec2, size: Vec2) -> Geometry {
        let kept = delta_within(self.bounds(), delta, size);
        match self {
            Geometry::Rect(rect) => Geometry::Rect(rect.translate(kept)),
            Geometry::Rotated { rect, angle } => {
                let centre = rect.center();
                let to = point_within(centre + delta, size);
                Geometry::Rotated { rect: rect.translate(to - centre), angle: *angle }
            }
            Geometry::Quad(points) => Geometry::Quad(points.map(|point| point + kept)),
            Geometry::Polygon(points) => Geometry::Polygon(points.iter().map(|point| *point + kept).collect()),
            Geometry::Point(point) => Geometry::Point(*point + kept),
        }
    }

    /// A polygon with a vertex `at` inserted after vertex `edge` (on the edge from it to the
    /// next); any other shape unchanged.
    pub fn with_inserted(&self, edge: usize, at: Pos2) -> Geometry {
        let mut geometry = self.clone();
        if let Geometry::Polygon(points) = &mut geometry
            && edge < points.len()
        {
            points.insert(edge + 1, at);
        }
        geometry
    }

    /// A polygon without vertex `index`, when three are left; else `None`.
    pub fn without_vertex(&self, index: usize) -> Option<Geometry> {
        match self {
            Geometry::Polygon(points) if points.len() > 3 && index < points.len() => {
                let mut points = points.clone();
                points.remove(index);
                Some(Geometry::Polygon(points))
            }
            _ => None,
        }
    }

    /// With vertex `index` at `to`: a quad's, a polygon's or a point's; a turned box's corner
    /// resizes it, the opposite corner staying put; an upright box has handles instead.
    pub fn with_vertex(&self, index: usize, to: Pos2) -> Geometry {
        let mut geometry = self.clone();
        match &mut geometry {
            Geometry::Rect(_) => {}
            Geometry::Rotated { rect, angle } => {
                if index < 4 {
                    *rect = resized_from_corner(*rect, *angle, index, to);
                }
            }
            Geometry::Quad(points) => {
                if let Some(point) = points.get_mut(index) {
                    *point = to;
                }
            }
            Geometry::Polygon(points) => {
                if let Some(point) = points.get_mut(index) {
                    *point = to;
                }
            }
            Geometry::Point(point) => {
                if index == 0 {
                    *point = to;
                }
            }
        }
        geometry
    }
}

/// The corners of `rect` clockwise from the top left.
pub fn rect_corners(rect: Rect) -> [Pos2; 4] {
    [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()]
}

/// The smallest rect holding `points`; [`Rect::NOTHING`] for none.
pub fn bounds_of(points: impl IntoIterator<Item = Pos2>) -> Rect {
    points.into_iter().fold(Rect::NOTHING, |rect, point| rect.union(Rect::from_min_max(point, point)))
}

/// Twice the signed area of the closed outline `points` (the shoelace sum, in f64): positive
/// when it runs clockwise on screen (y down).
pub fn twice_area(points: &[Pos2]) -> f64 {
    let count = points.len();
    (0..count)
        .map(|index| {
            let (a, b) = (points[index], points[(index + 1) % count]);
            f64::from(a.x) * f64::from(b.y) - f64::from(b.x) * f64::from(a.y)
        })
        .sum()
}

/// The area of a simple polygon (the shoelace formula).
pub fn area(points: &[Pos2]) -> f64 {
    twice_area(points).abs() / 2.0
}

/// `point` turned `degrees` clockwise about `centre`.
pub fn turned(point: Pos2, centre: Pos2, degrees: f32) -> Pos2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let d = point - centre;
    centre + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
}

/// The corners of `rect` turned `degrees` clockwise about its centre: top left, top right,
/// bottom right, bottom left before the turn. Upright, they are the rect's very corners.
pub fn rotated_corners(rect: Rect, degrees: f32) -> [Pos2; 4] {
    if normal_degrees(degrees) == 0.0 {
        return rect_corners(rect);
    }
    rect_corners(rect).map(|corner| turned(corner, rect.center(), degrees))
}

/// A turned box with corner `index` dragged to `to`: the opposite corner stays where it is,
/// the box keeps its angle, and its size is what the two corners span along its own axes
/// (none when they meet: whether a box is big enough is the tools' rule).
pub fn resized_from_corner(rect: Rect, degrees: f32, index: usize, to: Pos2) -> Rect {
    let fixed = rotated_corners(rect, degrees)[(index + 2) % 4];
    let span = turned(to, fixed, -degrees) - fixed;
    let size = Vec2::new(span.x.abs(), span.y.abs());
    Rect::from_center_size(fixed + (to - fixed) / 2.0, size)
}

/// `degrees` in (-180, 180], and 0 for what is upright within rounding or not a number of
/// degrees at all (NaN, infinite).
pub fn normal_degrees(degrees: f32) -> f32 {
    if !degrees.is_finite() {
        return 0.0;
    }
    let turned = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    let angle = if turned <= -180.0 { turned + 360.0 } else { turned };
    if angle.abs() < 1e-4 { 0.0 } else { angle }
}

/// A box, `rect` turned `degrees`: upright when the angle is (within rounding) none.
pub fn box_at_angle(rect: Rect, degrees: f32) -> Geometry {
    let angle = normal_degrees(degrees);
    if angle == 0.0 { Geometry::Rect(rect) } else { Geometry::Rotated { rect, angle } }
}

/// Whether `rect` turned `degrees` lies on content of `size` (within a unit of rounding).
pub fn inside(rect: Rect, degrees: f32, size: Vec2) -> bool {
    rotated_corners(rect, degrees)
        .iter()
        .all(|corner| corner.x >= -1.0 && corner.y >= -1.0 && corner.x <= size.x + 1.0 && corner.y <= size.y + 1.0)
}

/// Whether `rect`'s centre is on content of `size`: where a turned box being edited is kept.
pub fn centre_inside(rect: Rect, size: Vec2) -> bool {
    Rect::from_min_size(Pos2::ZERO, size).contains(rect.center())
}

/// The edges of a box a handle moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Edges {
    /// The left edge.
    pub left: bool,
    /// The top edge.
    pub top: bool,
    /// The right edge.
    pub right: bool,
    /// The bottom edge.
    pub bottom: bool,
}

impl From<[bool; 4]> for Edges {
    /// The edges `[left, top, right, bottom]` marked.
    fn from([left, top, right, bottom]: [bool; 4]) -> Self {
        Edges { left, top, right, bottom }
    }
}

/// One of a box's eight resize handles: where it is and the edges it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// Where it is, in content units.
    pub at: Pos2,
    /// The edges dragging it moves.
    pub edges: Edges,
}

/// The eight resize handles of an upright `rect`, clockwise from its top left: corners and
/// the middles of its edges.
pub fn handles(rect: Rect) -> [Handle; 8] {
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let (cx, cy) = (rect.center().x, rect.center().y);
    let handle = |x: f32, y: f32, edges: [bool; 4]| Handle { at: Pos2::new(x, y), edges: Edges::from(edges) };
    [
        handle(l, t, [true, true, false, false]),
        handle(cx, t, [false, true, false, false]),
        handle(r, t, [false, true, true, false]),
        handle(r, cy, [false, false, true, false]),
        handle(r, b, [false, false, true, true]),
        handle(cx, b, [false, false, false, true]),
        handle(l, b, [true, false, false, true]),
        handle(l, cy, [true, false, false, false]),
    ]
}

/// The eight resize handles of `rect` turned `degrees`, each with the edges of the box it
/// moves, as [`handles`] gives them for an upright one.
pub fn box_handles(rect: Rect, degrees: f32) -> [Handle; 8] {
    handles(rect).map(|handle| Handle { at: turned(handle.at, rect.center(), degrees), ..handle })
}

/// `rect` turned `degrees` with the `edges` a handle moves brought to `to` along the box's
/// own axes; the other edges stay where they are. An edge stops at the opposite one (whether
/// the box is big enough is the tools' rule).
pub fn resized_edges(rect: Rect, degrees: f32, edges: Edges, to: Pos2) -> Rect {
    let centre = rect.center();
    let local = turned(to, centre, -degrees);
    let mut box_rect = rect;
    if edges.left {
        box_rect.min.x = local.x.min(box_rect.max.x);
    }
    if edges.right {
        box_rect.max.x = local.x.max(box_rect.min.x);
    }
    if edges.top {
        box_rect.min.y = local.y.min(box_rect.max.y);
    }
    if edges.bottom {
        box_rect.max.y = local.y.max(box_rect.min.y);
    }
    Rect::from_center_size(turned(box_rect.center(), centre, degrees), box_rect.size())
}

/// An upright `rect` with the `edges` a handle moves shifted by `delta`, kept inside content
/// of `size` and ordered (dragging an edge past the opposite one flips the box).
pub fn resize(rect: Rect, edges: Edges, delta: Vec2, size: Vec2) -> Rect {
    let mut rect = rect;
    if edges.left {
        rect.min.x += delta.x;
    }
    if edges.top {
        rect.min.y += delta.y;
    }
    if edges.right {
        rect.max.x += delta.x;
    }
    if edges.bottom {
        rect.max.y += delta.y;
    }
    clamp_rect(rect, size)
}

/// The angle (degrees, clockwise) of `point` seen from `centre`.
pub fn bearing(centre: Pos2, point: Pos2) -> f32 {
    let d = point - centre;
    d.y.atan2(d.x).to_degrees()
}

/// `rect` ordered and held inside content of `size` ([`point_within`]).
pub fn clamp_rect(rect: Rect, size: Vec2) -> Rect {
    let rect = Rect::from_two_pos(rect.min, rect.max);
    Rect::from_min_max(point_within(rect.min, size), point_within(rect.max, size))
}

/// Whether a circle touches `rect`. A rect whose corners are out of order or NaN
/// (`Rect::NOTHING` among them) holds nothing, as for `Rect::contains`, and touches no
/// circle.
pub fn circle_hits_rect(centre: Pos2, radius: f32, rect: Rect) -> bool {
    // Written so a NaN corner fails it too; past it, `clamp` has ordered bounds.
    let holds = rect.min.x <= rect.max.x && rect.min.y <= rect.max.y;
    holds && centre.clamp(rect.min, rect.max).distance(centre) <= radius
}

/// `rect` moved by `delta`, no further than the content's edges.
pub fn move_within(rect: Rect, delta: Vec2, size: Vec2) -> Rect {
    rect.translate(delta_within(rect, delta, size))
}

/// As much of `delta` as keeps `bounds` inside content of `size`. Bounds larger than the
/// content stay put on that axis.
pub fn delta_within(bounds: Rect, delta: Vec2, size: Vec2) -> Vec2 {
    let size = content_size(size);
    // Max then min, not clamp: bounds larger than the content must not panic.
    let limit = |delta: f32, low: f32, high: f32| delta.max(low).min(high);
    Vec2::new(
        limit(delta.x, -bounds.min.x, size.x - bounds.max.x),
        limit(delta.y, -bounds.min.y, size.y - bounds.max.y),
    )
}

/// Whether `at` is inside the closed outline `points` (the even-odd rule).
pub fn contains(points: &[Pos2], at: Pos2) -> bool {
    let mut inside = false;
    for (index, a) in points.iter().enumerate() {
        let b = points[(index + 1) % points.len()];
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// The point of segment `a`–`b` nearest `p`, and how far it is.
pub fn project(a: Pos2, b: Pos2, p: Pos2) -> (Pos2, f32) {
    let line = b - a;
    let t = if line.length_sq() > 0.0 { ((p - a).dot(line) / line.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    let point = a + line * t;
    (point, point.distance(p))
}

/// The edge of the outline `points` (`closed` back to the first) nearest `p`: the vertex it
/// starts from, the point on it and how far that is; `None` for fewer than two points.
pub fn nearest_edge(points: &[Pos2], closed: bool, p: Pos2) -> Option<(usize, Pos2, f32)> {
    let edges = if closed && points.len() > 2 { points.len() } else { points.len().saturating_sub(1) };
    (0..edges)
        .map(|edge| {
            let (point, distance) = project(points[edge], points[(edge + 1) % points.len()], p);
            (edge, point, distance)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// `to` moved onto the nearest of the eight directions from `from` (horizontal, vertical or
/// at 45°), as far along it as `to` lies: an edge drawn with Shift held.
pub fn snap_45(from: Pos2, to: Pos2) -> Pos2 {
    let delta = to - from;
    if delta == Vec2::ZERO {
        return to;
    }
    let sector = (delta.y.atan2(delta.x) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as u8;
    match sector {
        0 | 4 => Pos2::new(to.x, from.y),
        2 | 6 => Pos2::new(from.x, to.y),
        // Down-right or up-left: along (1, 1).
        1 | 5 => from + Vec2::splat((delta.x + delta.y) / 2.0),
        // Down-left or up-right: along (1, -1).
        _ => {
            let along = (delta.x - delta.y) / 2.0;
            from + Vec2::new(along, -along)
        }
    }
}

/// The z of the cross product of `origin`→`a` and `origin`→`b`.
fn cross(origin: Pos2, a: Pos2, b: Pos2) -> f32 {
    (a.x - origin.x) * (b.y - origin.y) - (a.y - origin.y) * (b.x - origin.x)
}

/// Whether segments `a`–`b` and `c`–`d` cross at a point inside both.
fn segments_cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Whether no two edges of the closed outline `points` that do not share a vertex cross (a
/// quad drawn as a bow tie is not simple).
pub fn is_simple(points: &[Pos2]) -> bool {
    let count = points.len();
    for first in 0..count {
        for second in first + 2..count {
            if first == 0 && second == count - 1 {
                // Adjacent through the closing edge.
                continue;
            }
            let (a, b) = (points[first], points[(first + 1) % count]);
            let (c, d) = (points[second], points[(second + 1) % count]);
            if segments_cross(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

/// The triangles of a simple polygon (ear clipping), as indices into `points`: what fills one
/// that is not convex. Empty for fewer than three points; a self-crossing outline stops where
/// no ear is left.
pub fn triangulate(points: &[Pos2]) -> Vec<[u32; 3]> {
    let mut left: Vec<usize> = (0..points.len()).collect();
    if twice_area(points) < 0.0 {
        left.reverse();
    }
    let mut triangles = Vec::new();
    let mut guard = 0;
    while left.len() > 3 && guard < points.len() * points.len() {
        guard += 1;
        let Some(ear) = find_ear(points, &left) else { break };
        let count = left.len();
        triangles.push([left[(ear + count - 1) % count] as u32, left[ear] as u32, left[(ear + 1) % count] as u32]);
        left.remove(ear);
    }
    if let [a, b, c] = left[..] {
        triangles.push([a as u32, b as u32, c as u32]);
    }
    triangles
}

/// Of the polygon `points` still `left` (clockwise on screen), a vertex whose triangle with
/// its neighbours turns the right way and holds no other vertex.
fn find_ear(points: &[Pos2], left: &[usize]) -> Option<usize> {
    let count = left.len();
    (0..count).find(|&i| {
        let (a, b, c) = (points[left[(i + count - 1) % count]], points[left[i]], points[left[(i + 1) % count]]);
        cross(a, b, c) > 0.0
            && !left.iter().any(|&other| {
                let p = points[other];
                p != a && p != b && p != c && cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
            })
    })
}

/// Paint the closed outline `points` into `data` (`width` × `height`, row-major): every
/// pixel whose centre lies inside it (even-odd) gets `value`.
pub fn fill_polygon(data: &mut [u8], width: usize, height: usize, points: &[Pos2], value: u8) {
    let mut crossings: Vec<f32> = Vec::new();
    for row in 0..height {
        let y = row as f32 + 0.5;
        crossings.clear();
        for (index, a) in points.iter().enumerate() {
            let b = points[(index + 1) % points.len()];
            // Half-open in y, so a vertex on the row counts once.
            if (a.y <= y) != (b.y <= y) {
                // From the upper end whichever way the edge runs.
                let (top, bottom) = if a.y <= b.y { (*a, b) } else { (b, *a) };
                crossings.push(top.x + (y - top.y) / (bottom.y - top.y) * (bottom.x - top.x));
            }
        }
        crossings.sort_by(f32::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            // Pixels whose centre x + 0.5 lies in [left, right).
            let first = ((pair[0] - 0.5).ceil().max(0.0) as usize).min(width);
            let last = ((pair[1] - 0.5).ceil().max(0.0) as usize).min(width);
            if let Some(line) = data.get_mut(row * width + first..row * width + last.max(first)) {
                line.fill(value);
            }
        }
    }
}

#[cfg(test)]
mod tests;
