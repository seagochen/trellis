//! Buttons in the look: a caller picks an action's appearance ([`ButtonVariant`]) and gives its
//! words and icon; the colours of each state, the sizes, the focus ring and the accessible name
//! are drawn here. Icons are Trellis's ([`crate::icons::Icon`]), or any [`ImageSource`] drawn in
//! white, tinted here.

use crate::icons::{self, Icon};
use crate::look::{
    ACTION_SIZE, COUNTED_OVERLAP, COUNTED_PADDING, Density, DisabledStyle, ICON_SIZE, ICON_SMALL, MIX_HOVER, MIX_PRESS,
    MIX_PRESS_STEP, Palette, RADIUS, SMALL_SIZE, SPACE_XXS, focus_ring_for, mix, press_from,
};
use egui::{Color32, ImageSource, IntoAtoms, Rect, Response, RichText, Sense, Ui, Vec2};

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
                colours.by_contrast(Color32::TRANSPARENT, colours.danger),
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

impl ButtonVariant {
    /// The ink of the keys after a button's words ([`Button::keys`]): the quieter text on the
    /// variants drawn on the surface, the words' own ink on a solid fill, where the quieter
    /// text would not read.
    fn keys_ink(self, colours: &Palette) -> Color32 {
        match self {
            Self::Secondary | Self::DangerOutline | Self::DangerGhost => colours.text_muted,
            Self::Primary | Self::Danger | Self::Success => self.colours(colours).3,
        }
    }
}

/// Run `add` with egui's widget visuals in `variant`'s colours for each state (resting,
/// hovered, pressed, disabled), leaving the states themselves to egui; the following
/// controls keep their own look. Disabled, every state is the resting one, which egui's fade
/// of the disabled `Ui` alone fades ([`Palette::disabled_alpha`]); where the look has a
/// [`DisabledStyle`] instead, every state is drawn in it with no edge: the caller dashes the
/// edge ([`outline`]).
fn scoped<R>(ui: &mut Ui, variant: ButtonVariant, add: impl FnOnce(&mut Ui) -> R) -> R {
    let enabled = ui.is_enabled();
    let colours = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    ui.scope(|ui| {
        let (fill, hover, pressed, text, border) = variant.colours(&colours);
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
            (&mut visuals.widgets.noninteractive, fill, colours.line(border)),
        ] {
            state.weak_bg_fill = if enabled { background } else { fill };
            state.bg_fill = state.weak_bg_fill;
            state.bg_stroke = if enabled { stroke } else { colours.line(border) };
            state.fg_stroke = colours.line(text);
            state.corner_radius = RADIUS.into();
            state.expansion = 0.0;
            if let Some(style) = disabled {
                state.weak_bg_fill = style.background;
                state.bg_fill = style.background;
                // As wide as ever, egui sizing the button by it, but unseen: the edge is dashed.
                state.bg_stroke = colours.line(Color32::TRANSPARENT);
                state.fg_stroke = colours.line(style.text);
            }
        }
        visuals.override_text_color = None;
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        add(ui)
    })
    .inner
}

/// A framed control's dashed edge while disabled where the look has a [`DisabledStyle`]:
/// told from an enabled one by more than colour.
pub(crate) fn outline(ui: &Ui, response: &Response) {
    if let Some(style) = DisabledStyle::of(ui) {
        style.paint_outline(ui.painter(), response.rect, f32::from(RADIUS));
    }
}

/// `text` as a control's words: italic while disabled where the look has a
/// [`DisabledStyle`].
pub(crate) fn words(ui: &Ui, text: impl Into<RichText>) -> RichText {
    let text = text.into();
    match DisabledStyle::of(ui) {
        Some(style) => style.words(text),
        None => text,
    }
}

/// A framed button's focus ring, a little outside its frame: inside, it would sink into the
/// pressed border egui draws for the button with the keyboard.
pub(crate) fn ring_outside(ui: &Ui, response: &Response) {
    focus_ring_for(ui, response, response.rect.expand(SPACE_XXS));
}

