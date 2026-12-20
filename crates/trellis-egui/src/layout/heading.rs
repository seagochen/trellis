//! Page and card titles.

use egui::{
    Align, FontSelection, InnerResponse, Layout, Rect, Response, RichText, Sense, TextWrapMode, Ui, UiBuilder, Vec2,
    WidgetText,
};

use crate::look::{Palette, SECTION_SIZE, SPACE_XS, TITLE_SIZE};

/// A page title with an optional muted line below, and `actions` at the right of the title's
/// row (`|_| {}` for none); what `actions` gave, with the response of the title's row and the
/// line together. The row is as tall as the taller of the title and the actions, the title
/// centred on it and wrapped within the room the actions leave.
pub fn page_header<R>(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    actions: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let area = ui.available_rect_before_wrap();
    // The actions first, at the top right, so the title knows the room and height they take:
    // centred on a control's height, as a row of controls is.
    let band = Rect::from_min_size(area.min, Vec2::new(area.width(), ui.spacing().interact_size.y));
    let mut tools = ui.new_child(UiBuilder::new().max_rect(band).layout(Layout::right_to_left(Align::Center)));
    let inner = actions(&mut tools);
    let tools = tools.min_rect();
    let right = if tools.width() > 0.0 { tools.left() - ui.spacing().item_spacing.x } else { area.right() };
    let text = RichText::new(title).size(TITLE_SIZE).strong().color(Palette::of(ui).text);
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Wrap),
        (right - area.left()).max(0.0),
        FontSelection::Default,
    );
    let height = galley.size().y.max(tools.bottom() - area.top());
    let galley_width = galley.size().x;
    let at = area.left_top() + Vec2::new(0.0, (height - galley.size().y) / 2.0);
    let mut place = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, galley.size())));
    let title = place.add(egui::Label::new(galley).selectable(false));
    // Only as wide as what it holds, so a heading alone does not widen a shrinking parent.
    let width = if tools.width() > 0.0 { tools.right() - area.left() } else { galley_width };
    let (_, row) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let response = with_subtitle(ui, title | row, subtitle);
    InnerResponse::new(inner, response)
}

/// `above` and the muted line under a page's title, drawn here; `above` alone without one.
fn with_subtitle(ui: &mut Ui, above: Response, subtitle: Option<&str>) -> Response {
    let Some(subtitle) = subtitle else { return above };
    let palette = Palette::of(ui);
    above | ui.add(egui::Label::new(RichText::new(subtitle).color(palette.text_muted)).wrap().selectable(false))
}

/// A card's title: the section size, strong. The response is the title's.
pub fn card_title(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    let response = ui.add(egui::Label::new(text.into().size(SECTION_SIZE).strong()).selectable(false));
    ui.add_space(SPACE_XS);
    response
}
