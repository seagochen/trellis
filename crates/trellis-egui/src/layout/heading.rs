//! Page and card titles.

use egui::{InnerResponse, Response, RichText, Ui};

use crate::look::{Palette, SECTION_SIZE, SPACE_S, SPACE_XS, TITLE_SIZE};

/// A page title with an optional muted line below (nothing when `subtitle` is empty). The
/// response is the title's and the line's together.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) -> Response {
    let title = page_title(ui, title);
    with_subtitle(ui, title, subtitle)
}

/// [`page_header`] with `actions` at the right of the title's row and the space every page
/// leaves below it; what `actions` gave, with the response of the title's row and the line.
pub fn page_header_with<R>(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    actions: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let row = ui.horizontal(|ui| {
        page_title(ui, title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions).inner
    });
    let response = with_subtitle(ui, row.response, subtitle);
    ui.add_space(SPACE_S);
    InnerResponse::new(row.inner, response)
}

/// A page's title, in the title size.
fn page_title(ui: &mut Ui, title: &str) -> Response {
    let palette = Palette::of(ui);
    ui.add(egui::Label::new(RichText::new(title).size(TITLE_SIZE).strong().color(palette.text)).selectable(false))
}

/// `above` and the muted line under a page's title, drawn here; `above` alone when the line
/// is empty.
fn with_subtitle(ui: &mut Ui, above: Response, subtitle: &str) -> Response {
    if subtitle.is_empty() {
        return above;
    }
    let palette = Palette::of(ui);
    above | ui.add(egui::Label::new(RichText::new(subtitle).color(palette.text_muted)).wrap().selectable(false))
}

/// A card's title: the section size, strong. The response is the title's.
pub fn card_title(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    let response = ui.add(egui::Label::new(text.into().size(SECTION_SIZE).strong()).selectable(false));
    ui.add_space(SPACE_XS);
    response
}
