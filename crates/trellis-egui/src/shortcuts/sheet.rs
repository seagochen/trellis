//! The shortcut sheet: what works where the user is, opened from a keyboard
//! button in a view bar or from a command, the keys as caps.

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{RichText, Ui};

use super::{Group, Words, keys_text};
use crate::controls::{secondary_button, tag_frame};
use crate::dialog::{Dialog, DialogKind};
use crate::look::{CODE_SIZE, Fill, Palette, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS};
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
pub fn keycaps(ui: &mut Ui, keys: &str) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_XS;
        for (place, alternative) in keys.split(" / ").enumerate() {
            if place > 0 {
                ui.label(RichText::new("/").color(palette.text_muted));
            }
            for (part, key) in alternative.split('+').map(str::trim).filter(|key| !key.is_empty()).enumerate() {
                if part > 0 {
                    ui.label(RichText::new("+").color(palette.text_muted));
                }
                tag_frame(ui, Fill::Muted)
                    .stroke(palette.line(palette.border_strong))
                    .show(ui, |ui| ui.label(RichText::new(key).monospace().size(CODE_SIZE).color(palette.text)));
            }
        }
    });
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
