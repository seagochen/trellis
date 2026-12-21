//! Combo boxes in the look, the one drop-down that picks a value: the button names the chosen
//! value with the chevron of the other choice buttons, and its list is a menu of
//! [`MenuItem`]s, the chosen one ticked, as wide as its longest entry and scrolling past the
//! look's height. With nothing to choose from it is disabled; with nothing chosen it shows
//! its placeholder. Compact, it is a small caption (the metadata under a message composer).

use egui::{Color32, InnerResponse, Rect, Response, RichText, Stroke, Ui, Vec2, WidgetText};

use super::button::{outline, wrap_before};
use crate::icons::{self, Icon};
use crate::look::{
    BODY_SIZE, CHOICE_ROOM, DisabledStyle, ICON_SMALL, MENU_MAX_HEIGHT, MENU_MAX_WIDTH, MENU_MIN_WIDTH, Palette,
    SPACE_XS, SPACE_XXS,
};
use crate::nav::MenuItem;

/// A combo box made by [`combo_box`]: set up, then shown with its choices
/// ([`ComboBox::choose`]) or with entries the caller adds ([`ComboBox::show_ui`]).
#[must_use = "a combo box shows nothing until `choose` or `show_ui`"]
pub struct ComboBox {
    inner: egui::ComboBox,
    width: Option<f32>,
    placeholder: Option<String>,
    compact: bool,
}

impl ComboBox {
    /// At least `width` wide, its list too.
    pub fn width(self, width: f32) -> Self {
        Self { inner: self.inner.width(width), width: Some(width), ..self }
    }

    /// Its list scrolls past `height` (the look's [`MENU_MAX_HEIGHT`] unless set).
    pub fn height(self, height: f32) -> Self {
        Self { inner: self.inner.height(height), ..self }
    }

    /// What [`ComboBox::choose`] shows while none of its choices is the current value. Compact,
    /// it also names the caption under the pointer ("`text`: chosen").
    pub fn placeholder(self, text: impl Into<String>) -> Self {
        Self { placeholder: Some(text.into()), ..self }
    }

    /// The compact look: small text with no frame at rest (outlined under high contrast), a
    /// caption opening its list.
    pub fn compact(self) -> Self {
        Self { compact: true, ..self }
    }

    /// Show it with `choices`, each a value and what it is called: the button names the one
    /// equal to `current` (or shows the placeholder), the list ticks it, and the one picked
    /// becomes `current`. With no choices it is disabled. Takes no clicks while the `Ui` is
    /// disabled ([`layout::enabled`](crate::layout::enabled)). The button's response, changed when the pick differs
    /// from what `current` was.
    pub fn choose<T: PartialEq, S: AsRef<str>>(
        self,
        ui: &mut Ui,
        current: &mut T,
        choices: impl IntoIterator<Item = (T, S)>,
    ) -> Response {
        let choices: Vec<(T, S)> = choices.into_iter().collect();
        let chosen = choices.iter().find(|(value, _)| value == current).map(|(_, text)| text.as_ref().to_owned());
        let hint = self.compact.then(|| self.placeholder.clone()).flatten().zip(chosen.clone());
        let text = chosen.or_else(|| self.placeholder.clone()).unwrap_or_default();
        let list_width = list_width(ui, choices.iter().map(|(_, text)| text.as_ref()));
        let mut changed = false;
        let offered = !choices.is_empty();
        let mut response = self
            .show(ui, &text, offered, |ui| {
                ui.set_min_width(list_width);
                for (value, text) in choices {
                    changed |= combo_option(ui, current, value, text).changed();
                }
            })
            .response;
        if let Some((placeholder, chosen)) = hint {
            response = response.on_hover_text(format!("{placeholder}: {chosen}"));
        }
        if changed {
            response.mark_changed();
        }
        response
    }

    /// Show it saying `selected`, `content` adding the entries of its list while it is open:
    /// [`combo_option`] for a value, [`MenuItem`] for anything else (a tick that is not a value,
    /// a dimmed entry, an action). The button's response, and what `content` gave while the
    /// list was open.
    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        selected: &str,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        self.show(ui, selected, true, content)
    }

    /// Show it saying `text`, in its look, kept whole on one line; disabled unless `enabled`,
    /// drawn then in the look's [`DisabledStyle`] with a dashed edge where it has one. The
    /// wrapping row is measured here, in `ui` itself: a scope of its own starts a line of its
    /// own.
    fn show<R>(
        self,
        ui: &mut Ui,
        text: &str,
        enabled: bool,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let Self { inner, width, compact, .. } = self;
        let text: WidgetText = if compact { RichText::new(text).small().into() } else { text.into() };
        wrap_before(ui, button_width(ui, &text, width, compact));
        ui.scope(|ui| {
            if !enabled {
                ui.disable();
            }
            if compact {
                compact_look(ui);
            }
            if let Some(style) = DisabledStyle::of(ui) {
                style.apply_edgeless(ui.visuals_mut());
            }
            let shown = inner.selected_text(text).show_ui(ui, content);
            outline(ui, &shown.response);
            shown
        })
        .inner
    }
}

