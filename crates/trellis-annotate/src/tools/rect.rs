//! Drag out a box from the press point, kept inside the content. A box smaller than
//! [`ANNOTATE_MIN_BOX`] screen points either way is a slip and makes nothing.

use egui::{Pos2, Rect};
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::ANNOTATE_MIN_BOX;

use super::{Edit, Event, Key};
use crate::geometry::{Geometry, clamp_rect};

/// Drags out a box.
#[derive(Clone, Debug, Default)]
pub struct RectTool {
    /// Where the drag started and where it is (content units).
    drag: Option<(Pos2, Pos2)>,
}

/// Whether `rect` (content units) drawn by dragging is a box and not a slip: at least
/// [`ANNOTATE_MIN_BOX`] screen points each way and some area.
pub fn big_enough(view: &View, rect: Rect) -> bool {
    let screen = view.rect_to_screen(rect);
    screen.width() >= ANNOTATE_MIN_BOX
        && screen.height() >= ANNOTATE_MIN_BOX
        && rect.width() > 0.0
        && rect.height() > 0.0
}

impl RectTool {
    /// The box being dragged out (content units).
    pub fn drawing(&self) -> Option<Rect> {
        self.drag.map(|(start, now)| Rect::from_two_pos(start, now))
    }

    /// Give the box up.
    pub fn cancel(&mut self) {
        self.drag = None;
    }

    /// What `event` does to the box being dragged out.
    pub fn event(&mut self, view: &View, event: &Event) -> Edit<Geometry> {
        match (*event, self.drag) {
            (Event::Press { at, .. }, _) => {
                let start = view.to_content_clamped(at);
                self.drag = Some((start, start));
                Edit::Started
            }
            (Event::Move { at, .. }, Some((start, _))) => {
                self.drag = Some((start, view.to_content_clamped(at)));
                Edit::Going
            }
            (Event::Release { at, .. }, Some((start, _))) => {
                self.drag = None;
                let rect = clamp_rect(Rect::from_two_pos(start, view.to_content(at)), view.size);
                if big_enough(view, rect) { Edit::Done(Geometry::Rect(rect)) } else { Edit::Cancelled }
            }
            (Event::Key(Key::Cancel), Some(_)) => {
                self.drag = None;
                Edit::Cancelled
            }
            _ => Edit::Nothing,
        }
    }
}
