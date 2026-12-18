//! Panels whose edge is dragged to resize them, and a bare edge to drag (the
//! programs' resizable side bars, bottom panels and companions, and an outline's hand-made top
//! edge). The edge's grab room, cursor and line are the same everywhere.

use std::ops::RangeInclusive;

use egui::{Frame, Id, InnerResponse, Rect, Sense, Ui};

use crate::look::SPACE_XS;

/// Half the room a dragged edge can be grabbed in, either side of its line.
pub const EDGE_GRAB: f32 = SPACE_XS - 1.0;

/// Which edge of the space left a panel sits against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// At the left; its right edge is dragged.
    Left,
    /// At the right; its left edge is dragged.
    Right,
    /// At the top; its bottom edge is dragged.
    Top,
    /// At the bottom; its top edge is dragged.
    Bottom,
}

/// A panel against one side whose inner edge is dragged to resize it, egui keeping its size
/// between frames.
#[derive(Clone, Debug)]
pub struct Splitter {
    id: Id,
    side: Side,
    default: f32,
    range: RangeInclusive<f32>,
    frame: Option<Frame>,
}

impl Splitter {
    /// A panel at `side`, its size kept under `id`, `default` wide (or tall) at first and
    /// anywhere in `range` after.
    pub fn new(id: impl Into<Id>, side: Side, default: f32, range: RangeInclusive<f32>) -> Self {
        Self { id: id.into(), side, default, range, frame: None }
    }

    /// Draw the panel in `frame` instead of egui's panel frame.
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    /// The panel's size at first, within its range (its most when the range is empty, the
    /// room left being too small for the least).
    pub fn default_size(&self) -> f32 {
        let (least, most) = (*self.range.start(), *self.range.end());
        self.default.min(most).max(least.min(most))
    }

    /// Show the panel in `ui` with `contents`.
    pub fn show<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let default = self.default_size();
        let panel = match self.side {
            Side::Left => egui::Panel::left(self.id),
            Side::Right => egui::Panel::right(self.id),
            Side::Top => egui::Panel::top(self.id),
            Side::Bottom => egui::Panel::bottom(self.id),
        };
        let panel = panel.resizable(true).default_size(default).size_range(self.range);
        let panel = match self.frame {
            Some(frame) => panel.frame(frame),
            None => panel,
        };
        panel.show(ui, contents)
    }
}

/// The edge of `rect` at `side` made a handle to drag, under `id`: how far it was dragged
/// this frame outward (positive grows what `rect` holds).
pub fn drag_edge(ui: &Ui, id: Id, rect: Rect, side: Side) -> f32 {
    let (edge, cursor) = match side {
        Side::Left => (Rect::from_x_y_ranges(grab(rect.left()), rect.y_range()), egui::CursorIcon::ResizeHorizontal),
        Side::Right => (Rect::from_x_y_ranges(grab(rect.right()), rect.y_range()), egui::CursorIcon::ResizeHorizontal),
        Side::Top => (Rect::from_x_y_ranges(rect.x_range(), grab(rect.top())), egui::CursorIcon::ResizeVertical),
        Side::Bottom => (Rect::from_x_y_ranges(rect.x_range(), grab(rect.bottom())), egui::CursorIcon::ResizeVertical),
    };
    let handle = ui.interact(edge, id, Sense::drag()).on_hover_cursor(cursor);
    if !handle.dragged() {
        return 0.0;
    }
    let delta = handle.drag_delta();
    match side {
        Side::Left => -delta.x,
        Side::Right => delta.x,
        Side::Top => -delta.y,
        Side::Bottom => delta.y,
    }
}

/// The grab room around a line at `at`.
fn grab(at: f32) -> RangeInclusive<f32> {
    (at - EDGE_GRAB)..=(at + EDGE_GRAB)
}
