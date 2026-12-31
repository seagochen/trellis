//! A menu's entries, one implementation for the menu bar's menus, context menus, a choice
//! list's rows and a canvas's shape menu (plain and danger items, Trellis's own
//! choice rows): a row a control's height, its
//! text past the room for a tick, a shortcut faint at its right end, filled while under the
//! pointer, focused or open. A chosen item closes its menu; a click anywhere else in it (a
//! disabled item, a heading, a separator) leaves it open ([`MENU_CLOSE`]). From the keyboard a
//! submenu is entered with → and left with ← or Esc ([`submenu_item`]).

use egui::containers::menu::{MenuState, SubMenu};
use egui::{Color32, FocusDirection, Id, Key, PopupCloseBehavior, Rect, Response, Sense, Ui, Vec2};

use super::{line, name_line, paint_line};
use crate::icons::Icon;
use crate::look::{
    BODY_SIZE, Density, DisabledStyle, ICON_SIZE, ICON_SMALL, LABEL_SIZE, MENU_TEXT_INSET, Palette, RADIUS, ROW_HEIGHT,
    SEPARATOR_ROOM, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS,
};

/// The room between a menu item's right end and what is drawn there (its shortcut or a
/// submenu's arrow).
pub const MENU_TRAILING_INSET: f32 = SPACE_M;

/// How a menu of these entries closes: a chosen entry closes it ([`MenuItem::show`]), and so
/// does a click outside it; a click on a disabled entry, a heading or a separator does not.
/// Every Trellis menu closes so: the menu bar's, [`menu_popup`]'s, a combo box's list.
pub const MENU_CLOSE: PopupCloseBehavior = PopupCloseBehavior::CloseOnClickOutside;

/// The menu of these entries that `button` opens and closes (a ⋯, a link, a menu bar's name):
/// egui's menu popup, closing as [`MENU_CLOSE`] says. clippy.toml refuses egui's own, so that
/// every menu closes so.
#[expect(clippy::disallowed_methods, reason = "nav::menu_popup itself: egui's menu popup given MENU_CLOSE")]
pub fn menu_popup(button: &Response) -> egui::Popup<'_> {
    egui::Popup::menu(button).close_behavior(MENU_CLOSE)
}

/// An entry of a menu: built with what it says and shows, then [`MenuItem::show`]n.
#[derive(Clone, Copy, Debug)]
pub struct MenuItem<'a> {
    text: &'a str,
    keys: &'a str,
    checked: Option<bool>,
    danger: bool,
}

impl<'a> MenuItem<'a> {
    /// An entry saying `text`, with no shortcut and no tick.
    pub fn new(text: &'a str) -> Self {
        Self { text, keys: "", checked: None, danger: false }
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

    /// In the danger colour: it removes or deletes.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Add it to `ui` (a menu). Its response: clicked when chosen, which closes the menu.
    /// Disabled with the `Ui` ([`layout::enabled`](crate::layout::enabled)), it is dimmed (under
    /// high contrast: drawn in the look's [`DisabledStyle`], its words italic and ⊘ at its end)
    /// and senses only hovering.
    pub fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui);
        let enabled = ui.is_enabled();
        let ink = menu_ink(ui, &palette, self.danger);
        let keys = (!self.keys.is_empty()).then(|| line(ui, self.keys, BODY_SIZE));
        let keys_width = keys.as_ref().map_or(0.0, |galley| galley.size().x + SPACE_XL);
        let (rect, response, end) = menu_row(ui, self.text, keys_width, ink, Row { enabled, open: false });
        match self.checked {
            Some(checked) => {
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, checked, self.text)
                });
            }
            None => {
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, self.text));
            }
        }
        if self.checked == Some(true) {
            let mark = Rect::from_center_size(
                egui::pos2(rect.left() + MENU_TEXT_INSET / 2.0, rect.center().y),
                Vec2::splat(ICON_SMALL),
            );
            crate::icons::paint_raw(ui.painter(), mark, Icon::Check, ink);
        }
        if let Some(galley) = keys {
            let x = end - galley.size().x;
            let keys_ink = DisabledStyle::of(ui).map_or(palette.text_muted, |style| style.text);
            paint_line(ui, galley, x, rect, keys_ink);
        }
        if enabled && response.clicked() {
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

/// The ink of a menu entry in `ui`: the danger colour for a `danger` one. A disabled entry
/// keeps it where egui's fade of the disabled `Ui` is its only one
/// ([`Palette::disabled_alpha`]), as a button's; elsewhere it takes the look's
/// [`DisabledStyle`].
fn menu_ink(ui: &Ui, palette: &Palette, danger: bool) -> Color32 {
    match DisabledStyle::of(ui) {
        Some(style) => style.text,
        None if danger => palette.danger,
        None => palette.text,
    }
}

/// How a menu entry's row is laid out: whether it can be chosen, whether its submenu
/// is open.
#[derive(Clone, Copy)]
struct Row {
    enabled: bool,
    open: bool,
}

/// Lay out a menu entry's row, `text` with `trailing` points kept free at its right, filled
/// while hovered, focused or `open`, and paint `text` in `ink`; disabled where the look has a
/// [`DisabledStyle`], ⊘ at its right end. The row's rect and response, and where what the
/// caller paints at its right (a shortcut, an arrow) ends; the caller paints the rest and
/// names it.
fn menu_row(ui: &mut Ui, text: &str, trailing: f32, ink: Color32, row: Row) -> (Rect, Response, f32) {
    let Row { enabled, open } = row;
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let unavailable = if disabled.is_some() { ICON_SMALL + SPACE_S } else { 0.0 };
    let trailing = trailing + unavailable;
    let galley = name_line(ui, text, BODY_SIZE);
    // While egui sizes the menu up the row asks only for what it needs: filling the room
    // then would make every menu as wide as egui's default area.
    let room = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let width = (MENU_TEXT_INSET + galley.size().x + trailing + MENU_TRAILING_INSET).max(room);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, Density::of(ui).row_height()), sense);
    // Only an actionable row in this popup can claim keyboard entry.
    if enabled && response.enabled() && ui.data_mut(|data| data.remove_temp::<bool>(entry_key(ui))).is_some() {
        response.request_focus();
    }
    if enabled && (open || response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, RADIUS, palette.accent_soft);
    }
    paint_line(ui, galley, rect.left() + MENU_TEXT_INSET, rect, ink);
    let end = rect.right() - MENU_TRAILING_INSET;
    if let Some(style) = disabled {
        let at = egui::pos2(end - ICON_SMALL / 2.0, rect.center().y);
        style.paint_unavailable(ui.painter(), Rect::from_center_size(at, Vec2::splat(ICON_SMALL)));
    }
    (rect, response, end - unavailable)
}

