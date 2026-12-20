//! The tools that draw and edit over a canvas, each a state machine: [`Event`]s in (a press,
//! a move, a release of the primary button on the screen, a key), an [`Edit`] out (started,
//! going on, done with its result, given up). The program holds the shapes and their undo
//! history: a tool reads them, says what an edit made, and the program stores it as one undo
//! step when it is [`Edit::Done`].
//!
//! - [`PolygonTool`]: places a polygon (or a quadrilateral) one click at a time;
//! - [`RectTool`]: drags out a box;
//! - [`SelectTool`]: selects, moves and resizes shapes, inserts and deletes vertices.
//!
//! [`read_events`] turns what egui saw over a canvas into events; a test (or a program with
//! input of its own) can make them directly.
//!
//! # When the program's shapes change under a tool
//!
//! The program may change its shapes at any time, an edit going on or not: an undo, a redo,
//! a shape removed or added. One rule holds for every tool, and for any tool added here:
//!
//! - A tool keeps no index into the program's shapes beyond the event it was given them with,
//!   unless it also keeps the shape as it was then and checks, at every event, that the
//!   program's shape at that index is still that one. If not, the edit going on is given up
//!   ([`Edit::Cancelled`]); a selection is held within the shapes there are.
//! - So an [`Edit::Done`] that names an index names it in the shapes given with the event
//!   that answered it.
//!
//! The program's part: it hands a tool its shapes as they are at every event (not a copy from
//! before the frame's first event), stores an [`Edit::Done`] before the next event, and draws
//! a drag's [`SelectTool::preview`] without storing it (a stored preview is a change, and the
//! drag is given up). It need not cancel a tool before an undo: the tool notices.
//!
//! [`PolygonTool`] and [`RectTool`] keep only points of their own and add a new shape, so the
//! program's changes never reach them; [`SelectTool`] keeps the shape it was pressed on.

mod gesture;
mod polygon;
mod rect;
mod select;
#[cfg(test)]
mod tests;

use egui::{Pos2, Response, Ui};
use trellis_egui::canvas::Canvas;
use trellis_egui::input;
use trellis_egui::look::annotate::ANNOTATE_DRAG_SLOP;

pub use polygon::{PathKind, PolygonTool};
pub use rect::RectTool;
pub use select::{SelectTool, ShapeEdit};

/// The modifier keys held with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Shift: an edge snaps to 45°, a turn to [`crate::geometry::TURN_SNAP`].
    pub shift: bool,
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

/// The modifiers of egui's.
fn modifiers_of(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers { shift: modifiers.shift }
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
/// primary press that lands on it (not while Space pans, not on a menu or popup over it), every
/// release and move, and the keys a tool answers while the canvas holds the keyboard (as
/// `trellis_egui::input::holds_keys` decides: never while a text field has it, nor under a
/// modal or an open popup).
pub fn read_events(ui: &Ui, response: &Response) -> Vec<Event> {
    let panning = Canvas::space_held(ui);
    let keys = input::holds_keys(response);
    let (held, events) = ui.input(|input| (input.modifiers, input.events.clone()));
    events
        .iter()
        .filter_map(|event| match event {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers } => {
                let modifiers = modifiers_of(*modifiers);
                match pressed {
                    true if !panning && input::press_lands(ui, response.rect, *pos) => {
                        Some(Event::Press { at: *pos, modifiers })
                    }
                    true => None,
                    false => Some(Event::Release { at: *pos, modifiers }),
                }
            }
            egui::Event::PointerMoved(pos) => Some(Event::Move { at: *pos, modifiers: modifiers_of(held) }),
            egui::Event::Key { key, pressed: true, .. } if keys => key_of(*key).map(Event::Key),
            _ => None,
        })
        .collect()
}
