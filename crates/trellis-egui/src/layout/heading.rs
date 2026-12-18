//! Page and card titles.

use egui::{RichText, Ui};

use crate::look::{Palette, SECTION_SIZE, SPACE_S, SPACE_XS, TITLE_SIZE};

/// A page title with an optional muted line below (nothing when `subtitle` is empty).
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    page_title(ui, title);
    page_subtitle(ui, subtitle);
}

/// [`page_header`] with `actions` at the right of the title's row and the space every page
/// leaves below it; what `actions` gave.
pub fn page_header_with<R>(ui: &mut Ui, title: &str, subtitle: &str, actions: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = ui
        .horizontal(|ui| {
            page_title(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions).inner
        })
        .inner;
    page_subtitle(ui, subtitle);
    ui.add_space(SPACE_S);
    inner
}

/// A page's title, in the title size.
fn page_title(ui: &mut Ui, title: &str) {
    let palette = Palette::of(ui);
    ui.add(egui::Label::new(RichText::new(title).size(TITLE_SIZE).strong().color(palette.text)).selectable(false));
}

/// The muted line under a page's title; nothing when empty.
fn page_subtitle(ui: &mut Ui, subtitle: &str) {
    if !subtitle.is_empty() {
        let palette = Palette::of(ui);
        ui.add(egui::Label::new(RichText::new(subtitle).color(palette.text_muted)).wrap().selectable(false));
    }
}

/// A card's title: the section size, strong.
pub fn card_title(ui: &mut Ui, text: impl Into<RichText>) {
    ui.add(egui::Label::new(text.into().size(SECTION_SIZE).strong()).selectable(false));
    ui.add_space(SPACE_XS);
}
