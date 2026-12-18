//! Shapes and pixel layers drawn and edited over a Trellis canvas
//! (`trellis_egui::canvas::Canvas`), in content units (an image's pixels) mapped to the screen
//! by the canvas's `View`:
//!
//! - [`geometry`]: polygons, quadrilaterals, boxes upright and turned, points; point in
//!   polygon, the nearest point on an edge, vertices inserted, removed and moved, moving within
//!   the content, a turned box's corners and eight handles, area, simplicity, a polygon filled
//!   into pixels;
//! - [`raster`], [`mask`], [`selection`]: an 8-bit raster stamped by a round brush; binary
//!   masks cropped, cleaned (gaps closed, specks dropped, holes filled) and traced into
//!   outlines simplified by Douglas–Peucker; pixel selections made with a rect, a lasso or a
//!   brush, replacing, added to or taken from the selection;
//! - [`hit`]: what the pointer is on (a handle, a vertex, an edge, a shape), reaching as far
//!   on the screen at every zoom;
//! - [`tools`]: state machines that take pointer and key events and say what an edit made:
//!   placing a polygon point by point, dragging out a box, selecting, moving and resizing,
//!   painting and erasing a layer, selecting pixels;
//! - [`layer`]: a pixel layer shown as a texture uploaded only where it changed, and the undo
//!   step of a stroke ([`layer::Patch`]), swapped back and forth;
//! - [`paint`]: shapes and the tools' marks drawn in the look.
//!
//! The geometry, raster, mask and selection modules only use egui's value types (`Pos2`,
//! `Rect`, `Vec2`): nothing there draws or reads input.
//!
//! The program holds the shapes, the layers and the undo history: a tool hands over what an
//! edit made ([`tools::Edit::Done`]) and the program stores it as one step. Sizes, widths and
//! the marks' colours are the look's (`trellis_egui::look::annotate`); a shape's colour, and a
//! layer value's, is the program's data, given as a [`ClassColour`] ([`colour`] says why).

pub mod colour;
pub mod geometry;
pub mod hit;
pub mod layer;
pub mod mask;
pub mod paint;
pub mod raster;
pub mod selection;
pub mod tools;

#[cfg(test)]
mod tests;

pub use colour::{ClassColour, ValueColours};
pub use geometry::Geometry;
pub use layer::{Patch, PixelLayer};
pub use raster::{PixelRect, Raster};
