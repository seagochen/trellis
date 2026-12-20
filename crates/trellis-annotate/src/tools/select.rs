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
//! in the same field count as unchanged, as do positive and negative zero. A picked vertex is
//! bound to the outline it was picked on, its kind and how many vertices it has: once the
//! selected shape is another outline (an undo turned it into a box, or took a vertex away),
//! no vertex is picked.
//!
//! A press drags once the pointer moves past the slop; a press that moves that far is no
//! click. Delete and Backspace wait for the button to be up. A drag that resizes a shape, or
//! moves or deletes a vertex, is given up when what it made is too small to hand over
//! ([`big_enough`]).

use egui::{Pos2, Vec2};
use trellis_egui::canvas::View;

use super::gesture::{Button, big_enough};
use super::{Edit, Event, Key};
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

/// A drag going on: of `target`, what it does, from `origin` (content units), on `base` (the
/// shape as the drag began, a vertex inserted if it began on an edge), making `now`.
#[derive(Clone, Debug, PartialEq)]
struct Dragging {
    target: Target,
    drag: Drag,
    origin: Pos2,
    base: Geometry,
    now: Geometry,
}

/// What the primary button is doing: pressed on `hit` of a target if anything, or dragging.
type Phase = Button<Option<(Hit, Target)>, Dragging>;

/// The shape the button is on, pressed or dragging.
fn target_of_phase(phase: &Phase) -> Option<&Target> {
    match phase {
        Button::Pressed { on, .. } => on.as_ref().map(|(_, target)| target),
        Button::Dragging(dragging) => Some(&dragging.target),
        Button::Up => None,
    }
}

/// An outline as far as a vertex index into it goes: the shape's kind and how many vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Outline {
    kind: std::mem::Discriminant<Geometry>,
    vertices: usize,
}

impl Outline {
    fn of(geometry: &Geometry) -> Outline {
        Outline { kind: std::mem::discriminant(geometry), vertices: geometry.points().len() }
    }
}

/// A picked vertex: its index and the outline it was picked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Picked {
    index: usize,
    on: Outline,
}

impl Picked {
    /// Vertex `index` of `geometry`.
    fn of(index: usize, geometry: &Geometry) -> Picked {
        Picked { index, on: Outline::of(geometry) }
    }

    /// Whether it is still a vertex of `geometry`: the outline it was picked on.
    fn holds(&self, geometry: &Geometry) -> bool {
        self.on == Outline::of(geometry) && self.index < self.on.vertices
    }
}

/// Selects, moves and resizes shapes and their vertices.
#[derive(Clone, Debug)]
pub struct SelectTool {
    selected: Option<usize>,
    /// The selected shape's vertex last picked, for Delete.
    vertex: Option<Picked>,
    handles: Handles,
    phase: Phase,
}