/// A combo box, its state kept under `id_salt`: set it up ([`ComboBox::placeholder`],
/// [`ComboBox::compact`], [`ComboBox::width`]) and show it with [`ComboBox::choose`] or
/// [`ComboBox::show_ui`]. Shown, it is kept whole on one line: in a row that wraps it goes to
/// the next line when it does not fit what is left ([`wrap_before`], measured as egui sizes
/// its button), and its text is never broken. Its mark is the chevron of the other choice
/// buttons, not egui's filled triangle, and its list is made of menu items. Products make
/// every combo box here (clippy's `disallowed-methods` refuses egui's own, see
/// [`conventions`](crate::conventions)) and fill it with [`ComboBox::choose`] or
/// [`combo_option`] (egui's native selectables are refused the same way).
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, size: &mut u8) {
/// use trellis_egui::controls;
/// let sizes = [(1, "Small"), (2, "Medium"), (3, "Large")];
/// if controls::combo_box("size").placeholder("Pick a size").choose(ui, size, sizes).changed() {
///     // The size changed.
/// }
/// # }
/// ```
#[expect(clippy::disallowed_methods, reason = "controls::combo_box itself: egui's ComboBox given the look's chevron")]
pub fn combo_box(id_salt: impl egui::AsIdSalt) -> ComboBox {
    let inner = egui::ComboBox::from_id_salt(id_salt)
        .wrap_mode(egui::TextWrapMode::Extend)
        .icon(paint_chevron)
        .height(MENU_MAX_HEIGHT)
        .close_behavior(crate::nav::MENU_CLOSE);
    ComboBox { inner, width: None, placeholder: None, compact: false }
}

/// The padding of a compact combo box's button.
const COMPACT_PADDING: Vec2 = Vec2::new(SPACE_XS, SPACE_XXS);

/// The width of the button of a combo box saying `text`, at least `width`, as egui sizes it.
fn button_width(ui: &Ui, text: &WidgetText, width: Option<f32>, compact: bool) -> f32 {
    let galley = text.clone().into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let spacing = ui.spacing();
    let (padding, least, icon) = if compact {
        (COMPACT_PADDING.x, 0.0, ICON_SMALL)
    } else {
        (spacing.button_padding.x, spacing.combo_width, spacing.icon_width)
    };
    let padding = 2.0 * padding;
    (galley.size().x + spacing.icon_spacing + icon).max(width.unwrap_or(least) - padding) + padding
}

/// The width of a list of entries saying `texts`: the widest with the room of its tick and
/// margins, within the look's bounds of a menu.
fn list_width<'a>(ui: &Ui, texts: impl Iterator<Item = &'a str>) -> f32 {
    let font = egui::FontId::proportional(BODY_SIZE);
    let ink = ui.visuals().text_color();
    texts
        .map(|text| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), ink).size().x)
        .map(|width| width + CHOICE_ROOM)
        .fold(MENU_MIN_WIDTH, f32::max)
        .min(MENU_MAX_WIDTH)
}

/// The compact look in this scope: small padding, no least width, the height of a line of
/// small text in that padding (egui centres the button in a row by this height), no frame at
/// rest but under high contrast, where every control shows its edge.
fn compact_look(ui: &mut Ui) {
    let high_contrast = Palette::of(ui).is_high_contrast();
    let height = ui.text_style_height(&egui::TextStyle::Small) + 2.0 * COMPACT_PADDING.y;
    let spacing = ui.spacing_mut();
    spacing.button_padding = COMPACT_PADDING;
    spacing.interact_size.y = height;
    spacing.combo_width = 0.0;
    spacing.icon_width = ICON_SMALL;
    let resting = &mut ui.visuals_mut().widgets.inactive;
    resting.weak_bg_fill = Color32::TRANSPARENT;
    if !high_contrast {
        resting.bg_stroke = Stroke::NONE;
    }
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
