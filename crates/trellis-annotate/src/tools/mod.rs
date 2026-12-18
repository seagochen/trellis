//! The tools that draw and edit over a canvas, each a state machine: [`Event`]s in (a press,
//! a move, a release of the primary button on the screen, a key), an [`Edit`] out (started,
//! going on, done with its result, given up). The program holds the shapes, the layers and
//! their undo history: a tool reads them, says what an edit made, and the program stores it
//! as one undo step when it is [`Edit::Done`].
//!
//! - [`PolygonTool`]: places a polygon (or a quadrilateral) one click at a time;
//! - [`RectTool`]: drags out a box;
//! - [`SelectTool`]: selects, moves and resizes shapes, inserts and deletes vertices;
//! - [`BrushTool`]: paints a pixel layer, or erases it;
//! - [`MarqueeTool`]: selects pixels with a rect, a lasso or a brush.
//!
//! [`read_events`] turns what egui saw over a canvas into events; a test (or a program with
//! input of its own) can make them directly.

mod brush;
mod marquee;
mod polygon;
mod rect;
mod select;
#[cfg(test)]
mod tests;

use egui::{Pos2, Response, Ui};
use trellis_egui::canvas::{Canvas, View};
use trellis_egui::look::annotate::ANNOTATE_DRAG_SLOP;

pub use brush::BrushTool;
pub use marquee::{MarqueeMode, MarqueeTool};
pub use polygon::{PathKind, PolygonTool};
pub use rect::RectTool;
pub use select::{SelectTool, ShapeEdit};

/// The modifier keys held with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Shift: an edge snaps to 45°, a turn to [`crate::geometry::TURN_SNAP`], a selection adds.
    pub shift: bool,
    /// Alt (Option): a selection takes away.
    pub alt: bool,
}

/// A key a tool answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Enter: close the polygon being placed.
    Close,
    /// Backspace: take back the picked point, else the last one placed.
    Back,
    /// Delete: remove the picked vertex.
    Delete,
    /// Escape: give up what is going on.
    Cancel,
}

/// What the pointer or the keyboard did over the canvas. Positions are on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The primary button went down at `at`.
    Press {
        /// Where, on the screen.
        at: Pos2,
        /// The modifiers held.
        modifiers: Modifiers,
    },
    /// The pointer moved to `at`, the button down or not.
    Move {
        /// Where, on the screen.
        at: Pos2,
        /// The modifiers held.
        modifiers: Modifiers,
    },
    /// The primary button came up at `at`.
    Release {
        /// Where, on the screen.
        at: Pos2,
        /// The modifiers held.
        modifiers: Modifiers,
    },
    /// A key was pressed.
    Key(Key),
}

/// What an event did to the edit a tool is making.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit<T> {
    /// Nothing that changes data.
    Nothing,
    /// An edit began (the first point placed, a drag started): the tool shows it until it is
    /// done or given up.
    Started,
    /// The edit going on changed; what it would make is the tool's to show.
    Going,
    /// The edit is done: `T` is what it made, for the program to store as one undo step.
    Done(T),
    /// The edit was given up: nothing changed.
    Cancelled,
}

impl<T> Edit<T> {
    /// What it made, when it is done.
    pub fn done(self) -> Option<T> {
        match self {
            Edit::Done(made) => Some(made),
            _ => None,
        }
    }

    /// Whether an edit is still going on after it (started or going).
    pub fn is_going(&self) -> bool {
        matches!(self, Edit::Started | Edit::Going)
    }
}

/// Whether the pointer moved far enough from where it was pressed (`origin`, screen) to be a
/// drag, not a click.
pub(crate) fn slipped(origin: Pos2, at: Pos2) -> bool {
    origin.distance(at) > ANNOTATE_DRAG_SLOP
}

/// A screen point in content units, held inside the content.
pub(crate) fn content(view: &View, at: Pos2) -> Pos2 {
    view.clamp(view.to_content(at))
}

/// The modifiers of egui's.
fn modifiers_of(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers { shift: modifiers.shift, alt: modifiers.alt }
}

/// The key a tool answers for egui's `key`.
fn key_of(key: egui::Key) -> Option<Key> {
    match key {
        egui::Key::Enter => Some(Key::Close),
        egui::Key::Backspace => Some(Key::Back),
        egui::Key::Delete => Some(Key::Delete),
        egui::Key::Escape => Some(Key::Cancel),
        _ => None,
    }
}

/// What egui saw this frame over the canvas `response` (from [`Canvas::show`]), as events: a
/// primary press inside it (not while Space pans), every release and move, and the keys a tool
/// answers while the pointer is over it or it has focus.
pub fn read_events(ui: &Ui, response: &Response) -> Vec<Event> {
    let panning = Canvas::space_held(ui);
    let keys = response.hovered() || response.contains_pointer() || response.has_focus();
    let held = ui.input(|input| input.modifiers);
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers } => {
                    let modifiers = modifiers_of(*modifiers);
                    match pressed {
                        true if !panning && response.rect.contains(*pos) => Some(Event::Press { at: *pos, modifiers }),
                        true => None,
                        false => Some(Event::Release { at: *pos, modifiers }),
                    }
                }
                egui::Event::PointerMoved(pos) => Some(Event::Move { at: *pos, modifiers: modifiers_of(held) }),
                egui::Event::Key { key, pressed: true, .. } if keys => key_of(*key).map(Event::Key),
                _ => None,
            })
            .collect()
    })
}
