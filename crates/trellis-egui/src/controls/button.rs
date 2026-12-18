//! Buttons in the look: a caller picks an action's appearance ([`ButtonVariant`]) and gives its
//! words and icon; the colours of each state, the sizes, the focus ring and the accessible name
//! are drawn here. Icons are Trellis's ([`crate::icons::Icon`]), or any [`ImageSource`] drawn in
//! white, tinted here.

use crate::icons::{self, Icon};
use crate::look::{
    ACTION_SIZE, CONTROL_HEIGHT, COUNTED_OVERLAP, COUNTED_PADDING, DISMISS_SIZE, ICON_SIZE, ICON_SMALL,
    MIX_DISABLED_FILL, MIX_DISABLED_TEXT, MIX_FAINT, MIX_HOVER, MIX_PRESS, MIX_PRESS_STEP, Palette, RADIUS, ROW_HEIGHT,
    SMALL_SIZE, focus_ring_for, mix, press_from,
};
use egui::{Color32, ImageSource, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

/// A button's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The page's main action, in the accent.
    Primary,
    /// Any other action.
    Secondary,
    /// An action that removes or discards, outlined in red.
    DangerOutline,
    /// Red text that shows a frame only under the pointer: remove, dismiss.
    DangerGhost,
    /// A solid red step that cannot be undone.
    Danger,
    /// A solid green step that completes something: approve, accept.
    Success,
}

impl ButtonVariant {
    /// Every variant, for tests and galleries over all of them.
    pub const ALL: [Self; 6] =
        [Self::Primary, Self::Secondary, Self::DangerOutline, Self::DangerGhost, Self::Danger, Self::Success];

    /// Resting fill, hovered fill, pressed fill, text and border in `colours`.
    fn colours(self, colours: &Palette) -> (Color32, Color32, Color32, Color32, Color32) {
        let shade = colours.shade();
        match self {
            Self::Primary => (
                colours.accent,
                colours.accent_hover,
                press_from(colours.accent_hover, colours.on_accent),
                colours.on_accent,
                colours.accent,
            ),
            Self::Secondary => {
                (colours.surface, colours.muted, colours.accent_soft, colours.text, colours.border_strong)
            }
            Self::DangerOutline => (
                colours.surface,
                colours.danger_soft,
                mix(colours.danger_soft, colours.danger, MIX_PRESS_STEP),
                colours.danger,
                colours.danger,
            ),
            // Frameless at rest, but outlined under high contrast: every control shows its edge.
            Self::DangerGhost => (
                Color32::TRANSPARENT,
                colours.danger_soft,
                mix(colours.danger_soft, colours.danger, MIX_PRESS_STEP),
                colours.danger,
                if colours.is_high_contrast() { colours.danger } else { Color32::TRANSPARENT },
            ),
            Self::Danger | Self::Success => {
                let (fill, text) = if self == Self::Success {
                    (colours.success_solid, colours.on_success)
                } else {
                    (colours.danger, colours.on_danger)
                };
                (fill, mix(fill, shade, MIX_HOVER), mix(fill, shade, MIX_PRESS), text, fill)
            }
        }
    }
}

/// A disabled button's fill and text from its resting `fill` and `text`: faded towards the
/// muted ground and the surface. Under high contrast it drops its colour for the muted ground
/// and the text's own ink, and egui's fade of the disabled `Ui` is the only one, which keeps
/// the text readable ([`Palette::disabled_alpha`]).
fn disabled_colours(colours: &Palette, fill: Color32, text: Color32) -> (Color32, Color32) {
    if colours.is_high_contrast() {
        let ground = if fill == Color32::TRANSPARENT { fill } else { colours.muted };
        return (ground, colours.text);
    }
    let fill = if fill == Color32::TRANSPARENT { fill } else { mix(fill, colours.muted, MIX_DISABLED_FILL) };
    (fill, mix(text, colours.surface, MIX_DISABLED_TEXT))
}

