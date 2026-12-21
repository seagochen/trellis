//! The sizes and colours of shapes drawn and edited over a canvas (trellis-annotate): outline
//! widths, vertex dots and rings, box handles, how far the pointer reaches to grab them
//! (screen points, whatever the zoom), and the marks' colours.
//!
//! The marks a tool draws (handles, rings) are light with a dark casing, so they read on any
//! picture in every theme; high contrast widens the outlines and casings ([`AnnotateColours::line_width`],
//! [`AnnotateColours::casing_width`]) and asks for shaped vertices
//! ([`AnnotateColours::high_contrast`]). What a shape's outline is
//! coloured with is not here: a shape's colour is data (a class a program defines), given by
//! the program.

use egui::Color32;

use super::Palette;

/// A shape's outline width.
pub const ANNOTATE_LINE_WIDTH: f32 = 2.0;
/// A shape's outline width under high contrast.
pub const ANNOTATE_LINE_WIDTH_HIGH: f32 = 3.0;
/// The width a selected or hovered shape's outline is wider by.
pub const ANNOTATE_EMPHASIS_WIDTH: f32 = 1.0;
/// The width of the dark casing around a mark, each side.
pub const ANNOTATE_CASING_WIDTH: f32 = 1.0;
/// The casing's width under high contrast.
pub const ANNOTATE_CASING_WIDTH_HIGH: f32 = 2.0;
/// A vertex dot's radius.
pub const ANNOTATE_VERTEX: f32 = 3.5;
/// The selected shape's vertex dot radius.
pub const ANNOTATE_VERTEX_PICKED: f32 = 4.5;
/// The ring round a picked vertex: its radius.
pub const ANNOTATE_RING: f32 = 6.5;
/// The ring's width.
pub const ANNOTATE_RING_WIDTH: f32 = 2.0;
/// The side of a box's resize handle.
pub const ANNOTATE_HANDLE: f32 = 8.0;
/// How near a vertex, a point or an edge the pointer must be to grab it (and a polygon's
/// first point to close it).
pub const ANNOTATE_GRAB: f32 = 8.0;
/// How near a handle the pointer must be to grab it: the handle drawn, and more around it.
pub const ANNOTATE_HANDLE_REACH: f32 = 9.0;
/// How near a turned box's corner the pointer must be to turn it.
pub const ANNOTATE_TURN_REACH: f32 = 12.0;
/// How far the pointer may move between press and release and still be a click.
pub const ANNOTATE_DRAG_SLOP: f32 = 3.0;
/// The least size each way of a box drawn by dragging: smaller is a slip.
pub const ANNOTATE_MIN_BOX: f32 = 3.0;
/// How opaque a shape's fill is.
pub const ANNOTATE_FILL_OPACITY: f32 = 0.08;
/// How opaque the selected or hovered shape's fill is.
pub const ANNOTATE_FILL_STRONG_OPACITY: f32 = 0.18;

/// The colours and widths the marks of a theme take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnnotateColours {
    /// Handles, vertex rings: light.
    pub mark: Color32,
    /// The casing round every mark, and a vertex's edge: dark.
    pub casing: Color32,
    /// A shape's outline width: [`ANNOTATE_LINE_WIDTH`], or [`ANNOTATE_LINE_WIDTH_HIGH`] under
    /// high contrast.
    pub line_width: f32,
    /// A mark's casing width: [`ANNOTATE_CASING_WIDTH`], or [`ANNOTATE_CASING_WIDTH_HIGH`] under
    /// high contrast.
    pub casing_width: f32,
    /// High contrast: vertices drawn as squares (the picked one as a diamond) so they are told
    /// apart by shape as well.
    pub high_contrast: bool,
}

impl Palette {
    /// This theme's annotation marks: the same light-on-dark marks in every theme (they sit
    /// on a picture, not on the page), high contrast wider and shaped.
    pub fn annotate(&self) -> AnnotateColours {
        AnnotateColours {
            mark: Color32::WHITE,
            casing: Color32::BLACK,
            line_width: self.by_contrast(ANNOTATE_LINE_WIDTH, ANNOTATE_LINE_WIDTH_HIGH),
            casing_width: self.by_contrast(ANNOTATE_CASING_WIDTH, ANNOTATE_CASING_WIDTH_HIGH),
            high_contrast: self.is_high_contrast(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{HIGH_CONTRAST_DARK, LIGHT, contrast_ratio};
    use super::*;

    #[test]
    fn marks_read_against_their_casing_and_high_contrast_is_wider() {
        let standard = LIGHT.annotate();
        assert!(contrast_ratio(standard.mark, standard.casing) >= 7.0);
        assert_eq!(
            (standard.line_width, standard.casing_width, standard.high_contrast),
            (ANNOTATE_LINE_WIDTH, ANNOTATE_CASING_WIDTH, false)
        );
        let high = HIGH_CONTRAST_DARK.annotate();
        assert_eq!(
            (high.line_width, high.casing_width, high.high_contrast),
            (ANNOTATE_LINE_WIDTH_HIGH, ANNOTATE_CASING_WIDTH_HIGH, true)
        );
        assert!(high.line_width > standard.line_width && high.casing_width > standard.casing_width);
        const { assert!(ANNOTATE_HANDLE_REACH >= ANNOTATE_HANDLE && ANNOTATE_TURN_REACH > ANNOTATE_HANDLE_REACH) };
    }
}
