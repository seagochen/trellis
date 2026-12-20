//! Drag out a box from the press point, kept inside the content. A press starts it once the
//! pointer moves past the slop (a click makes nothing); a box too small to hand over
//! ([`big_enough`]) is a slip and makes nothing.

use egui::{Pos2, Rect};
use trellis_egui::canvas::View;

use super::gesture::{Button, big_enough};
use super::{Edit, Event, Key};
use crate::geometry::{Geometry, clamp_rect};

/// Drags out a box.
#[derive(Clone, Debug)]
pub struct RectTool {
    /// Pressed where the box starts (content units); dragging from there to where it is.
    button: Button<Pos2, (Pos2, Pos2)>,
}

impl Default for RectTool {
    fn default() -> Self {
        Self { button: Button::Up }
    }
}

impl RectTool {
    /// The box being dragged out (content units).
    pub fn drawing(&self) -> Option<Rect> {
        self.button.dragging().map(|(start, now)| Rect::from_two_pos(*start, *now))
    }

    /// Give the box up.
    pub fn cancel(&mut self) {
        self.button = Button::Up;
    }

    /// What `event` does to the box being dragged out.
    pub fn event(&mut self, view: &View, event: &Event) -> Edit<Geometry> {
        match *event {
            Event::Press { at, .. } => {
                self.button = Button::Pressed { origin: at, on: view.to_content_clamped(at) };
                Edit::Nothing
            }
            Event::Move { at, .. } => match self.button.moved(at, |_, start| Some((start, start))) {
                Some(((_, now), started)) => {
                    *now = view.to_content_clamped(at);
                    if started { Edit::Started } else { Edit::Going }
                }
                None => Edit::Nothing,
            },
            Event::Release { at, .. } => match self.button.release() {
                Button::Dragging((start, _)) => {
                    let rect = Geometry::Rect(clamp_rect(Rect::from_two_pos(start, view.to_content(at)), view.size));
                    if big_enough(view, &rect) { Edit::Done(rect) } else { Edit::Cancelled }
                }
                _ => Edit::Nothing,
            },
            Event::Key(Key::Cancel) => match self.button.release() {
                Button::Dragging(_) => Edit::Cancelled,
                _ => Edit::Nothing,
            },
            Event::Key(_) => Edit::Nothing,
        }
    }
}
