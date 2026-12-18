//! Text: notes wrapped so no line starts with punctuation, names cut to fit, sizes, and
//! labels laid out for English: each language's full text where it fits, its `.short`
//! where only that fits, English where neither does.

use egui::{Grid, RichText, Sense, StrokeKind, Ui, Vec2};
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Palette};
use trellis::egui::text;
use trellis::i18n;

use super::{caption, group};
use crate::words::{FITTED, catalog};

/// A note in Chinese whose punctuation would start lines if wrapped naively.
const NOTE: &str =
    "标注完成后，请检查每一张图片：类别是否正确；边框是否贴合物体！如有疑问（尤其是遮挡的情况），请在备注里说明。";

/// Draw the page.
pub fn show(ui: &mut Ui) {
    group(ui, "Notes", |ui| {
        caption(ui, "text::note in a narrow column: no line starts with ，；：！？）.");
        layout::narrow(ui, 300.0, |ui| text::note(ui, NOTE));
    });
    group(ui, "Names and sizes", |ui| {
        Grid::new("gallery-names").num_columns(2).spacing(Vec2::new(tokens::SPACE_L, tokens::SPACE_XS)).show(
            ui,
            |ui| {
                let name = "annotations_export_2026-12-18_final_v3.json";
                for (call, shown) in [
                    ("middle_cut(name, 12)", text::middle_cut(name, 12)),
                    ("abbreviated(\"publication_recovery.rs\")", text::abbreviated("publication_recovery.rs")),
                    ("size_text(1 536)", text::size_text(1_536)),
                    ("size_text(734 003 200)", text::size_text(734_003_200)),
                ] {
                    ui.label(RichText::new(call).monospace());
                    ui.label(shown);
                    ui.end_row();
                }
            },
        );
    });
    group(ui, "Labels fitted to English's room", fitted);
}

/// The fitted labels in the language shown, then every language's choice side by side.
fn fitted(ui: &mut Ui) {
    let words = catalog();
    let palette = Palette::of(ui);
    caption(ui, &format!("In the language shown ({}), hover a shortened label for its full text:", i18n::language()));
    ui.horizontal(|ui| {
        for id in FITTED {
            text::fitted_label(ui, words, id, &[]);
            ui.add_space(tokens::SPACE_L);
        }
    });
    ui.add_space(tokens::SPACE_S);
    caption(
        ui,
        "In every language: the box is as wide as English; the label shown is the full text, .short or English.",
    );
    let font = egui::TextStyle::Body.resolve(ui.style());
    Grid::new("gallery-fitted").num_columns(1 + FITTED.len()).spacing(Vec2::splat(tokens::SPACE_S)).show(ui, |ui| {
        ui.label(RichText::new("language").small().color(palette.text_muted));
        for id in FITTED {
            ui.label(RichText::new(*id).small().color(palette.text_muted));
        }
        ui.end_row();
        for (code, name) in i18n::languages() {
            ui.label(format!("{name} ({code})"));
            i18n::set_thread_language(Some(code));
            for id in FITTED {
                let fitted = text::fit(ui, words, id, &[], &font);
                let english = words.text_in("en", id, &[]).unwrap_or_default();
                let tier = if !fitted.shortened() {
                    "full"
                } else if fitted.shown == english {
                    "English"
                } else {
                    ".short"
                };
                fitted_cell(ui, &fitted.shown, text::width(ui, &english, &font), tier, &palette);
            }
            i18n::set_thread_language(None);
            ui.end_row();
        }
    });
}

/// `shown` in a box `room` wide (English's width), with which of the three it is.
fn fitted_cell(ui: &mut Ui, shown: &str, room: f32, tier: &str, palette: &Palette) {
    ui.horizontal(|ui| {
        let height = ui.text_style_height(&egui::TextStyle::Body);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(room, height), Sense::hover());
        ui.painter().rect_stroke(
            rect.expand(tokens::SPACE_XXS),
            tokens::RADIUS_SMALL,
            palette.line(palette.border),
            StrokeKind::Outside,
        );
        let font = egui::TextStyle::Body.resolve(ui.style());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, shown, font, palette.text);
        let ink = if tier == "full" { palette.text_muted } else { palette.accent_ink };
        ui.label(RichText::new(tier).small().color(ink));
    });
}
