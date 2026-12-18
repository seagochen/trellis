//! Paint a pixel layer: the brush writes its value, the eraser 0. A stroke follows the
//! pointer, stamped every half radius, and is one undo step: the [`Patch`] handed over when
//! the button comes up. Escape gives the stroke up, its pixels put back.

use egui::Pos2;
use trellis_egui::canvas::View;

use super::{Edit, Event, Key};
use crate::layer::{Patch, PixelLayer};

/// The brush or the eraser on a pixel layer.
#[derive(Clone, Debug)]
pub struct BrushTool {
    /// The brush's radius, content units (an image's pixels).
    pub radius: f32,
    /// The value the brush writes.
    pub value: u8,
    /// The eraser: it writes 0.
    pub erase: bool,
    /// Where the stroke last reached (content units).
    last: Option<Pos2>,
}

impl Default for BrushTool {
    /// A brush of radius 12 writing 1.
    fn default() -> Self {
        Self { radius: 12.0, value: 1, erase: false, last: None }
    }
}

impl BrushTool {
    /// Whether a stroke is going on.
    pub fn is_stroking(&self) -> bool {
        self.last.is_some()
    }

    /// Give the stroke up, its pixels put back in `layer`.
    pub fn cancel(&mut self, layer: &mut PixelLayer) {
        if self.last.take().is_some() {
            layer.cancel();
        }
    }

    /// What `event` does to `layer`.
    pub fn event(&mut self, view: &View, event: &Event, layer: &mut PixelLayer) -> Edit<Patch> {
        let value = if self.erase { 0 } else { self.value };
        match (*event, self.last) {
            (Event::Press { at, .. }, _) => {
                let point = view.to_content(at);
                layer.begin();
                layer.stamp(point, self.radius, value);
                self.last = Some(point);
                Edit::Started
            }
            (Event::Move { at, .. }, Some(last)) => {
                let point = view.to_content(at);
                layer.stroke(last, point, self.radius, value);
                self.last = Some(point);
                Edit::Going
            }
            (Event::Release { .. }, Some(_)) => {
                self.last = None;
                layer.commit().map_or(Edit::Nothing, Edit::Done)
            }
            (Event::Key(Key::Cancel), Some(_)) => {
                self.cancel(layer);
                Edit::Cancelled
            }
            _ => Edit::Nothing,
        }
    }
}
