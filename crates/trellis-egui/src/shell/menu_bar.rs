//! A menu bar in the title bar: the menus' names, each opening its entries below it. The entries are the
//! program's, drawn with [`crate::nav::MenuItem`] and its kin; once one menu is open, moving
//! the pointer onto another name opens that one instead, as a desktop menu bar does.

use egui::{Id, InnerResponse, Popup, Response, Sense, Ui};

use crate::look::shell::MENU_BAR_MENU_WIDTH;
use crate::look::{BODY_SIZE, CONTROL_HEIGHT, DisabledStyle, Palette, RADIUS_SMALL, ROW_HEIGHT, SPACE_S, VEIL_BAR};
use crate::nav::{name_line, paint_line};

/// Where the menu bar's open menu is kept between frames, for moving to another name.
fn open_key() -> Id {
    Id::new("trellis-menu-bar-open")
}

/// A menu's name in a menu bar (`File`, `Edit`): muted at rest, filled under the pointer and
/// while its menu is open. [`menu`] opens its entries; this is the name alone. Disabled where
/// the look has a [`DisabledStyle`], drawn in it with a dashed frame, its name italic.
pub fn menu_bar_item(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let galley = name_line(ui, text, BODY_SIZE);
    let height = ui.available_height().clamp(ROW_HEIGHT, CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x + 2.0 * SPACE_S, height), Sense::click());
    let lit = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response)) || response.hovered();
    if lit {
        ui.painter().rect_filled(rect, RADIUS_SMALL, palette.veil(VEIL_BAR));
    }
    let ink = match disabled {
        Some(style) => {
            style.paint_outline(ui.painter(), rect, f32::from(RADIUS_SMALL));
            style.text
        }
        None if lit => palette.text,
        None => palette.text_muted,
    };
    paint_line(ui, galley, rect.left() + SPACE_S, rect, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}

/// A menu of the menu bar: its name, and while open its entries drawn by `items` in a menu at
/// least [`MENU_BAR_MENU_WIDTH`] wide, closed by a choice or a click outside it
/// ([`crate::nav::MENU_CLOSE`]). What `items` gave while open, with the name's response (its
/// menu's popup id is `egui::Popup::default_response_id` of it, for opening it from
/// elsewhere).
pub fn menu<R>(ui: &mut Ui, name: &str, items: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
    let response = menu_bar_item(ui, name);
    let ctx = ui.ctx().clone();
    let popup = Popup::default_response_id(&response);
    let other = ctx.data(|data| data.get_temp::<Id>(open_key()));
    if response.hovered() && other.is_some_and(|other| other != popup && Popup::is_id_open(&ctx, other)) {
        Popup::open_id(&ctx, popup);
    }
    let inner = crate::nav::menu_popup(&response)
        .show(|ui| {
            ui.set_min_width(MENU_BAR_MENU_WIDTH);
            items(ui)
        })
        .map(|shown| shown.inner);
    if Popup::is_id_open(&ctx, popup) {
        ctx.data_mut(|data| data.insert_temp(open_key(), popup));
    }
    InnerResponse::new(inner, response)
}