impl Default for SelectTool {
    fn default() -> Self {
        Self { selected: None, vertex: None, handles: Handles::Resize, phase: Button::Up }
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

    /// The selected shape's picked vertex: the one a drag moves, else the one last picked.
    pub fn picked_vertex(&self) -> Option<usize> {
        match self.phase.dragging() {
            Some(Dragging { drag: Drag::Vertex(index), .. }) => Some(*index),
            _ => self.vertex.map(|picked| picked.index),
        }
    }

    /// Where the picked vertex is (content units): on the selected shape as a drag going on
    /// makes it, else as it is in `shapes` (the program's, as they are now). None once that
    /// shape is no longer the outline the vertex was picked on, even before the next event
    /// tells the tool (a frame drawn right after an undo).
    pub fn picked_point(&self, shapes: &[Geometry]) -> Option<Pos2> {
        if let Some(Dragging { drag: Drag::Vertex(index), now, .. }) = self.phase.dragging() {
            return now.points().get(*index).copied();
        }
        let (picked, selected) = (self.vertex?, self.selected?);
        let shape = match self.preview() {
            Some((dragged, now)) if dragged == selected => now,
            _ => shapes.get(selected)?,
        };
        picked.holds(shape).then(|| shape.points().get(picked.index).copied()).flatten()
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
        self.phase.dragging().map(|dragging| (dragging.target.index, &dragging.now))
    }

    /// Give the drag going on up.
    pub fn cancel(&mut self) {
        self.phase = Button::Up;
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
                self.pressed(shapes, found);
                let on = found.and_then(|found| Some((found, Target::of(shapes, self.target_of(found)?)?)));
                self.phase = Button::Pressed { origin: at, on };
                Edit::Nothing
            }
            Event::Move { at, modifiers } => self.moved(view, at, modifiers.shift),
            Event::Release { .. } => match self.phase.release() {
                Button::Dragging(dragging) => self.dropped(view, dragging),
                Button::Pressed { on, .. } => self.click(on),
                Button::Up => Edit::Nothing,
            },
            Event::Key(key) => self.key(view, shapes, key),
        }
    }

    /// Keep up with `shapes` as the program has them now: the selection held within them, the
    /// picked vertex dropped once its outline changed, and a press or a drag given up if its
    /// shape changed or went. Whether a drag was given up.
    fn follow(&mut self, shapes: &[Geometry]) -> bool {
        let selected = self.selected.and_then(|index| shapes.get(index));
        if selected.is_none() {
            self.select(None);
        }
        if self.vertex.is_some_and(|picked| selected.is_none_or(|shape| !picked.holds(shape))) {
            self.vertex = None;
        }
        if target_of_phase(&self.phase).is_none_or(|target| target.holds(shapes)) {
            return false;
        }
        matches!(self.phase.release(), Button::Dragging(_))
    }

    /// The shape `found` is part of: a handle's or an edge's is the selected one.
    fn target_of(&self, found: Hit) -> Option<usize> {
        match found {
            Hit::Vertex { shape, .. } | Hit::Shape(shape) => Some(shape),
            Hit::Handle(_) | Hit::Edge { .. } => self.selected,
        }
    }

    /// A press on `found` among `shapes`: a vertex or a shape is selected at once, so a drag
    /// moves it.
    fn pressed(&mut self, shapes: &[Geometry], found: Option<Hit>) {
        match found {
            Some(Hit::Vertex { shape, index }) => {
                self.select(Some(shape));
                self.vertex = shapes.get(shape).map(|geometry| Picked::of(index, geometry));
            }
            Some(Hit::Shape(shape)) => self.select(Some(shape)),
            _ => {}
        }
    }

    /// The pointer moved to `at` (screen): a press far enough away starts a drag, a drag
    /// follows it.
    fn moved(&mut self, view: &View, at: Pos2, shift: bool) -> Edit<ShapeEdit> {
        let begin = |origin, on: Option<(Hit, Target)>| on.and_then(|(hit, target)| start(view, origin, hit, target));
        let Some((dragging, started)) = self.phase.moved(at, begin) else { return Edit::Nothing };
        // A drag that cannot reach the pointer keeps what it last made.
        if let Some(now) = dragged(dragging.drag, &dragging.base, dragging.origin, view, at, shift) {
            dragging.now = now;
        }
        if started { Edit::Started } else { Edit::Going }
    }

    /// A click on `on`: on the selected polygon's edge it inserts a vertex; else it picks the
    /// vertex or the shape there, or clears the selection.
    fn click(&mut self, on: Option<(Hit, Target)>) -> Edit<ShapeEdit> {
        match on {
            Some((Hit::Edge { edge, at }, target)) => {
                let geometry = target.was.with_inserted(edge, at);
                self.vertex = Some(Picked::of(edge + 1, &geometry));
                Edit::Done(ShapeEdit { index: target.index, geometry })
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

    /// What a key does: Delete or Backspace removes the picked vertex (with the button up, and
    /// while what is left is big enough), Escape gives a drag up (or clears the selection).
    fn key(&mut self, view: &View, shapes: &[Geometry], key: Key) -> Edit<ShapeEdit> {
        match key {
            Key::Delete | Key::Back => {
                let (Some(index), Some(picked), true) = (self.selected, self.vertex, self.phase.is_up()) else {
                    return Edit::Nothing;
                };
                let Some(geometry) = shapes
                    .get(index)
                    .and_then(|shape| shape.without_vertex(picked.index))
                    .filter(|geometry| big_enough(view, geometry))
                else {
                    return Edit::Nothing;
                };
                self.vertex = None;
                Edit::Done(ShapeEdit { index, geometry })
            }
            Key::Cancel => match self.phase.release() {
                Button::Dragging(_) => Edit::Cancelled,
                _ => {
                    self.select(None);
                    Edit::Nothing
                }
            },
            Key::Close => Edit::Nothing,
        }
    }

    /// A drag ended: what it made handed over, the vertex it moved picked. A drag that
    /// changed nothing hands nothing over; one that resized the shape or moved a vertex is
    /// given up when what it made is too small.
    fn dropped(&mut self, view: &View, dragging: Dragging) -> Edit<ShapeEdit> {
        let Dragging { target, drag, base, now, .. } = dragging;
        if let Drag::Vertex(index) = drag {
            self.vertex = Some(Picked::of(index, &now));
        }
        // A vertex inserted on an edge is a change even if it was not moved.
        let changed = !same_geometry(&target.was, &now) || !same_geometry(&base, &now);
        let resizes = matches!(drag, Drag::Resize(_) | Drag::Vertex(_));
        match (changed, resizes && !big_enough(view, &now)) {
            (false, _) => Edit::Nothing,
            (true, true) => Edit::Cancelled,
            (true, false) => Edit::Done(ShapeEdit { index: target.index, geometry: now }),
        }
    }
}

/// The drag a press at `origin` (screen) on `hit` of `target` starts, once the pointer
/// moved.
fn start(view: &View, origin: Pos2, hit: Hit, target: Target) -> Option<Dragging> {
    let (base, drag) = match hit {
        Hit::Handle(Grip::Edges(edges)) => (target.was.clone(), Drag::Resize(edges)),
        Hit::Handle(Grip::Turn) => {
            let (rect, angle) = target.was.as_box()?;
            (target.was.clone(), Drag::Turn { from: bearing(rect.center(), view.to_content(origin)), angle })
        }
        Hit::Vertex { index, .. } => (target.was.clone(), Drag::Vertex(index)),
        Hit::Edge { edge, at } => (target.was.with_inserted(edge, at), Drag::Vertex(edge + 1)),
        Hit::Shape(_) => (target.was.clone(), Drag::Move),
    };
    let origin = view.to_content(origin);
    Some(Dragging { target, drag, origin, now: base.clone(), base })
}

/// `base` after `drag` from `origin` (content units) to the pointer at `at` (screen); a turn
/// snaps with `shift`. None where the drag cannot go: a turned box resized so far that its
/// centre would leave the content.
fn dragged(drag: Drag, base: &Geometry, origin: Pos2, view: &View, at: Pos2, shift: bool) -> Option<Geometry> {
    let unclamped = view.to_content(at);
    let delta: Vec2 = unclamped - origin;
    Some(match (drag, base) {
        (Drag::Move, geometry) => geometry.moved_within(delta, view.size),
        (Drag::Resize(edges), Geometry::Rect(rect)) => Geometry::Rect(resize(*rect, edges, delta, view.size)),
        (Drag::Resize(edges), Geometry::Rotated { rect, angle }) => {
            // Along the box's own axes, its centre kept on the content.
            let resized = resized_edges(*rect, *angle, edges, unclamped);
            if !centre_inside(resized, view.size) {
                return None;
            }
            Geometry::Rotated { rect: resized, angle: *angle }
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
    })
}
