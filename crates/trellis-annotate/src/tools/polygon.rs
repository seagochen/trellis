//! Place a polygon one click at a time. It closes on a click back at its first point or on
//! Enter; a quadrilateral closes itself at its fourth point. With Shift held the edge to the
//! new point is horizontal, vertical or at 45°. Backspace takes back the picked point, else the
//! last one; Escape gives the whole outline up.
//!
//! Before it closes, the points placed can be changed: dragged, picked with a click and
//! removed with Delete, and on a polygon a click on the line between two of them puts a new
//! point there. The points being placed are not undo steps: the program stores the shape when
//! it is done.
//!
//! A press on a placed point drags it once the pointer moves past the slop; a press that
//! moves that far is no click. Delete and Backspace wait for the button to be up, so a point
//! is never taken away under a drag. An outline too small to hand over ([`big_enough`]) is
//! given up when it closes.

use egui::Pos2;
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::ANNOTATE_GRAB;

use super::gesture::{Button, big_enough};
use super::{Edit, Event, Key};
use crate::geometry::{Geometry, snap_45};
use crate::hit::{edge_at, nearest_point};

/// Which shape the points make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PathKind {
    /// Three or more points, closed by a click on the first or Enter.
    #[default]
    Polygon,
    /// Four points: it closes itself at the fourth.
    Quad,
}

/// Places a polygon or a quadrilateral one click at a time.
#[derive(Clone, Debug)]
pub struct PolygonTool {
    kind: PathKind,
    /// Placed so far (content units).
    points: Vec<Pos2>,
    /// The point picked with a click, for Delete.
    picked: Option<usize>,
    /// Pressed on the placed point there is, if any; dragging placed point `index`.
    button: Button<Option<usize>, usize>,
    /// Where the pointer last was (screen) and whether Shift was held: the next point's
    /// preview.
    hover: Option<(Pos2, bool)>,
}

impl Default for PolygonTool {
    fn default() -> Self {
        Self::new(PathKind::Polygon)
    }
}

impl PolygonTool {
    /// A tool placing a `kind`, no point placed.
    pub fn new(kind: PathKind) -> Self {
        Self { kind, points: Vec::new(), picked: None, button: Button::Up, hover: None }
    }

    /// What it places.
    pub fn kind(&self) -> PathKind {
        self.kind
    }

    /// The points placed so far (content units).
    pub fn points(&self) -> &[Pos2] {
        &self.points
    }

    /// The point picked with a click, for Delete.
    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// Whether an outline is being placed: a program asks before it lets the user leave (it
    /// is lost unless closed).
    pub fn is_placing(&self) -> bool {
        !self.points.is_empty()
    }

    /// Where the next point would go with the pointer where it last was (content units):
    /// what the line from the last point is drawn to. None while a placed point is dragged.
    pub fn preview(&self, view: &View) -> Option<Pos2> {
        let (at, shift) = self.hover?;
        (self.is_placing() && self.button.dragging().is_none()).then(|| self.next_point(view, at, shift))
    }

    /// Whether a click at `pointer` (screen) would close the polygon: on its first point,
    /// with three placed.
    pub fn closes_at(&self, view: &View, pointer: Pos2) -> bool {
        self.kind == PathKind::Polygon
            && self.points.len() >= 3
            && self.points.first().is_some_and(|first| view.to_screen(*first).distance(pointer) <= ANNOTATE_GRAB)
    }

    /// Give the outline up.
    pub fn cancel(&mut self) {
        self.points.clear();
        self.picked = None;
        self.button = Button::Up;
    }

    /// What `event` does to the outline being placed.
    pub fn event(&mut self, view: &View, event: &Event) -> Edit<Geometry> {
        match *event {
            Event::Press { at, .. } => {
                self.button = Button::Pressed { origin: at, on: self.point_at(view, at) };
                Edit::Nothing
            }
            Event::Move { at, modifiers } => {
                self.hover = Some((at, modifiers.shift));
                self.moved(view, at)
            }
            Event::Release { at, modifiers } => match self.button.release() {
                Button::Dragging(_) => Edit::Going,
                Button::Pressed { .. } => self.click(view, at, modifiers.shift),
                Button::Up => Edit::Nothing,
            },
            Event::Key(key) => self.key(view, key),
        }
    }