/// Run `add` with egui's widget visuals in `variant`'s colours for each state (resting,
/// hovered, pressed, disabled), leaving the states themselves to egui; the following
/// controls keep their own look.
pub(crate) fn scoped<R>(ui: &mut Ui, variant: ButtonVariant, add: impl FnOnce(&mut Ui) -> R) -> R {
    let enabled = ui.is_enabled();
    let colours = Palette::of(ui);
    ui.scope(|ui| {
        let (fill, hover, pressed, text, border) = variant.colours(&colours);
        let (disabled_fill, disabled_text) = disabled_colours(&colours, fill, text);
        let secondary = variant == ButtonVariant::Secondary;
        let visuals = ui.visuals_mut();
        // egui picks the state for pointer, keyboard focus and activation.
        for (state, background, stroke) in [
            (&mut visuals.widgets.inactive, fill, colours.line(border)),
            (&mut visuals.widgets.hovered, hover, colours.line(if secondary { colours.border_strong } else { border })),
            (
                &mut visuals.widgets.active,
                pressed,
                colours.press_line(if secondary { colours.accent_ink } else { border }),
            ),
            (&mut visuals.widgets.noninteractive, disabled_fill, colours.line(colours.border)),
        ] {
            state.weak_bg_fill = if enabled { background } else { disabled_fill };
            state.bg_fill = state.weak_bg_fill;
            state.bg_stroke = if enabled {
                stroke
            } else if border == Color32::TRANSPARENT {
                Stroke::NONE
            } else {
                colours.line(colours.border)
            };
            state.fg_stroke = colours.line(if enabled { text } else { disabled_text });
            state.corner_radius = RADIUS.into();
            state.expansion = 0.0;
        }
        visuals.override_text_color = None;
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        add(ui)
    })
    .inner
}

/// Add `button` (any egui button: one with an image, a shortcut, a size of its own) in
/// `variant`'s colours.
pub fn styled(ui: &mut Ui, button: egui::Button<'_>, variant: ButtonVariant) -> Response {
    scoped(ui, variant, |ui| ui.add(button))
}

/// A button saying `text` in `variant`, at the controls' height.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn button(ui: &mut Ui, text: impl Into<String>, variant: ButtonVariant) -> Response {
    styled(ui, egui::Button::new(text.into()).min_size(Vec2::new(0.0, CONTROL_HEIGHT)), variant)
}

/// The page's main action, in the accent.
pub fn primary_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    button(ui, text, ButtonVariant::Primary)
}

/// Any other action.
pub fn secondary_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    button(ui, text, ButtonVariant::Secondary)
}

/// An action that removes or discards, outlined in red.
pub fn danger_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    button(ui, text, ButtonVariant::DangerOutline)
}

/// A [`button`] that takes clicks only while `enabled` (greyed out otherwise).
pub fn enabled_button(ui: &mut Ui, enabled: bool, text: impl Into<String>, variant: ButtonVariant) -> Response {
    ui.add_enabled_ui(enabled, |ui| button(ui, text, variant)).inner
}

/// A [`button`] with `icon` before its text, tinted as the text is (a tool bar's Run, a page's
/// New).
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn icon_text_button<'a>(
    ui: &mut Ui,
    icon: impl Into<ImageSource<'a>>,
    text: impl Into<String>,
    variant: ButtonVariant,
) -> Response {
    let text = text.into();
    let id = ui.id().with(("trellis-icon-text", &text));
    let atoms = (egui::Atom::custom(id, Vec2::splat(ICON_SIZE)), text);
    atom_button(ui, egui::Button::new(atoms).min_size(Vec2::new(0.0, CONTROL_HEIGHT)), id, icon.into(), variant, None)
}

/// Add `button` in `variant`'s colours and paint `icon` on its custom atom `id` in the text's
/// colour; the button reads `label` to a screen reader when given (an icon alone says nothing).
fn atom_button(
    ui: &mut Ui,
    button: egui::Button<'_>,
    id: egui::Id,
    icon: ImageSource<'_>,
    variant: ButtonVariant,
    label: Option<&str>,
) -> Response {
    scoped(ui, variant, |ui| {
        let shown = button.atom_ui(ui);
        let mark = shown.rect(id);
        let response = shown.response;
        if let Some(label) = label {
            let enabled = ui.is_enabled();
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        }
        if let Some(rect) = mark {
            let ink = ui.style().interact(&response).fg_stroke.color;
            icons::paint(ui.painter(), rect, icon, ink);
        }
        response
    })
}

/// A lower button in the small text, for small boxes over a canvas and the rows of a bar,
/// taking clicks only while `enabled`. Never broken over lines: in a row that wraps, one too
/// long for what is left goes to the next line whole ([`wrap_before`]).
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn compact_button(ui: &mut Ui, enabled: bool, text: impl Into<String>, variant: ButtonVariant) -> Response {
    let text = RichText::new(text.into()).size(SMALL_SIZE);
    compact(ui, enabled, &text, 0.0, |ui| {
        let button = egui::Button::new(text.clone()).wrap_mode(egui::TextWrapMode::Extend);
        styled(ui, button.min_size(Vec2::new(0.0, ROW_HEIGHT)), variant)
    })
}