/// What a framed [`Button`] shows: words, with an icon before them or not, or an icon alone
/// with a name for screen readers.
enum Face<'a> {
    Words { text: String, icon: Option<ImageSource<'a>> },
    Icon { icon: ImageSource<'a>, label: String },
}

/// A framed button in the look, set up and then shown ([`Button::show`], or `ui.add`):
/// words in a [`ButtonVariant`] (secondary unless set), an icon before them, the keys of its
/// shortcut after them, compact for a tool row. The colours of each state, the sizes, the focus ring and the accessible name
/// are drawn here. The one-word shortcuts are [`primary_button`], [`secondary_button`] and
/// [`danger_button`]; the frameless buttons of a tool bar are [`IconAction`]s.
///
/// Disabled with the `Ui`. In a row that wraps (`horizontal_wrapped`) a compact one goes to
/// the next line whole when it does not fit ([`wrap_before`]); disable it there with
/// `ui.add_enabled(enabled, Button::new(..).compact())`, which keeps it in the row (the
/// button takes its disabled look from the look itself): [`layout::enabled`](crate::layout::enabled)
/// gives it a scope of its own, which starts at the row's cursor and which the row cannot
/// wrap.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui) {
/// use trellis_egui::controls::{Button, ButtonVariant};
/// use trellis_egui::icons::Icon;
/// if Button::new("Run").icon(Icon::Play).variant(ButtonVariant::Primary).show(ui).clicked() {
///     // Run it.
/// }
/// if Button::new("New instance").icon(Icon::Add).keys("N").show(ui).clicked() {
///     // Add an instance.
/// }
/// ui.add_enabled(false, Button::new("Retry").compact());
/// # }
/// ```
#[must_use = "a button shows nothing until `show`"]
pub struct Button<'a> {
    face: Face<'a>,
    variant: ButtonVariant,
    compact: bool,
    min_size: Option<Vec2>,
    keys: String,
}

impl<'a> Button<'a> {
    /// A button saying `text`, at the controls' height.
    pub fn new(text: impl Into<String>) -> Self {
        Self::of(Face::Words { text: text.into(), icon: None })
    }

    /// A button showing only `icon`, tinted as its variant's text, square at the controls'
    /// height unless sized; `label` is its accessible name (the caller adds a tooltip).
    pub fn icon_only(icon: impl Into<ImageSource<'a>>, label: impl Into<String>) -> Self {
        Self::of(Face::Icon { icon: icon.into(), label: label.into() })
    }

    fn of(face: Face<'a>) -> Self {
        Self { face, variant: ButtonVariant::Secondary, compact: false, min_size: None, keys: String::new() }
    }

    /// In `variant`'s look.
    pub fn variant(self, variant: ButtonVariant) -> Self {
        Self { variant, ..self }
    }

    /// With `icon` before its words, tinted as they are (a tool bar's Run, a page's New, a
    /// tool row's Add row, where icons alone would look alike); the icon itself for one
    /// made by [`Button::icon_only`].
    pub fn icon(self, icon: impl Into<ImageSource<'a>>) -> Self {
        let face = match self.face {
            Face::Words { text, .. } => Face::Words { text, icon: Some(icon.into()) },
            Face::Icon { label, .. } => Face::Icon { icon: icon.into(), label },
        };
        Self { face, ..self }
    }

    /// Lower, in the small text: for small boxes over a canvas and the rows of a bar. Never
    /// broken over lines: in a row that wraps, one too long for what is left goes to the next
    /// line whole ([`wrap_before`]).
    pub fn compact(self) -> Self {
        Self { compact: true, ..self }
    }

    /// With `keys` after its words, quieter (in the look's disabled colour while disabled where
    /// it has one): the shortcut that does the same, as people read it, already written
    /// ([`crate::shortcuts::keys_text`]). Shown only: the button registers no shortcut, which
    /// stays the program's to bind ([`crate::shortcuts`]). Part of the same button, one click
    /// target named by its words, the keys its keyboard shortcut to assistive technology, and
    /// measured with it, compact too, so nothing is cut; empty, nothing is added. A button
    /// showing only an icon ([`Button::icon_only`]) shows no keys: its tooltip says them.
    pub fn keys(self, keys: impl Into<String>) -> Self {
        Self { keys: keys.into(), ..self }
    }

    /// At least `size` (the controls' height, or a row's when compact, unless set).
    pub fn min_size(self, size: Vec2) -> Self {
        Self { min_size: Some(size), ..self }
    }

