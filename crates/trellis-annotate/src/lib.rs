//! Shapes drawn and edited over a Trellis canvas (`trellis_egui::canvas::Canvas`), in content
//! units (an image's pixels) mapped to the screen by the canvas's `View`:
//!
//! - [`geometry`]: polygons, quadrilaterals, boxes upright and turned, points; point in
//!   polygon, the nearest point on an edge, vertices inserted, removed and moved, moving within
//!   the content, a turned box's corners and eight handles, area, simplicity, a polygon filled
//!   into pixels;
//! - [`hit`]: what the pointer is on (a handle, a vertex, an edge, a shape), reaching as far
//!   on the screen at every zoom;
//! - [`tools`]: state machines that take pointer and key events and say what an edit made:
//!   placing a polygon point by point, dragging out a box, selecting, moving and resizing;
//! - [`paint`]: shapes and the tools' marks drawn in the look.
//!
//! The geometry module only uses egui's value types (`Pos2`, `Rect`, `Vec2`): nothing there
//! draws or reads input.
//!
//! The program holds the shapes and the undo history: a tool hands over what an edit made
//! ([`tools::Edit::Done`]) and the program stores it as one step. Sizes, widths and the marks'
//! colours are the look's (`trellis_egui::look::annotate`); a shape's colour is the program's
//! data, given as a `trellis_egui::look::Ink` (`Ink::Data` with the class's
//! `trellis_egui::look::chart::ClassColour`).
//!
//! Pixel editing (masks, brushes, pixel selections) is not here: a program that needs it
//! holds its own pixels and builds on `trellis_egui::canvas` (where the content is, what the
//! pointer does over it) and `trellis_egui::texture` (the pixels uploaded whole or where they
//! changed); those modules' documents show how.

pub mod geometry;
pub mod hit;
pub mod paint;
pub mod tools;

#[cfg(test)]
mod tests;

pub use geometry::Geometry;