/// A [`compact_button`] with `icon` before its words, tinted as they are: a tool row's Add row,
/// Run cell, where icons alone would look alike.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn compact_icon_text_button<'a>(
    ui: &mut Ui,
    enabled: bool,
    icon: impl Into<ImageSource<'a>>,
    text: impl Into<String>,
    variant: ButtonVariant,
) -> Response {
    let text = RichText::new(text.into()).size(SMALL_SIZE);
    let id = ui.id().with(("trellis-compact-icon-text", text.text()));
    let icon = icon.into();
    let room = ICON_SIZE + ui.spacing().icon_spacing;
    compact(ui, enabled, &text, room, |ui| {
        let atoms = (egui::Atom::custom(id, Vec2::splat(ICON_SIZE)), text.clone());
        let button = egui::Button::new(atoms).wrap_mode(egui::TextWrapMode::Extend);
        atom_button(ui, button.min_size(Vec2::new(0.0, ROW_HEIGHT)), id, icon, variant, None)
    })
}

/// Lay out a compact button showing `text` and `room` more (an icon) with `add`: whole on the
/// next line when the rest of a wrapped row is too short, a row high, taking clicks only while
/// `enabled`.
fn compact(ui: &mut Ui, enabled: bool, text: &RichText, room: f32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    // A label squeezed letter by letter into a column was unreadable. The
    // button is added in a scope of its own, which the row does not wrap: it is measured first.
    let galley = egui::WidgetText::from(text.clone()).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    wrap_before(ui, galley.size().x + room + 2.0 * ui.spacing().button_padding.x);
    ui.add_enabled_ui(enabled, |ui| {
        // egui holds a button to the controls' height at least: lowered here alone.
        ui.spacing_mut().interact_size.y = ROW_HEIGHT;
        add(ui)
    })
    .inner
}

/// In a row that wraps (`horizontal_wrapped`), go to the next line before a control `width`
/// wide that egui lays out in a scope of its own (a button, a combo box): the row never wraps
/// such a scope itself, so one too wide for what is left of the line would run past its right
/// edge. Nothing at the start of a line, or in a row that does not wrap.
pub fn wrap_before(ui: &mut Ui, width: f32) {
    let started = ui.cursor().min.x > ui.max_rect().min.x + 0.5;
    if ui.layout().main_wrap && started && ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
}

/// A framed button `size` showing only `icon`, tinted as `variant`'s text; `label` is its
/// accessible name (the caller adds a tooltip).
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn icon_button<'a>(
    ui: &mut Ui,
    icon: impl Into<ImageSource<'a>>,
    label: &str,
    variant: ButtonVariant,
    size: Vec2,
) -> Response {
    let id = ui.id().with(("trellis-icon-button", label));
    let button = egui::Button::new(egui::Atom::custom(id, Vec2::splat(ICON_SIZE))).min_size(size);
    atom_button(ui, button, id, icon.into(), variant, Some(label))
}

/// Describe and paint the frame of a frameless tool button over `rect`: switched on when `on`,
/// filled under the pointer or with the keyboard focus, which also rings it inside in the
/// accent. The ink its mark uses.
fn paint_action(ui: &Ui, rect: Rect, response: &Response, label: &str, on: bool) -> Color32 {
    let colours = Palette::of(ui);
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if on {
        ui.painter().rect_filled(rect, RADIUS, colours.accent_soft);
    }
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, RADIUS, colours.muted);
    }
    focus_ring_for(ui, response, rect.shrink(0.5));
    if !enabled {
        // Under high contrast egui's fade of the disabled `Ui` is the only one, which keeps
        // the mark readable (`Palette::disabled_alpha`).
        colours.by_contrast(mix(colours.text_muted, colours.surface, MIX_FAINT), colours.text_muted)
    } else if on || response.hovered() || response.has_focus() {
        colours.text
    } else {
        colours.text_muted
    }
}

/// The pointer over an enabled control is a hand.
fn hand(ui: &Ui, response: Response) -> Response {
    if ui.is_enabled() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A square, frameless button showing `icon`, filled under the pointer: the small actions of a
/// tool bar. `label` is its accessible name; the caller adds its tooltip.
pub fn icon_action<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str) -> Response {
    icon_action_lit(ui, icon, label, false)
}