    /// The pointer moved to `at` (screen): a placed point pressed on starts to follow it.
    fn moved(&mut self, view: &View, at: Pos2) -> Edit<Geometry> {
        let Some((&mut index, _)) = self.button.moved(at, |_, point| point) else { return Edit::Nothing };
        self.picked = Some(index);
        match self.points.get_mut(index) {
            Some(point) => {
                *point = view.to_content_clamped(at);
                Edit::Going
            }
            None => Edit::Nothing,
        }
    }

    /// A click at `pointer` (screen): it closes the polygon on its first point, picks a placed
    /// point, puts a point on the line between two, or places the next one.
    fn click(&mut self, view: &View, pointer: Pos2, shift: bool) -> Edit<Geometry> {
        if self.closes_at(view, pointer) {
            return self.finish(view);
        }
        if let Some(index) = self.point_at(view, pointer) {
            self.picked = Some(index);
            return Edit::Going;
        }
        if let Some((edge, at)) =
            (self.kind == PathKind::Polygon).then(|| edge_at(&self.points, false, view, pointer)).flatten()
        {
            self.points.insert(edge + 1, at);
            self.picked = Some(edge + 1);
            return Edit::Going;
        }
        let point = self.next_point(view, pointer, shift);
        self.points.push(point);
        self.picked = None;
        match (self.kind, self.points.len()) {
            (PathKind::Quad, 4) => self.finish(view),
            (_, 1) => Edit::Started,
            _ => Edit::Going,
        }
    }

    /// What a key does to the outline being placed. Delete and Backspace wait for the button
    /// to be up: a point taken away under a drag would shift the one dragged.
    fn key(&mut self, view: &View, key: Key) -> Edit<Geometry> {
        let removes = matches!(key, Key::Delete | Key::Back);
        if self.points.is_empty() || (removes && !self.button.is_up()) {
            return Edit::Nothing;
        }
        match key {
            Key::Close => self.finish(view),
            Key::Delete | Key::Back => {
                let picked = self.picked.take().filter(|index| *index < self.points.len());
                match (key, picked) {
                    (_, Some(index)) => {
                        self.points.remove(index);
                    }
                    (Key::Back, None) => {
                        self.points.pop();
                    }
                    _ => return Edit::Nothing,
                }
                if self.points.is_empty() { Edit::Cancelled } else { Edit::Going }
            }
            Key::Cancel => {
                self.cancel();
                Edit::Cancelled
            }
        }
    }

    /// The placed point nearest `pointer` (screen) within reach.
    fn point_at(&self, view: &View, pointer: Pos2) -> Option<usize> {
        nearest_point(
            self.points.iter().enumerate().map(|(index, point)| (index, view.to_screen(*point))),
            pointer,
            ANNOTATE_GRAB,
        )
    }

    /// Where a click at `pointer` (screen) puts the next point: snapped from the last one with
    /// Shift, inside the content.
    fn next_point(&self, view: &View, pointer: Pos2, shift: bool) -> Pos2 {
        let at = view.to_content_clamped(pointer);
        match self.points.last() {
            Some(last) if shift => view.clamp(snap_45(*last, at)),
            _ => at,
        }
    }

    /// Close the outline: the shape when it has points enough (else nothing, the points
    /// kept); given up when it is too small to hand over.
    fn finish(&mut self, view: &View) -> Edit<Geometry> {
        let geometry = match (self.kind, self.points.as_slice()) {
            (PathKind::Quad, [a, b, c, d]) => Geometry::Quad([*a, *b, *c, *d]),
            (PathKind::Polygon, points) if points.len() >= 3 => Geometry::Polygon(points.to_vec()),
            _ => return Edit::Nothing,
        };
        self.cancel();
        if big_enough(view, &geometry) { Edit::Done(geometry) } else { Edit::Cancelled }
    }
}
