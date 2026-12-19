//! Select, move and resize shapes: boxes, upright or turned, by their eight handles (or turn
//! them by their corners, [`Handles::Turn`]); quadrilaterals, polygons and points by their
//! vertices. On the selected polygon a click on an edge inserts a vertex there, and a drag that
//! starts on one inserts it and moves it; Delete (or Backspace) with a vertex picked removes it
//! while three are left. Escape gives a drag up.
//!
//! The shapes are the program's: the tool reads them at every event, shows a drag as a preview
//! ([`SelectTool::preview`]), and hands the shape it made over when the drag ends
//! ([`Edit::Done`]), for the program to store as one undo step.
//!
//! A press or a drag is bound to the shape it began on, as it was then: when an event finds
//! the program's shape at that index changed or gone (an undo, a redo, an edit the program
//! made), the drag is given up ([`Edit::Cancelled`]) and nothing is handed over. The selection
//! and the picked vertex are held within the shapes and the selected shape's vertices.
//!
//! The tool compares the shape kind and its stored coordinates and angle in order. Two NaNs
//! in the same field count as unchanged, as do positive and negative zero.

use egui::{Pos2, Vec2};
use trellis_egui::canvas::View;

use super::{Edit, Event, Key, slipped};
use crate::geometry::{Edges, Geometry, TURN_SNAP, bearing, box_at_angle, centre_inside, resize, resized_edges};
use crate::hit::{Grip, Handles, Hit, hit};

/// A shape the select tool changed: which, and what it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeEdit {
    /// The shape's index in the program's list.
    pub index: usize,
    /// What it is now.
    pub geometry: Geometry,
}

/// What a drag does to the selected shape.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// Moves it.
    Move,
    /// Moves the edges of a box.
    Resize(Edges),
    /// Moves one of its vertices.
    Vertex(usize),
    /// Turns a box: the pointer's bearing from its centre and its angle when the drag began.
    Turn { from: f32, angle: f32 },
}

/// The shape a press landed on: its index in the program's list and what it was then.
#[derive(Clone, Debug, PartialEq)]
struct Target {
    index: usize,
    was: Geometry,
}

impl Target {
    /// Shape `index` of `shapes`, as it is now.
    fn of(shapes: &[Geometry], index: usize) -> Option<Target> {
        Some(Target { index, was: shapes.get(index)?.clone() })
    }

    /// Whether `shapes` still hold it, unchanged, at its index.
    fn holds(&self, shapes: &[Geometry]) -> bool {
        shapes.get(self.index).is_some_and(|shape| same_geometry(shape, &self.was))
    }
}

/// Compare snapshots without invoking emath's debug assertions on NaN positions.
fn same_geometry(a: &Geometry, b: &Geometry) -> bool {
    fn same(x: f32, y: f32) -> bool {
        x == y || (x.is_nan() && y.is_nan())
    }
    fn point(a: Pos2, b: Pos2) -> bool {
        same(a.x, b.x) && same(a.y, b.y)
    }
    fn bounds(a: &egui::Rect, b: &egui::Rect) -> bool {
        point(a.min, b.min) && point(a.max, b.max)
    }
    fn vertices(a: &[Pos2], b: &[Pos2]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(&p, &q)| point(p, q))
    }

    // Matched on `a` alone so that a new kind of shape must be given its comparison here.
    match a {
        Geometry::Rect(a) => matches!(b, Geometry::Rect(b) if bounds(a, b)),
        Geometry::Rotated { rect: a, angle: x } => {
            matches!(b, Geometry::Rotated { rect: b, angle: y } if bounds(a, b) && same(*x, *y))
        }
        Geometry::Quad(a) => matches!(b, Geometry::Quad(b) if vertices(a, b)),
        Geometry::Polygon(a) => matches!(b, Geometry::Polygon(b) if vertices(a, b)),
        Geometry::Point(a) => matches!(b, Geometry::Point(b) if point(*a, *b)),
    }
}

/// What the primary button is doing.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    /// Up.
    Idle,
    /// Pressed at `origin` (screen), on `hit` of `target` if anything; not moved far yet.
    Pressed { origin: Pos2, on: Option<(Hit, Target)> },
    /// Dragging `target`: what the drag does, from `origin` (content units), on `base` (the
    /// shape as the drag began, a vertex inserted if it began on an edge), making `now`.
    Dragging { target: Target, drag: Drag, origin: Pos2, base: Geometry, now: Geometry },
}

impl Phase {
    /// The shape the button is on, pressed or dragging.
    fn target(&self) -> Option<&Target> {
        match self {
            Phase::Pressed { on, .. } => on.as_ref().map(|(_, target)| target),
            Phase::Dragging { target, .. } => Some(target),
            Phase::Idle => None,
        }
    }
}