    /// Add it to `ui`. Its response: clicked when pressed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let density = Density::of(ui);
        let height = if self.compact { density.row_height() } else { density.control_height() };
        let icon_alone = matches!(self.face, Face::Icon { .. });
        let min_size = self.min_size.unwrap_or(if icon_alone { Vec2::splat(height) } else { Vec2::new(0.0, height) });
        if !self.compact {
            return self.add(ui, min_size);
        }
        let (words, room) = match &self.face {
            Face::Words { text, icon } => {
                let gap = ui.spacing().icon_spacing;
                let mark = if icon.is_some() { ICON_SIZE + gap } else { 0.0 };
                let keys = if self.keys.is_empty() { 0.0 } else { 2.0 * gap + text_width(ui, small(&self.keys)) };
                (small(text), mark + keys)
            }
            Face::Icon { .. } => (RichText::new(""), ICON_SIZE),
        };
        compact(ui, &words, room, |ui| self.add(ui, min_size))
    }

    /// Make the egui button for its face, at least `min_size`, and add it in its colours.
    fn add(self, ui: &mut Ui, min_size: Vec2) -> Response {
        let Self { face, variant, compact, keys, .. } = self;
        let sized = |text: &str| if compact { small(text) } else { RichText::new(text) };
        let made = |atoms| egui_button(atoms, min_size, compact);
        match face {
            Face::Words { text, icon } => {
                let mark = icon.map(|icon| {
                    let salt = if compact { "trellis-compact-icon-text" } else { "trellis-icon-text" };
                    (ui.id().with((salt, &text)), icon)
                });
                let mut atoms = egui::Atoms::default();
                if let Some((id, _)) = &mark {
                    atoms.push_right(egui::Atom::custom(*id, Vec2::splat(ICON_SIZE)));
                }
                atoms.push_right(words(ui, sized(&text)));
                if keys.is_empty() {
                    return atom_button(ui, made(atoms), mark, variant, None);
                }
                // Apart from the words by two gaps, at the right end of a button made wider.
                let ink = DisabledStyle::of(ui).map_or_else(|| variant.keys_ink(&Palette::of(ui)), |style| style.text);
                atoms.push_right(egui::Atom::grow());
                atoms.push_right(sized(&keys).color(ink));
                atom_button(ui, made(atoms), mark, variant, Some(Named { label: &text, keys: &keys }))
            }
            Face::Icon { icon, label } => {
                let id = ui.id().with(("trellis-icon-button", &label));
                let mark = egui::Atom::custom(id, Vec2::splat(ICON_SIZE));
                atom_button(
                    ui,
                    made(mark.into_atoms()),
                    Some((id, icon)),
                    variant,
                    Some(Named { label: &label, keys: "" }),
                )
            }
        }
    }
}

/// `text` in the small text of a compact button.
fn small(text: &str) -> RichText {
    RichText::new(text).size(SMALL_SIZE)
}

/// The width `text` takes on one line in a button.
fn text_width(ui: &Ui, text: RichText) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
        .size()
        .x
}

/// egui's button showing `atoms`, at least `min_size`; never broken over lines when `compact`.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
fn egui_button(atoms: egui::Atoms<'_>, min_size: Vec2, compact: bool) -> egui::Button<'_> {
    let button = egui::Button::new(atoms).min_size(min_size);
    if compact { button.wrap_mode(egui::TextWrapMode::Extend) } else { button }
}

impl egui::Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui)
    }
}

/// The page's main action, in the accent.
pub fn primary_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    Button::new(text).variant(ButtonVariant::Primary).show(ui)
}

/// Any other action.
pub fn secondary_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    Button::new(text).variant(ButtonVariant::Secondary).show(ui)
}

/// An action that removes or discards, outlined in red.
pub fn danger_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    Button::new(text).variant(ButtonVariant::DangerOutline).show(ui)
}

/// What a button says to assistive technology when its atoms alone would not: its `label`
/// (an icon alone says nothing; words with keys would say the keys too), and its `keys` as its
/// keyboard shortcut (none when empty).
struct Named<'t> {
    label: &'t str,
    keys: &'t str,
}

/// Add `button` in `variant`'s colours and paint the icon of `mark` on its custom atom in the
/// text's colour; named as `named` says when given.
fn atom_button(
    ui: &mut Ui,
    button: egui::Button<'_>,
    mark: Option<(egui::Id, ImageSource<'_>)>,
    variant: ButtonVariant,
    named: Option<Named<'_>>,
) -> Response {
    scoped(ui, variant, |ui| {
        let shown = button.atom_ui(ui);
        let mark = mark.and_then(|(id, icon)| Some((shown.rect(id)?, icon)));
        let response = shown.response;
        if let Some(Named { label, keys }) = named {
            let enabled = ui.is_enabled();
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
            if !keys.is_empty() {
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_keyboard_shortcut(keys));
            }
        }
        if let Some((rect, icon)) = mark {
            let ink = ui.style().interact(&response).fg_stroke.color;
            icons::paint_raw(ui.painter(), rect, icon, ink);
        }
        outline(ui, &response);
        ring_outside(ui, &response);
        response
    })
}

