//! The shortcut sheet: what works where the user is, opened from a keyboard
//! button in a view bar or from a command, the keys as caps.

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Align, FontId, Layout, Response, RichText, Ui, Vec2};

use super::text::chord_caps;
use super::{Group, Words, keys_text};
use crate::controls::{secondary_button, tag_frame};
use crate::dialog::{Dialog, DialogKind};
use crate::look::{CHIP_PAD_X, CHIP_PAD_Y, CODE_SIZE, Fill, Palette, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS};
use crate::text::note;

/// The shortcut sheet is open.
static SHEET: AtomicBool = AtomicBool::new(false);

/// Open the shortcut sheet, or close it. There is one sheet in the whole process, not one
/// per egui `Context`: a process serves one program and its one window.
pub fn set_sheet_open(open: bool) {
    SHEET.store(open, Ordering::Relaxed);
}

/// Whether the shortcut sheet is open ([`set_sheet_open`]).
pub fn sheet_open() -> bool {
    SHEET.load(Ordering::Relaxed)
}

/// `keys` (as [`keys_text`] writes them) as key caps: a key per cap, `+` between the keys
/// pressed together, `/` between alternatives, on one line.
///
/// The caps take the room they need, as tall as a key rather than a control, and sit centred
/// on the line they are put in, at its start or (right to left) at its end. The response is
/// the whole line's.
pub fn keycaps(ui: &mut Ui, keys: &str) -> Response {
    let palette = Palette::of(ui);
    let edge = palette.line(palette.border_strong);
    let pieces = cap_pieces(keys);
    let key_font = FontId::monospace(CODE_SIZE);
    let join_font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.fonts_mut(|fonts| {
        let widths = pieces.iter().map(|piece| match piece {
            CapPiece::Key(key) => text_width(fonts, key, &key_font) + CHIP_PAD_X + 2.0 * edge.width,
            CapPiece::Join(join) => text_width(fonts, join, &join_font),
        });
        widths.sum::<f32>() + SPACE_XS * pieces.len().saturating_sub(1) as f32
    });
    let height = ui.fonts_mut(|fonts| fonts.row_height(&key_font)) + CHIP_PAD_Y + 2.0 * edge.width;
    // Not `ui.horizontal`: its line is a control tall, and the centred caps would fill it.
    ui.allocate_ui_with_layout(Vec2::new(width, height), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_XS;
        for piece in &pieces {
            match piece {
                CapPiece::Key(key) => {
                    tag_frame(ui, Fill::Muted)
                        .stroke(edge)
                        .show(ui, |ui| ui.label(RichText::new(*key).font(key_font.clone()).color(palette.text)));
                }
                CapPiece::Join(join) => {
                    ui.label(RichText::new(*join).color(palette.text_muted));
                }
            }
        }
    })
    .response
}

/// A part of a line of key caps, in the order shown.
enum CapPiece<'a> {
    /// A key, in a cap.
    Key(&'a str),
    /// `+` between keys pressed together, `/` between alternatives.
    Join(&'static str),
}

/// `keys` split into caps and what joins them ([`keycaps`]).
fn cap_pieces(keys: &str) -> Vec<CapPiece<'_>> {
    let mut pieces = Vec::new();
    for (place, alternative) in keys.split(" / ").enumerate() {
        if place > 0 {
            pieces.push(CapPiece::Join("/"));
        }
        for (part, key) in chord_caps(alternative).into_iter().enumerate() {
            if part > 0 {
                pieces.push(CapPiece::Join("+"));
            }
            pieces.push(CapPiece::Key(key));
        }
    }
    pieces
}

/// How wide `text` is on one line in `font`.
fn text_width(fonts: &mut egui::epaint::FontsView<'_>, text: &str, font: &FontId) -> f32 {
    fonts.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER).size().x
}

/// The shortcut sheet, while open: `hint` (the program's: where keys are changed) over the
/// shortcuts of `groups` in the order given, a row each, the keys as caps; closed with its
/// button, Enter or Esc. `words` say the program's message ids.
pub fn sheet_ui(ctx: &egui::Context, groups: &[&Group], hint: &str, words: Words) {
    if !sheet_open() {
        return;
    }
    let mut open = true;
    let trellis = crate::words();
    let modal = Dialog::new(egui::Id::new("trellis-shortcut-sheet"), trellis.text("trellis-shortcuts"))
        .kind(DialogKind::Explanation)
        .show(ctx, |dialog| {
            dialog.body(|ui| {
                note(ui, hint);
                for group in groups {
                    ui.add_space(SPACE_M);
                    ui.label(RichText::new(words(group.title)).strong());
                    ui.add_space(SPACE_S);
                    let grid = egui::Grid::new(("trellis-shortcut-sheet", group.title)).num_columns(2);
                    grid.spacing([SPACE_XL, SPACE_S]).show(ui, |ui| {
                        for shortcut in group.shortcuts {
                            keycaps(ui, &keys_text(shortcut, words));
                            ui.label(words(shortcut.action));
                            ui.end_row();
                        }
                    });
                }
            });
            dialog.footer(|ui, enter| {
                if secondary_button(ui, trellis.text("trellis-close")).clicked() || enter {
                    open = false;
                }
            });
        });
    if !open || modal.cancelled {
        set_sheet_open(false);
    }
}
