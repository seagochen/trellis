//! Combo boxes in the look: the button names the chosen value with the chevron of the other
//! choice buttons, and its list is a menu of [`MenuItem`]s, the chosen one ticked, as every
//! other list of choices is.

use egui::{InnerResponse, Rect, Response, Ui, Vec2};

use super::button::wrap_before;
use crate::icons::{self, Icon};
use crate::look::ICON_SMALL;
use crate::nav::MenuItem;

/// A combo box made by [`combo_box`]: sized, then shown with its choices ([`ComboBox::choose`])
/// or with entries the caller adds ([`ComboBox::show_ui`]).
#[must_use = "a combo box shows nothing until `choose` or `show_ui`"]
pub struct ComboBox {
    inner: egui::ComboBox,
}

impl ComboBox {
    /// At least `width` wide, its list too.
    pub fn width(self, width: f32) -> Self {
        Self { inner: self.inner.width(width) }
    }

    /// Its list scrolls past `height`.
    pub fn height(self, height: f32) -> Self {
        Self { inner: self.inner.height(height) }
    }

    /// Show it with `choices`, each a value and what it is called: the list ticks the one
    /// equal to `current`, and the one picked becomes `current`. The button's response,
    /// changed when the pick differs from what `current` was.
    pub fn choose<T: PartialEq, S: AsRef<str>>(
        self,
        ui: &mut Ui,
        current: &mut T,
        choices: impl IntoIterator<Item = (T, S)>,
    ) -> Response {
        let mut changed = false;
        let mut response = self
            .inner
            .show_ui(ui, |ui| {
                for (value, text) in choices {
                    changed |= combo_option(ui, current, value, text).changed();
                }
            })
            .response;
        if changed {
            response.mark_changed();
        }
        response
    }

    /// Show it, `content` adding the entries of its list while it is open: [`combo_option`]
    /// for a value, [`MenuItem`] for anything else (a tick that is not a value, a dimmed entry,
    /// an action). The button's response, and what `content` gave while the list was open.
    pub fn show_ui<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        self.inner.show_ui(ui, content)
    }
}

/// A combo box showing `selected`, kept whole on one line: in a row that wraps it goes to the
/// next line when it does not fit what is left ([`wrap_before`], measured as egui sizes its
/// button), and its text is never broken. Its mark is the chevron of the other choice buttons
/// ([`super::choice_menu`]), not egui's filled triangle, and its list is made of menu items.
/// Products make every combo box here (clippy's `disallowed-methods` refuses egui's own, see
/// [`conventions`](crate::conventions)) and fill it with [`ComboBox::choose`] or
/// [`combo_option`] (egui's native selectables are refused the same way).
#[expect(clippy::disallowed_methods, reason = "controls::combo_box itself: egui's ComboBox given the look's chevron")]
pub fn combo_box(ui: &mut Ui, id_salt: impl egui::AsIdSalt, selected: impl Into<String>) -> ComboBox {
    let selected = selected.into();
    let galley = egui::WidgetText::from(selected.clone()).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let spacing = ui.spacing();
    let padding = 2.0 * spacing.button_padding.x;
    let width =
        (galley.size().x + spacing.icon_spacing + spacing.icon_width).max(spacing.combo_width - padding) + padding;
    wrap_before(ui, width);
    let inner = egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .wrap_mode(egui::TextWrapMode::Extend)
        .icon(paint_chevron)
        .close_behavior(crate::nav::MENU_CLOSE);
    ComboBox { inner }
}

/// An entry of a combo box's list for `value`, called `text`: a [`MenuItem`] ticked when
/// `current` equals it; picking it makes it `current` and closes the list. Its response,
/// changed when picking it changed `current`.
pub fn combo_option<T: PartialEq>(ui: &mut Ui, current: &mut T, value: T, text: impl AsRef<str>) -> Response {
    let mut response = MenuItem::new(text.as_ref()).checked(*current == value).show(ui);
    if response.clicked() && *current != value {
        *current = value;
        response.mark_changed();
    }
    response
}

/// A combo box's mark in `rect`: the chevron, in the button's ink.
fn paint_chevron(ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    let at = Rect::from_center_size(rect.center(), Vec2::splat(ICON_SMALL));
    icons::paint_raw(ui.painter(), at, Icon::ChevronDown, visuals.fg_stroke.color);
}

#[cfg(test)]
#[path = "combo_tests.rs"]
mod tests;