/// An [`icon_action`] drawn as switched on when `on`: a find option (Aa), a panel shown.
pub fn icon_action_lit<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str, on: bool) -> Response {
    action(ui, icon.into(), label, on, ACTION_SIZE, ICON_SIZE)
}

/// A frameless `icon` `mark` square in a button `side` square, filled under the pointer, lit
/// when `on`, saying `label`.
fn action(ui: &mut Ui, icon: ImageSource<'_>, label: &str, on: bool, side: f32, mark: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let ink = paint_action(ui, rect, &response, label, on);
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(mark)), icon, ink);
    hand(ui, response)
}

/// An [`icon_action`] that takes clicks while `enabled` and says `hint` on hover, also while
/// disabled.
pub fn tool_button<'a>(ui: &mut Ui, enabled: bool, icon: impl Into<ImageSource<'a>>, hint: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| icon_action(ui, icon, hint)).inner.on_hover_text(hint).on_disabled_hover_text(hint)
}

/// A [`counted_action`]'s `counts` laid out in `ink`, in the captions' size.
fn counted_text(ui: &Ui, counts: &str, ink: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(counts.to_owned(), egui::FontId::proportional(crate::look::LABEL_SIZE), ink)
}

/// The width a [`counted_action`] showing `counts` takes.
pub fn counted_action_width(ui: &Ui, counts: &str) -> f32 {
    ACTION_SIZE - COUNTED_OVERLAP + counted_text(ui, counts, Color32::PLACEHOLDER).size().x + COUNTED_PADDING
}

/// An [`icon_action`] followed by short `counts` (a sync action's `↑1 ↓2`). Its accessible
/// name is `label` then `counts`; the caller adds its tooltip.
pub fn counted_action<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str, counts: &str) -> Response {
    let size = egui::vec2(counted_action_width(ui, counts), ACTION_SIZE);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let ink = paint_action(ui, rect, &response, &format!("{label} {counts}"), false);
    let square = Rect::from_min_size(rect.min, Vec2::splat(ACTION_SIZE));
    icons::paint(ui.painter(), Rect::from_center_size(square.center(), Vec2::splat(ICON_SIZE)), icon, ink);
    let text = counted_text(ui, counts, ink);
    let at = egui::pos2(square.right() - COUNTED_OVERLAP, rect.center().y - text.size().y / 2.0);
    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect)).galley(at, text, ink);
    hand(ui, response)
}

/// The × that closes a dialog or a panel: an [`icon_action`] showing the cross; `label` is its
/// accessible name and tooltip.
pub fn close_action(ui: &mut Ui, label: &str) -> Response {
    action(ui, Icon::Close.source(), label, false, ACTION_SIZE, ICON_SIZE).on_hover_text(label)
}

/// The ⋯ that opens a thing's menu (a card's, a row's): an [`icon_action`] showing three
/// dots; `label` names what it opens (accessible name and tooltip). Open the menu with
/// `egui::Popup::menu`.
pub fn more_action(ui: &mut Ui, label: &str) -> Response {
    action(ui, Icon::More.source(), label, false, ACTION_SIZE, ICON_SIZE).on_hover_text(label)
}

/// The × that dismisses a notice or removes a row's thing: small, frameless, filled under the
/// pointer; `hint` says what it does (tooltip and accessible name). True when clicked.
pub fn dismiss_button(ui: &mut Ui, hint: &str) -> bool {
    action(ui, Icon::Close.source(), hint, false, DISMISS_SIZE, ICON_SMALL).on_hover_text(hint).clicked()
}

/// A square button `height` tall showing `icon` in the muted text colour; `text` says what it
/// refreshes (tooltip and accessible name).
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn refresh<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str, height: f32) -> Response {
    let id = ui.id().with(("trellis-refresh", text));
    let shown =
        egui::Button::new(egui::Atom::custom(id, Vec2::splat(ICON_SIZE))).min_size(Vec2::splat(height)).atom_ui(ui);
    let mark = shown.rect(id);
    let response = shown.response;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
    if let Some(rect) = mark {
        icons::paint(ui.painter(), rect, icon, Palette::of(ui).text_muted);
    }
    response.on_hover_text(text)
}

/// `text` in the link colour, underlined under the pointer, that does something when clicked
/// (a summary's “Show full content”).
pub fn text_link(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui);
    let link = palette.accent_ink;
    let response =
        ui.add(egui::Label::new(RichText::new(text).color(link)).sense(Sense::click()).selectable(false).wrap());
    if response.hovered() {
        ui.painter().hline(response.rect.x_range(), response.rect.bottom(), palette.line(link));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;