/// Selects, moves and resizes shapes and their vertices.
#[derive(Clone, Debug)]
pub struct SelectTool {
    selected: Option<usize>,
    /// The selected shape's vertex last picked, for Delete.
    vertex: Option<usize>,
    handles: Handles,
    phase: Phase,
}

impl Default for SelectTool {
    fn default() -> Self {
        Self { selected: None, vertex: None, handles: Handles::Resize, phase: Phase::Idle }
    }
}

impl SelectTool {
    /// The shape selected (its index in the program's list).
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Select shape `index`, or none (when the program's list changed under it, say).
    pub fn select(&mut self, index: Option<usize>) {
        if self.selected != index {
            self.vertex = None;
        }
        self.selected = index;
    }

    /// The selected shape's picked vertex.
    pub fn picked_vertex(&self) -> Option<usize> {
        self.vertex
    }

    /// What the selected box's handles do.
    pub fn handles(&self) -> Handles {
        self.handles
    }

    /// Let the selected box's handles resize it or turn it.
    pub fn set_handles(&mut self, handles: Handles) {
        self.handles = handles;
    }

    /// The shape a drag going on is making, to draw in place of the stored one.
    pub fn preview(&self) -> Option<(usize, &Geometry)> {
        match &self.phase {
            Phase::Dragging { target, now, .. } => Some((target.index, now)),
            _ => None,
        }
    }

    /// Give the drag going on up.
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
    }

    /// What `event` does to the selection and to `shapes` (the program's, in drawing order:
    /// the list as it is now, at every event). An edit handed over is of the shape at its index
    /// in these `shapes`; if the shape a drag began on is no longer there as it was, the drag is
    /// given up instead ([`Edit::Cancelled`]).
    pub fn event(&mut self, view: &View, shapes: &[Geometry], event: &Event) -> Edit<ShapeEdit> {
        if self.follow(shapes) {
            return Edit::Cancelled;
        }
        match *event {
            Event::Press { at, .. } => {
                let found = hit(shapes, self.selected, self.handles, view, at);
                self.pressed(found);
                let on = found.and_then(|found| Some((found, Target::of(shapes, self.target_of(found)?)?)));
                self.phase = Phase::Pressed { origin: at, on };
                Edit::Nothing
            }
            Event::Move { at, modifiers } => self.moved(view, at, modifiers.shift),
            Event::Release { .. } => match std::mem::replace(&mut self.phase, Phase::Idle) {
                Phase::Dragging { target, base, now, .. } => dropped(target, base, now),
                Phase::Pressed { on, .. } => self.click(on),
                Phase::Idle => Edit::Nothing,
            },
            Event::Key(key) => self.key(shapes, key),
        }
    }

    /// Keep up with `shapes` as the program has them now: the selection and the picked vertex
    /// held within them, and a press or a drag given up if its shape changed or went. Whether
    /// a drag was given up.
    fn follow(&mut self, shapes: &[Geometry]) -> bool {
        let selected = self.selected.and_then(|index| shapes.get(index));
        if selected.is_none() {
            self.select(None);
        }
        if self.vertex.is_some_and(|vertex| selected.is_none_or(|shape| vertex >= shape.points().len())) {
            self.vertex = None;
        }
        if self.phase.target().is_none_or(|target| target.holds(shapes)) {
            return false;
        }
        let dragging = matches!(self.phase, Phase::Dragging { .. });
        self.phase = Phase::Idle;
        dragging
    }

    /// The shape `found` is part of: a handle's or an edge's is the selected one.
    fn target_of(&self, found: Hit) -> Option<usize> {
        match found {
            Hit::Vertex { shape, .. } | Hit::Shape(shape) => Some(shape),
            Hit::Handle(_) | Hit::Edge { .. } => self.selected,
        }
    }

    /// A press on `found`: a vertex or a shape is selected at once, so a drag moves it.
    fn pressed(&mut self, found: Option<Hit>) {
        match found {
            Some(Hit::Vertex { shape, index }) => {
                self.select(Some(shape));
                self.vertex = Some(index);
            }
            Some(Hit::Shape(shape)) => self.select(Some(shape)),
            _ => {}
        }
    }

    /// The pointer moved to `at` (screen): a press far enough away starts a drag, a drag
    /// follows it.
    fn moved(&mut self, view: &View, at: Pos2, shift: bool) -> Edit<ShapeEdit> {
        let pressed = match &self.phase {
            Phase::Pressed { origin, on } => Some((*origin, on.clone())),
            Phase::Dragging { .. } => None,
            Phase::Idle => return Edit::Nothing,
        };
        let started = pressed.is_some();
        if let Some((origin, on)) = pressed {
            if !slipped(origin, at) {
                return Edit::Nothing;
            }
            match on.and_then(|(hit, target)| self.start(view, origin, hit, target)) {
                Some(phase) => self.phase = phase,
                None => {
                    self.phase = Phase::Idle;
                    return Edit::Nothing;
                }
            }
        }
        if let Phase::Dragging { drag, origin, base, now, .. } = &mut self.phase {
            *now = dragged(*drag, base, *origin, view, at, shift);
        }
        if started { Edit::Started } else { Edit::Going }
    }

