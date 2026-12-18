//! A menu's entries, one implementation for the menu bar's menus, context menus, a choice
//! list's rows and a canvas's shape menu (plain and danger items, Trellis's own
//! choice rows): a row a control's height, its
//! text past the room for a tick, a shortcut faint at its right end, filled while under the
//! pointer, focused or open. A chosen item closes its menu.

use egui::{Color32, Rect, Response, Sense, Ui, Vec2};

use super::{faint, line, paint_line};
use crate::icons::Icon;
use crate::look::{
    BODY_SIZE, ICON_SIZE, ICON_SMALL, LABEL_SIZE, MENU_TEXT_INSET, Palette, RADIUS, ROW_HEIGHT, SEPARATOR_ROOM,
    SPACE_M, SPACE_XL, SPACE_XS,
};

/// The room between a menu item's right end and what is drawn there (its shortcut or a
/// submenu's arrow).
pub const MENU_TRAILING_INSET: f32 = SPACE_M;

/// An entry of a menu: built with what it says and shows, then [`MenuItem::show`]n.
#[derive(Clone, Copy, Debug)]
pub struct MenuItem<'a> {
    text: &'a str,
    keys: &'a str,
    checked: Option<bool>,
    enabled: bool,
    danger: bool,
}

impl<'a> MenuItem<'a> {
    /// An enabled entry saying `text`, with no shortcut and no tick.
    pub fn new(text: &'a str) -> Self {
        Self { text, keys: "", checked: None, enabled: true, danger: false }
    }

    /// Its shortcut, faint at the right end (empty for none).
    pub fn keys(mut self, keys: &'a str) -> Self {
        self.keys = keys;
        self
    }

    /// One of a set of choices, ticked when `checked`: read out as a choice, selected or not.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Dimmed and inert unless `enabled`.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// In the danger colour: it removes or deletes.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Add it to `ui` (a menu). Its response: clicked when chosen, which closes the menu; a
    /// disabled entry senses only hovering.
    pub fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui);
        let ink = menu_ink(&palette, self.enabled, self.danger);
        let keys = (!self.keys.is_empty()).then(|| line(ui, self.keys, BODY_SIZE, palette.text_muted));
        let keys_width = keys.as_ref().map_or(0.0, |galley| galley.size().x + SPACE_XL);
        let (rect, response) = menu_row(ui, self.text, keys_width, ink, self.enabled, false);
        match self.checked {
            Some(checked) => {
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, self.enabled, checked, self.text)
                });
            }
            None => {
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, self.enabled, self.text));
            }
        }
        if self.checked == Some(true) {
            let mark = Rect::from_center_size(
                egui::pos2(rect.left() + MENU_TEXT_INSET / 2.0, rect.center().y),
                Vec2::splat(ICON_SMALL),
            );
            crate::icons::paint(ui.painter(), mark, Icon::Check, ink);
        }
        if let Some(galley) = keys {
            let x = rect.right() - MENU_TRAILING_INSET - galley.size().x;
            paint_line(ui, galley, x, rect, palette.text_muted);
        }
        if self.enabled && response.clicked() {
            ui.close();
        }
        response
    }
}

/// A plain entry saying `text`; clicked when chosen.
pub fn menu_item(ui: &mut Ui, text: &str) -> Response {
    MenuItem::new(text).show(ui)
}

/// An entry that removes or deletes, in the danger colour; clicked when chosen.
pub fn danger_menu_item(ui: &mut Ui, text: &str) -> Response {
    MenuItem::new(text).danger().show(ui)
}

/// The ink of a menu entry: faint unless `enabled`, the danger colour for a `danger` one.
fn menu_ink(palette: &Palette, enabled: bool, danger: bool) -> Color32 {
    if !enabled {
        faint(palette, palette.surface)
    } else if danger {
        palette.danger
    } else {
        palette.text
    }
}

/// Lay out a menu entry's row, `text` with `trailing` points kept free at its right, filled
/// while hovered, focused or `open`, and paint `text` in `ink`. The row's rect and response;
/// the caller paints the rest and names it.
fn menu_row(ui: &mut Ui, text: &str, trailing: f32, ink: Color32, enabled: bool, open: bool) -> (Rect, Response) {
    let palette = Palette::of(ui);
    let galley = line(ui, text, BODY_SIZE, ink);
    // While egui sizes the menu up the row asks only for what it needs: filling the room
    // then would make every menu as wide as egui's default area.
    let room = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let width = (MENU_TEXT_INSET + galley.size().x + trailing + MENU_TRAILING_INSET).max(room);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), sense);
    if enabled && (open || response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, RADIUS, palette.accent_soft);
    }
    paint_line(ui, galley, rect.left() + MENU_TEXT_INSET, rect, ink);
    (rect, response)
}

/// An entry that opens a submenu: laid out as a [`MenuItem`], with an arrow at the right.
/// Hovering or clicking it opens `content` beside it through egui's submenus, so a choice there
/// closes the whole menu; dimmed and inert unless `enabled`. What `content` gave while shown.
pub fn submenu_item<R>(ui: &mut Ui, text: &str, enabled: bool, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    use egui::containers::menu::{MenuState, SubMenu};
    let palette = Palette::of(ui);
    let ink = menu_ink(&palette, enabled, false);
    let submenu = SubMenu::id_from_widget_id(ui.next_auto_id());
    let open = enabled && MenuState::from_ui(ui, |state, _| state.open_item == Some(submenu));
    let (rect, response) = menu_row(ui, text, ICON_SIZE + SPACE_XL, ink, enabled, open);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    let at = Rect::from_center_size(
        egui::pos2(rect.right() - MENU_TRAILING_INSET - ICON_SMALL / 2.0, rect.center().y),
        Vec2::splat(ICON_SMALL),
    );
    crate::icons::paint(ui.painter(), at, Icon::ChevronRight, ink);
    if !enabled {
        return None;
    }
    SubMenu::new().show(ui, &response, content).map(|shown| shown.inner)
}

/// `text` in a menu's faint small capitals: a group's name.
pub fn menu_heading(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui);
    let galley = line(ui, &text.to_uppercase(), LABEL_SIZE, palette.text_muted);
    let size = egui::vec2(galley.size().x + MENU_TEXT_INSET, ROW_HEIGHT - SPACE_XS / 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_line(ui, galley, rect.left() + MENU_TEXT_INSET, rect, palette.text_muted);
}

/// A line across a menu between its groups.
pub fn menu_separator(ui: &mut Ui) {
    let palette = Palette::of(ui);
    // As wide as the menu, but no wider while egui sizes it up.
    let width = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, SEPARATOR_ROOM), Sense::hover());
    ui.painter().hline(rect.x_range().shrink(SPACE_XS), rect.center().y, palette.line(palette.border));
}
