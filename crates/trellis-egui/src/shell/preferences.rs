//! A preferences window: a window of its own
//! over the workbench whose contents apply each change at once, so it has no OK or Cancel;
//! its close button or Escape closes it. The settings in it are the program's. The same window
//! can be drawn in place in a page ([`inline`]).

use egui::{Id, Response, Ui, Vec2};

use crate::look::shell::PREFERENCES_SIZE;
use crate::look::{DIALOG_CLEARANCE, SPACE_S};

/// The preferences window while `open`, titled `title`, kept under `id`, `body` drawing the
/// settings (as tall as they are, scrolled past [`PREFERENCES_SIZE`]). Its close button, or
/// Escape pressed while no menu is open and no dialog is over it, sets `open` to false, as
/// egui's `Window::open` does.
pub fn window(ctx: &egui::Context, id: impl Into<Id>, title: &str, open: &mut bool, body: impl FnOnce(&mut Ui)) {
    if !*open {
        return;
    }
    // Whether keys reach it is read before its body: a menu the body closes on this Escape
    // was still open.
    let mut reach = false;
    // Its middle at the window's (as tall as its settings, it is centred by its pivot).
    let at = ctx.content_rect().center() + Vec2::new(0.0, DIALOG_CLEARANCE);
    egui::Window::new(title)
        .id(id.into())
        // The dialogs' frame and title row (title at the left, × at the right), not egui's
        // centred title bar with its ▼ that folds the window; as tall as its settings up to the
        // look's size, past which they scroll, so no empty space under them.
        .title_bar(false)
        .frame(crate::dialog::frame(ctx))
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(at)
        .show(ctx, |ui| {
            reach = crate::input::keys_reach(ctx, ui.layer_id());
            let room = (ctx.content_rect().width() - DIALOG_CLEARANCE).max(0.0);
            if contents(ui, room, title, body).clicked() {
                *open = false;
            }
        });
    if reach && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        *open = false;
    }
}

/// The same window drawn in place in `ui`, among the page's other content, rather than floating
/// over it: a settings page, or a picture of the window in a gallery. Its close button's
/// response (`clicked` when it closes); Escape is left to the page.
pub fn inline(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) -> Response {
    crate::dialog::frame(ui.ctx()).show(ui, |ui| contents(ui, ui.available_width(), title, body)).inner
}

/// What [`window`] and [`inline`] both draw: the title row and the settings, as wide as the
/// look's size (or `room`, if narrower) and as tall as they are, scrolled past it. The close
/// button's response.
fn contents(ui: &mut Ui, room: f32, title: &str, body: impl FnOnce(&mut Ui)) -> Response {
    ui.set_width(PREFERENCES_SIZE.min(room));
    let closed = crate::dialog::title_row(ui, egui::RichText::new(title));
    ui.add_space(SPACE_S);
    egui::ScrollArea::vertical().max_height(PREFERENCES_SIZE).auto_shrink([false, true]).show(ui, body);
    closed
}