    /// The drag a press at `origin` (screen) on `hit` of `target` starts, once the pointer
    /// moved.
    fn start(&mut self, view: &View, origin: Pos2, hit: Hit, target: Target) -> Option<Phase> {
        let (base, drag) = match hit {
            Hit::Handle(Grip::Edges(edges)) => (target.was.clone(), Drag::Resize(edges)),
            Hit::Handle(Grip::Turn) => {
                let (rect, angle) = target.was.as_box()?;
                (target.was.clone(), Drag::Turn { from: bearing(rect.center(), view.to_content(origin)), angle })
            }
            Hit::Vertex { index, .. } => (target.was.clone(), Drag::Vertex(index)),
            Hit::Edge { edge, at } => {
                self.vertex = Some(edge + 1);
                (target.was.with_inserted(edge, at), Drag::Vertex(edge + 1))
            }
            Hit::Shape(_) => (target.was.clone(), Drag::Move),
        };
        let origin = view.to_content(origin);
        Some(Phase::Dragging { target, drag, origin, now: base.clone(), base })
    }

    /// A click on `on`: on the selected polygon's edge it inserts a vertex; else it picks the
    /// vertex or the shape there, or clears the selection.
    fn click(&mut self, on: Option<(Hit, Target)>) -> Edit<ShapeEdit> {
        match on {
            Some((Hit::Edge { edge, at }, target)) => {
                self.vertex = Some(edge + 1);
                Edit::Done(ShapeEdit { index: target.index, geometry: target.was.with_inserted(edge, at) })
            }
            Some((Hit::Shape(_), _)) => {
                self.vertex = None;
                Edit::Nothing
            }
            Some((Hit::Vertex { .. } | Hit::Handle(_), _)) => Edit::Nothing,
            None => {
                self.select(None);
                Edit::Nothing
            }
        }
    }

    /// What a key does: Delete or Backspace removes the picked vertex, Escape gives a drag up
    /// (or clears the selection).
    fn key(&mut self, shapes: &[Geometry], key: Key) -> Edit<ShapeEdit> {
        match key {
            Key::Delete | Key::Back => {
                let (Some(index), Some(vertex)) = (self.selected, self.vertex) else { return Edit::Nothing };
                let Some(geometry) = shapes.get(index).and_then(|shape| shape.without_vertex(vertex)) else {
                    return Edit::Nothing;
                };
                self.vertex = None;
                Edit::Done(ShapeEdit { index, geometry })
            }
            Key::Cancel => match std::mem::replace(&mut self.phase, Phase::Idle) {
                Phase::Dragging { .. } => Edit::Cancelled,
                _ => {
                    self.select(None);
                    Edit::Nothing
                }
            },
            Key::Close => Edit::Nothing,
        }
    }
}

/// A drag of `target` ended, having made `now` from `base`.
fn dropped(target: Target, base: Geometry, now: Geometry) -> Edit<ShapeEdit> {
    // A vertex inserted on an edge is a change even if it was not moved.
    let changed = !same_geometry(&target.was, &now) || !same_geometry(&base, &now);
    if changed { Edit::Done(ShapeEdit { index: target.index, geometry: now }) } else { Edit::Nothing }
}

/// `base` after `drag` from `origin` (content units) to the pointer at `at` (screen); a turn
/// snaps with `shift`.
fn dragged(drag: Drag, base: &Geometry, origin: Pos2, view: &View, at: Pos2, shift: bool) -> Geometry {
    let unclamped = view.to_content(at);
    let delta: Vec2 = unclamped - origin;
    match (drag, base) {
        (Drag::Move, geometry) => geometry.moved_within(delta, view.size),
        (Drag::Resize(edges), Geometry::Rect(rect)) => Geometry::Rect(resize(*rect, edges, delta, view.size)),
        (Drag::Resize(edges), Geometry::Rotated { rect, angle }) => {
            // Along the box's own axes, its centre kept on the content.
            let resized = resized_edges(*rect, *angle, edges, unclamped);
            Geometry::Rotated { rect: if centre_inside(resized, view.size) { resized } else { *rect }, angle: *angle }
        }
        (Drag::Turn { from, angle }, geometry) => match geometry.as_box() {
            Some((rect, _)) => {
                let turned = angle + bearing(rect.center(), unclamped) - from;
                box_at_angle(rect, if shift { (turned / TURN_SNAP).round() * TURN_SNAP } else { turned })
            }
            None => geometry.clone(),
        },
        (Drag::Vertex(index), geometry) => geometry.with_vertex(index, view.to_content_clamped(at)),
        (Drag::Resize(_), geometry) => geometry.clone(),
    }
}