/// Lay out a compact button showing `text` and `room` more (an icon) with `add`: whole on the
/// next line when the rest of a wrapped row is too short, a row high.
fn compact(ui: &mut Ui, text: &RichText, room: f32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    // A label squeezed letter by letter into a column was unreadable. The
    // button is added in a scope of its own, which the row does not wrap: it is measured first.
    let galley = egui::WidgetText::from(text.clone()).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    wrap_before(ui, galley.size().x + room + 2.0 * ui.spacing().button_padding.x);
    ui.scope(|ui| {
        // egui holds a button to the controls' height at least: lowered here alone.
        ui.spacing_mut().interact_size.y = Density::of(ui).row_height();
        add(ui)
    })
    .inner
}

/// In a row that wraps (`horizontal_wrapped`), go to the next line before a control `width`
/// wide that egui lays out in a scope of its own (a button, a combo box): the row never wraps
/// such a scope itself, so one too wide for what is left of the line would run past its right
/// edge. Nothing at the start of a line, or in a row that does not wrap. Measured in `ui`
/// itself: inside a scope of the caller's ([`layout::enabled`](crate::layout::enabled),
/// `ui.scope`) it is always at the start of a line, and the row around it cannot be wrapped
/// from there; disable a control in such a row with `ui.add_enabled` instead.
pub fn wrap_before(ui: &mut Ui, width: f32) {
    let started = ui.cursor().min.x > ui.max_rect().min.x + 0.5;
    if ui.layout().main_wrap && started && ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
}

/// Describe and paint the frame of a frameless tool button over `rect`: switched on when `on`,
/// filled under the pointer or with the keyboard focus, which also rings it inside in the
/// accent; disabled, edged in dashes where the look has a [`DisabledStyle`]. The ink its mark
/// uses.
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
    if let Some(style) = DisabledStyle::of(ui) {
        style.paint_outline(ui.painter(), rect, f32::from(RADIUS));
        style.icon
    } else if !enabled {
        // egui's fade of the disabled `Ui` is its only one: the resting ink, faded once.
        colours.text_muted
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

/// A square, frameless button showing an icon, filled under the pointer: the small actions
/// of a tool bar. Set up, then shown ([`IconAction::show`]): switched on, followed by short
/// counts, saying its label on hover. The one-word shortcuts are [`icon_action`],
/// [`close_action`], [`more_action`] and [`dismiss_button`]. Disabled with the `Ui`
/// ([`layout::enabled`](crate::layout::enabled)).
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, match_case: bool) {
/// use trellis_egui::controls::IconAction;
/// use trellis_egui::icons::Icon;
/// if IconAction::new(Icon::MatchCase, "Match case").selected(match_case).tooltip().show(ui).clicked() {
///     // Toggle matching case.
/// }
/// # }
/// ```
#[must_use = "an icon action shows nothing until `show`"]
pub struct IconAction<'a> {
    icon: ImageSource<'a>,
    label: String,
    selected: bool,
    counts: Option<String>,
    tooltip: bool,
}

impl<'a> IconAction<'a> {
    /// An action showing `icon`; `label` is its accessible name (the caller adds its tooltip,
    /// or asks for one with [`IconAction::tooltip`]).
    pub fn new(icon: impl Into<ImageSource<'a>>, label: impl Into<String>) -> Self {
        Self { icon: icon.into(), label: label.into(), selected: false, counts: None, tooltip: false }
    }

    /// Drawn as switched on when `selected`: a find option (Aa), a panel shown.
    pub fn selected(self, selected: bool) -> Self {
        Self { selected, ..self }
    }

    /// Followed by short `counts` (a sync action's `↑1 ↓2`), as wide as
    /// [`counted_action_width`] says; its accessible name is its label then `counts`.
    pub fn counts(self, counts: impl Into<String>) -> Self {
        Self { counts: Some(counts.into()), ..self }
    }

