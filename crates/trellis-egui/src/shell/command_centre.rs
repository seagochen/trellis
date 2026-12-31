//! The command centre in the middle of a title bar: a box with a
//! search icon and a short text (the folder shown). What a click opens is the program's; the
//! bar places the box ([`super::title_bar::Slot::Centre`]).

use egui::{ImageSource, Rect, Response, Sense, Ui, Vec2};

use crate::icons;
use crate::look::{
    Density, DisabledStyle, ICON_SIZE, Ink, Palette, RADIUS, SMALL_SIZE, SPACE_XL, SPACE_XS, VEIL_FIELD,
};
use crate::text::elided_job;

/// The command centre: a box `width` wide, the program's search `icon` and `text` centred in
/// it, the text cut to fit; the page's colour, a veil under the pointer. `text` is read out.
/// Disabled where the look has a [`DisabledStyle`], drawn in it with a dashed edge, its text
/// italic.
pub fn command_centre<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str, width: f32) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, Density::of(ui).row_height()), Sense::click());
    let fill = if response.hovered() { palette.veil(VEIL_FIELD) } else { palette.page };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let (icon_ink, ink) = match disabled {
        Some(style) => {
            style.paint_outline(ui.painter(), rect, f32::from(RADIUS));
            (Ink::Disabled, style.text)
        }
        None => {
            ui.painter().rect_stroke(rect, RADIUS, palette.line(palette.border_strong), egui::StrokeKind::Inside);
            (Ink::Muted, palette.text)
        }
    };
    let room = (width - 2.0 * SPACE_XL).max(0.0);
    let font = egui::FontId::proportional(SMALL_SIZE);
    let format = match disabled {
        Some(style) => style.text_format(font),
        None => egui::TextFormat::simple(font, ink),
    };
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.break_on_newline = false;
    let galley = elided_job(ui.painter(), job, room);
    let total = ICON_SIZE + SPACE_XS + galley.size().x;
    let left = rect.center().x - total / 2.0;
    let at = Rect::from_center_size(egui::pos2(left + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
    icons::paint(ui.painter(), at, icon.into(), icon_ink);
    let text_at = egui::pos2(left + ICON_SIZE + SPACE_XS, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}
