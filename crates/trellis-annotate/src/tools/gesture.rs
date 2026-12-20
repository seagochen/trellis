//! The two rules every tool keeps the same way: when a press becomes a drag ([`Button`]:
//! past [`ANNOTATE_DRAG_SLOP`] screen points it is a drag, and no longer a click), and when
//! what an edit made is big enough to hand over ([`big_enough`]: [`ANNOTATE_MIN_BOX`] screen
//! points each way and some area).

use egui::Pos2;
use trellis_egui::canvas::View;
use trellis_egui::look::annotate::ANNOTATE_MIN_BOX;

use super::slipped;
use crate::geometry::Geometry;

/// What the primary button is doing, for any tool: `P` is what a press landed on, `D` what a
/// drag is making.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Button<P, D> {
    /// Up.
    Up,
    /// Pressed at `origin` (screen) on `on`; not moved past the slop yet, so still a click.
    Pressed {
        /// Where, on the screen.
        origin: Pos2,
        /// What the tool found there.
        on: P,
    },
    /// Dragging.
    Dragging(D),
}

impl<P, D> Button<P, D> {
    /// Whether the button is up: no press or drag going on, so the shapes may change under
    /// a key.
    pub(crate) fn is_up(&self) -> bool {
        matches!(self, Button::Up)
    }

    /// The drag going on.
    pub(crate) fn dragging(&self) -> Option<&D> {
        match self {
            Button::Dragging(drag) => Some(drag),
            _ => None,
        }
    }

    /// The pointer moved to `at` (screen). A press it takes past the slop becomes the drag
    /// `start` makes of where it was pressed and what it was on; when `start` makes none,
    /// there is nothing to drag and the press is let go (its release is no click). The drag
    /// going on, and whether it started at this move.
    pub(crate) fn moved(&mut self, at: Pos2, start: impl FnOnce(Pos2, P) -> Option<D>) -> Option<(&mut D, bool)> {
        let mut started = false;
        if matches!(self, Button::Pressed { origin, .. } if slipped(*origin, at))
            && let Button::Pressed { origin, on } = std::mem::replace(self, Button::Up)
            && let Some(drag) = start(origin, on)
        {
            *self = Button::Dragging(drag);
            started = true;
        }
        match self {
            Button::Dragging(drag) => Some((drag, started)),
            _ => None,
        }
    }

    /// The button came up (or the edit was given up): what it was doing.
    pub(crate) fn release(&mut self) -> Button<P, D> {
        std::mem::replace(self, Button::Up)
    }
}

/// Whether `geometry`, made or edited at `view`'s zoom, is big enough to hand over: at least
/// [`ANNOTATE_MIN_BOX`] screen points each way (a turned box along its own axes) and some
/// area. A point has no size and always is. The one rule for every tool: a shape smaller is a
/// slip, and the edit is given up. Only a size that is a number is found small: a shape the
/// program gave with a NaN in it is taken as it comes.
pub(crate) fn big_enough(view: &View, geometry: &Geometry) -> bool {
    let size = match geometry {
        Geometry::Point(_) => return true,
        Geometry::Rect(rect) | Geometry::Rotated { rect, .. } => rect.size(),
        Geometry::Quad(_) | Geometry::Polygon(_) => geometry.bounds().size(),
    };
    let screen = size * view.zoom;
    let small = screen.x < ANNOTATE_MIN_BOX || screen.y < ANNOTATE_MIN_BOX || geometry.area() <= 0.0;
    !small
}
