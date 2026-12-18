//! Select pixels: a rect, a lasso or a brush makes a region that replaces the selection, is
//! added to it (Shift at the press) or taken from it (Alt). A click with the rect (no area)
//! clears a plain selection. Selecting changes no data: there is no undo step, and it works
//! on a read-only picture too.

use egui::{Pos2, Rect};
use trellis_egui::canvas::View;

use super::{Edit, Event, Key};
use crate::layer::PixelLayer;
use crate::raster::Raster;
use crate::selection::{self, Combine};

/// How the marquee picks pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarqueeMode {
    /// The pixels whose centres a dragged rect holds.
    #[default]
    Rect,
    /// The pixels whose centres a drawn outline holds.
    Lasso,
    /// The pixels a round brush reaches.
    Brush,
}

/// A gesture going on: how it combines and the points so far (content units; a rect's are its
/// two corners).
#[derive(Clone, Debug)]
struct Gesture {
    combine: Combine,
    points: Vec<Pos2>,
    /// The brush's strokes since the press.
    painted: Option<Raster>,
}

/// Selects pixels of a layer.
#[derive(Clone, Debug)]
pub struct MarqueeTool {
    /// How it picks pixels.
    pub mode: MarqueeMode,
    /// The brush's radius, content units.
    pub radius: f32,
    gesture: Option<Gesture>,
}

impl Default for MarqueeTool {
    /// A rect; a brush of radius 16.
    fn default() -> Self {
        Self { mode: MarqueeMode::Rect, radius: 16.0, gesture: None }
    }
}

impl MarqueeTool {
    /// The outline being drawn (content units): a rect's two corners, a lasso's points.
    pub fn outline(&self) -> Option<&[Pos2]> {
        self.gesture.as_ref().filter(|_| self.mode != MarqueeMode::Brush).map(|gesture| gesture.points.as_slice())
    }

    /// The brush's strokes since the press, to show before they join the selection.
    pub fn painted(&self) -> Option<&Raster> {
        self.gesture.as_ref().and_then(|gesture| gesture.painted.as_ref())
    }

    /// How the gesture going on combines.
    pub fn combine(&self) -> Option<Combine> {
        self.gesture.as_ref().map(|gesture| gesture.combine)
    }

    /// Give the gesture up.
    pub fn cancel(&mut self) {
        self.gesture = None;
    }

    /// What `event` does to `selection` (a layer of 0 and 1 the size of the picture).
    pub fn event(&mut self, view: &View, event: &Event, selection: &mut PixelLayer) -> Edit<Combine> {
        match *event {
            Event::Press { at, modifiers } => {
                let point = view.to_content(at);
                let (width, height) = (selection.raster().width(), selection.raster().height());
                let painted = (self.mode == MarqueeMode::Brush).then(|| Raster::new(width, height, 0));
                self.gesture =
                    Some(Gesture { combine: Combine::of(modifiers.shift, modifiers.alt), points: Vec::new(), painted });
                self.extend(point);
                Edit::Started
            }
            Event::Move { at, .. } if self.gesture.is_some() => {
                self.extend(view.to_content(at));
                Edit::Going
            }
            Event::Release { .. } => match self.gesture.take() {
                Some(gesture) => self.finish(gesture, selection),
                None => Edit::Nothing,
            },
            Event::Key(Key::Cancel) if self.gesture.is_some() => {
                self.gesture = None;
                Edit::Cancelled
            }
            _ => Edit::Nothing,
        }
    }

    /// The gesture reaches `point` (content units).
    fn extend(&mut self, point: Pos2) {
        let (mode, radius) = (self.mode, self.radius);
        let Some(gesture) = &mut self.gesture else { return };
        match mode {
            MarqueeMode::Rect => {
                let first = gesture.points.first().copied().unwrap_or(point);
                gesture.points = vec![first, point];
            }
            MarqueeMode::Lasso => {
                if gesture.points.last().is_none_or(|last| last.distance(point) >= 1.0) {
                    gesture.points.push(point);
                }
            }
            MarqueeMode::Brush => {
                let from = gesture.points.last().copied().unwrap_or(point);
                if let Some(painted) = &mut gesture.painted {
                    painted.stroke(from, point, radius, &mut |pixel| *pixel = 1);
                }
                gesture.points.push(point);
            }
        }
    }

    /// The gesture is done: its region put into `selection`.
    fn finish(&self, gesture: Gesture, selection: &mut PixelLayer) -> Edit<Combine> {
        let (width, height) = (selection.raster().width(), selection.raster().height());
        let region = match self.mode {
            MarqueeMode::Rect => match gesture.points.as_slice() {
                [a, b] if (*a - *b).abs().min_elem() >= 1.0 => {
                    Some(selection::rect(width, height, Rect::from_two_pos(*a, *b)))
                }
                _ => None,
            },
            MarqueeMode::Lasso => Some(selection::polygon(width, height, &gesture.points)),
            MarqueeMode::Brush => gesture.painted,
        };
        match region {
            Some(region) => {
                selection::combine(selection.raster_mut(), &region, gesture.combine);
            }
            // A click with the rect: a plain one clears.
            None if gesture.combine == Combine::Replace => selection::fill(selection.raster_mut(), 0),
            None => {}
        }
        Edit::Done(gesture.combine)
    }
}
