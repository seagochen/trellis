//! Select, move and resize shapes: boxes, upright or turned, by their eight handles (or turn
//! them by their corners, [`Handles::Turn`]); quadrilaterals, polygons and points by their
//! vertices. On the selected polygon a click on an edge inserts a vertex there, and a drag that
//! starts on one inserts it and moves it; Delete (or Backspace) with a vertex picked removes it
//! while three are left. Escape gives a drag up.
//!
//! The shapes are the program's: the tool reads them at every event, shows a drag as a preview
//! ([`SelectTool::preview`]), and hands the shape it made over when the drag ends
//! ([`Edit::Done`]), for the program to store as one undo step.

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

/// What the primary button is doing.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    /// Up.
    Idle,
    /// Pressed at `origin` (screen) on `hit`; not moved far yet.
    Pressed { origin: Pos2, hit: Option<Hit> },
    /// Dragging shape `index`: what the drag does, from `origin` (content units), on `base`
    /// (the shape as the drag began, a vertex inserted if it began on an edge), making `now`.
    Dragging { index: usize, drag: Drag, origin: Pos2, base: Geometry, now: Geometry },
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
            Phase::Dragging { index, now, .. } => Some((*index, now)),
            _ => None,
        }
    }

    /// Give the drag going on up.
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
    }

    /// What `event` does to the selection and to `shapes` (the program's, in drawing order).
    pub fn event(&mut self, view: &View, shapes: &[Geometry], event: &Event) -> Edit<ShapeEdit> {
        if self.selected.is_some_and(|index| index >= shapes.len()) {
            self.select(None);
        }
        match *event {
            Event::Press { at, .. } => {
                let found = hit(shapes, self.selected, self.handles, view, at);
                self.pressed(found);
                self.phase = Phase::Pressed { origin: at, hit: found };
                Edit::Nothing
            }
            Event::Move { at, modifiers } => self.moved(view, shapes, at, modifiers.shift),
            Event::Release { .. } => match std::mem::replace(&mut self.phase, Phase::Idle) {
                Phase::Dragging { index, base, now, .. } => self.dropped(shapes, index, base, now),
                Phase::Pressed { hit, .. } => self.click(shapes, hit),
                Phase::Idle => Edit::Nothing,
            },
            Event::Key(key) => self.key(shapes, key),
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
    fn moved(&mut self, view: &View, shapes: &[Geometry], at: Pos2, shift: bool) -> Edit<ShapeEdit> {
        let pressed = match &self.phase {
            Phase::Pressed { origin, hit } => Some((*origin, *hit)),
            Phase::Dragging { .. } => None,
            Phase::Idle => return Edit::Nothing,
        };
        let started = pressed.is_some();
        if let Some((origin, hit)) = pressed {
            if !slipped(origin, at) {
                return Edit::Nothing;
            }
            match self.start(view, shapes, origin, hit) {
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

    /// The drag a press at `origin` (screen) on `hit` starts, once the pointer moved.
    fn start(&mut self, view: &View, shapes: &[Geometry], origin: Pos2, hit: Option<Hit>) -> Option<Phase> {
        let selected = self.selected.and_then(|index| Some((index, shapes.get(index)?.clone())));
        let (index, base, drag) = match hit? {
            Hit::Handle(Grip::Edges(edges)) => {
                let (index, base) = selected?;
                (index, base, Drag::Resize(edges))
            }
            Hit::Handle(Grip::Turn) => {
                let (index, base) = selected?;
                let (rect, angle) = base.as_box()?;
                (index, base, Drag::Turn { from: bearing(rect.center(), view.to_content(origin)), angle })
            }
            Hit::Vertex { shape, index } => (shape, shapes.get(shape)?.clone(), Drag::Vertex(index)),
            Hit::Edge { edge, at } => {
                let (index, base) = selected?;
                self.vertex = Some(edge + 1);
                (index, base.with_inserted(edge, at), Drag::Vertex(edge + 1))
            }
            Hit::Shape(shape) => (shape, shapes.get(shape)?.clone(), Drag::Move),
        };
        let origin = view.to_content(origin);
        Some(Phase::Dragging { index, drag, origin, now: base.clone(), base })
    }

    /// A drag of shape `index` ended, having made `now` from `base`.
    fn dropped(&mut self, shapes: &[Geometry], index: usize, base: Geometry, now: Geometry) -> Edit<ShapeEdit> {
        // A vertex inserted on an edge is a change even if it was not moved.
        let changed = shapes.get(index).is_some_and(|stored| *stored != now) || base != now;
        if changed { Edit::Done(ShapeEdit { index, geometry: now }) } else { Edit::Nothing }
    }

    /// A click on `hit`: on the selected polygon's edge it inserts a vertex; else it picks the
    /// vertex or the shape there, or clears the selection.
    fn click(&mut self, shapes: &[Geometry], hit: Option<Hit>) -> Edit<ShapeEdit> {
        match hit {
            Some(Hit::Edge { edge, at }) => {
                let Some(index) = self.selected else { return Edit::Nothing };
                let Some(geometry) = shapes.get(index).map(|shape| shape.with_inserted(edge, at)) else {
                    return Edit::Nothing;
                };
                self.vertex = Some(edge + 1);
                Edit::Done(ShapeEdit { index, geometry })
            }
            Some(Hit::Shape(_)) => {
                self.vertex = None;
                Edit::Nothing
            }
            Some(Hit::Vertex { .. } | Hit::Handle(_)) => Edit::Nothing,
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
