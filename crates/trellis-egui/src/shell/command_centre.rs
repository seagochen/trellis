//! The command centre in the middle of a title bar: a box with a
//! search icon and a short text (the folder shown). What a click opens is the program's; the
//! bar places the box ([`super::title_bar::Slot::Centre`]).

use egui::{ImageSource, Rect, Response, Sense, Ui, Vec2};

use crate::icons;
use crate::look::{ICON_SIZE, Palette, RADIUS, ROW_HEIGHT, SMALL_SIZE, SPACE_XL, SPACE_XS, VEIL_FIELD};
use crate::text::elided_galley;

/// The command centre: a box `width` wide, the program's search `icon` and `text` centred in
/// it, the text cut to fit; the page's colour, a veil under the pointer. `text` is read out.
pub fn command_centre<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str, width: f32) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), Sense::click());
    let fill = if response.hovered() { palette.veil(VEIL_FIELD) } else { palette.page };
    ui.painter().rect_filled(rect, RADIUS, fill);
    ui.painter().rect_stroke(rect, RADIUS, palette.line(palette.border_strong), egui::StrokeKind::Inside);
    let room = (width - 2.0 * SPACE_XL).max(0.0);
    let galley = elided_galley(ui.painter(), text, room, egui::FontId::proportional(SMALL_SIZE), palette.text);
    let total = ICON_SIZE + SPACE_XS + galley.size().x;
    let left = rect.center().x - total / 2.0;
    let at = Rect::from_center_size(egui::pos2(left + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
    icons::paint(ui.painter(), at, icon.into(), palette.text_muted);
    let text_at = egui::pos2(left + ICON_SIZE + SPACE_XS, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, palette.text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}