    /// Says its label on hover, also while disabled with the `Ui`
    /// ([`layout::enabled`](crate::layout::enabled)): why it does nothing then is the label's
    /// to say.
    pub fn tooltip(self) -> Self {
        Self { tooltip: true, ..self }
    }

    /// Add it to `ui`. Its response: clicked when pressed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let Self { icon, label, selected, counts, tooltip } = self;
        let response = match counts {
            Some(counts) => counted(ui, icon, &label, &counts, selected),
            None => action(ui, icon, &label, selected),
        };
        if tooltip { response.on_hover_text(&label).on_disabled_hover_text(label) } else { response }
    }
}

/// A square, frameless button showing `icon`, filled under the pointer: the small actions of a
/// tool bar. `label` is its accessible name; the caller adds its tooltip. The rest of its
/// kind are made with [`IconAction`].
pub fn icon_action<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str) -> Response {
    action(ui, icon.into(), label, false)
}

/// A frameless `icon` in a tool button's square, filled under the pointer, lit when `on`,
/// saying `label`.
fn action(ui: &mut Ui, icon: ImageSource<'_>, label: &str, on: bool) -> Response {
    let side = Density::of(ui).action_size();
    sized_action(ui, icon, label, on, (side, ICON_SIZE))
}

/// [`action`] in a square of the given side, its icon `mark` square.
fn sized_action(ui: &mut Ui, icon: ImageSource<'_>, label: &str, on: bool, (side, mark): (f32, f32)) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let ink = paint_action(ui, rect, &response, label, on);
    icons::paint_raw(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(mark)), icon, ink);
    hand(ui, response)
}

/// An action's `counts` laid out in `ink`, in the captions' size.
fn counted_text(ui: &Ui, counts: &str, ink: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(counts.to_owned(), egui::FontId::proportional(crate::look::LABEL_SIZE), ink)
}

/// How far the counts start inside a button `side` square: a point after its icon
/// ([`COUNTED_OVERLAP`]), whatever the square's own margin.
fn counted_overlap(side: f32) -> f32 {
    COUNTED_OVERLAP + (side - ACTION_SIZE) / 2.0
}

/// The width an [`IconAction`] showing `counts` ([`IconAction::counts`]) takes.
pub fn counted_action_width(ui: &Ui, counts: &str) -> f32 {
    let side = Density::of(ui).action_size();
    side - counted_overlap(side) + counted_text(ui, counts, Color32::PLACEHOLDER).size().x + COUNTED_PADDING
}

/// A frameless `icon` action followed by `counts`, lit when `on`, saying `label` then `counts`.
fn counted(ui: &mut Ui, icon: ImageSource<'_>, label: &str, counts: &str, on: bool) -> Response {
    let side = Density::of(ui).action_size();
    let size = egui::vec2(counted_action_width(ui, counts), side);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let ink = paint_action(ui, rect, &response, &format!("{label} {counts}"), on);
    let square = Rect::from_min_size(rect.min, Vec2::splat(side));
    icons::paint_raw(ui.painter(), Rect::from_center_size(square.center(), Vec2::splat(ICON_SIZE)), icon, ink);
    let text = counted_text(ui, counts, ink);
    let at = egui::pos2(square.right() - counted_overlap(side), rect.center().y - text.size().y / 2.0);
    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect)).galley(at, text, ink);
    hand(ui, response)
}

/// The × that closes a dialog or a panel: an [`icon_action`] showing the cross; `label` is its
/// accessible name and tooltip.
pub fn close_action(ui: &mut Ui, label: &str) -> Response {
    action(ui, Icon::Close.source(), label, false).on_hover_text(label)
}

/// The ⋯ that opens a thing's menu (a card's, a row's): an [`icon_action`] showing three
/// dots; `label` names what it opens (accessible name and tooltip). Open the menu with
/// [`crate::nav::menu_popup`].
pub fn more_action(ui: &mut Ui, label: &str) -> Response {
    action(ui, Icon::More.source(), label, false).on_hover_text(label)
}

/// The × that dismisses a notice or removes a row's thing: small, frameless, filled under the
/// pointer; `hint` says what it does (tooltip and accessible name). Its response: clicked
/// when dismissed.
pub fn dismiss_button(ui: &mut Ui, hint: &str) -> Response {
    sized_action(ui, Icon::Close.source(), hint, false, (Density::of(ui).dismiss_size(), ICON_SMALL))
        .on_hover_text(hint)
}

#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;