/// An entry that opens a submenu: laid out as a [`MenuItem`], with an arrow at the right.
/// Hovering or clicking it opens `content` beside it through egui's submenus, so a choice there
/// closes the whole menu; disabled with the `Ui` ([`layout::enabled`](crate::layout::enabled)),
/// dimmed (as a disabled [`MenuItem`]) and inert.
/// From the keyboard, Enter or → on it opens it (→ also moves into it), and ← inside it or
/// Esc closes it and gives the entry back its focus, the menu staying open. What `content`
/// gave while shown.
pub fn submenu_item<R>(ui: &mut Ui, text: &str, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let palette = Palette::of(ui);
    let enabled = ui.is_enabled();
    let ink = menu_ink(ui, &palette, false);
    let submenu = SubMenu::id_from_widget_id(ui.next_auto_id());
    let open = enabled && MenuState::from_ui(ui, |state, _| state.open_item == Some(submenu));
    let (rect, response, end) = menu_row(ui, text, ICON_SIZE + SPACE_XL, ink, Row { enabled, open });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    let at = Rect::from_center_size(egui::pos2(end - ICON_SMALL / 2.0, rect.center().y), Vec2::splat(ICON_SMALL));
    crate::icons::paint_raw(ui.painter(), at, Icon::ChevronRight, ink);
    if !enabled {
        return None;
    }
    let entering = enter_by_key(ui, &response, submenu, open);
    let mut leave = false;
    let shown = SubMenu::new().show(ui, &response, |ui| {
        let key = entry_key(ui);
        if entering {
            ui.data_mut(|data| data.insert_temp(key, true));
        }
        let inner = content(ui);
        if entering {
            ui.data_mut(|data| data.remove::<bool>(key));
        }
        leave = leaves_by_key(ui);
        inner
    });
    if leave {
        MenuState::from_ui(ui, |state, _| state.open_item = None);
        response.request_focus();
        ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    }
    shown.map(|shown| shown.inner)
}

fn entry_key(ui: &Ui) -> Id {
    ui.layer_id().id.with("trellis-first-menu-row")
}

/// The opening frame may only measure the popup. Hand focus to its first enabled
/// row on the next frame, when the rows are interactive.
fn enter_by_key(ui: &Ui, response: &Response, submenu: Id, open: bool) -> bool {
    let entering = submenu.with("trellis-entering");
    let pending = ui.data_mut(|data| data.remove_temp::<bool>(entering)).is_some();
    if response.has_focus() && crate::input::take_popup_key(ui, Key::ArrowRight) {
        ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        if open {
            return true;
        }
        MenuState::mark_shown(ui.ctx(), submenu);
        MenuState::from_ui(ui, |state, _| state.open_item = Some(submenu));
        ui.data_mut(|data| data.insert_temp(entering, true));
        ui.ctx().request_repaint();
    }
    open && pending
}

/// Whether a key pressed now closes the submenu drawn in `ui` (the deepest open one, drawn
/// last), while keys reach it ([`crate::input::keys_reach_popup`]): Esc, or ← while one of
/// its entries has the focus; either taken, so that the menu around it stays open.
fn leaves_by_key(ui: &mut Ui) -> bool {
    if crate::input::take_popup_key(ui, Key::Escape) {
        return true;
    }
    let focused = ui.memory(|memory| memory.focused());
    let inside = focused.and_then(|id| ui.ctx().read_response(id)).is_some_and(|it| it.layer_id == ui.layer_id());
    inside && crate::input::take_popup_key(ui, Key::ArrowLeft)
}

/// `text` in a menu's faint small capitals: a group's name.
pub fn menu_heading(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui);
    let galley = line(ui, &text.to_uppercase(), LABEL_SIZE);
    let size = egui::vec2(galley.size().x + MENU_TEXT_INSET, ROW_HEIGHT - SPACE_XS / 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    paint_line(ui, galley, rect.left() + MENU_TEXT_INSET, rect, palette.text_muted);
    response
}

/// A line across a menu between its groups.
pub fn menu_separator(ui: &mut Ui) -> Response {
    let palette = Palette::of(ui);
    // As wide as the menu, but no wider while egui sizes it up.
    let width = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, SEPARATOR_ROOM), Sense::hover());
    ui.painter().hline(rect.x_range().shrink(SPACE_XS), rect.center().y, palette.line(palette.border));
    response
}
