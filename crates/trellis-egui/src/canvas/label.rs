//! A label drawn on a canvas's content: a class's name on a chip of
//! its colour above a shape, a region's reading order and text above its first corner. Its
//! text is the size the user chose for labels; its colour is the program's data (a class's,
//! as an annotation's shapes take theirs); its room, corner and ink come from the look.

use egui::{FontId, Painter, Pos2, Rect, Vec2};

use crate::look::{CANVAS_LABEL_PAD, Ink, RADIUS_SMALL, ink_on};

/// `text` at `size` points on a chip of `ink` as a hue ([`Ink::hue_ctx`]: a class's colour as
/// the program's data says it, `Ink::Data`; made opaque so it reads over any picture), its
/// bottom-left corner at `anchor` (screen), its text black or white, whichever reads; where
/// the chip is.
pub fn paint_label_chip(painter: &Painter, anchor: Pos2, text: &str, size: f32, ink: Ink) -> Rect {
    let fill = ink.hue_ctx(painter.ctx()).to_opaque();
    let ink = ink_on(fill);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), ink);
    let rect = Rect::from_min_size(
        anchor - Vec2::new(0.0, galley.size().y + 2.0 * CANVAS_LABEL_PAD.y),
        galley.size() + 2.0 * CANVAS_LABEL_PAD,
    );
    painter.rect_filled(rect, RADIUS_SMALL, fill);
    painter.galley(rect.min + CANVAS_LABEL_PAD, galley, ink);
    rect
}
