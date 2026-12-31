//! Full-width surfaces in the look: cards, outlined boxes and wells (banners and callouts are
//! [`crate::feedback`]'s), a narrowed column, cards and sections that fold away, stat tiles, copyable text,
//! the fade over a scroll area with more below, and cards chosen by a click.

use egui::{Color32, Frame, ImageSource, InnerResponse, Response, RichText, Sense, Ui};

use crate::icons::Icon;
use crate::look::{
    BANNER_MARGIN, CARD_MARGIN, CARD_RADIUS, Density, DisabledStyle, Edge, FADE_HEIGHT, Fill, ICON_SIZE, ICON_SMALL,
    Ink, Palette, RADIUS, SMALL_SIZE, SPACE_M, SPACE_S, SPACE_XS, STAT_TILE_MIN_WIDTH, TITLE_SIZE, VEIL_HOVER,
};

/// The frame of a card: a surface with a soft border.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn card_frame(ui: &Ui) -> Frame {
    let palette = Palette::of(ui);
    Frame::new()
        .fill(palette.surface)
        .stroke(palette.line(palette.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(CARD_MARGIN)
}

/// A rounded box in a `fill` and `edge` the program picks (a palette slot, a tone, a colour
/// of its scheme), in `ui`'s theme: a question an agent waits on, a highlighted note. Its
/// border is the look's line, wider under high contrast like every other border.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn outlined_frame(ui: &Ui, fill: Fill, edge: Edge) -> Frame {
    let palette = Palette::of(ui);
    Frame::new()
        .fill(fill.resolve(ui))
        .stroke(palette.line(edge.resolve(ui)))
        .corner_radius(RADIUS)
        .inner_margin(BANNER_MARGIN)
}

/// A full-width sunken box for text people read or copy as is: JSON, a command, a fingerprint.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn well<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let palette = Palette::of(ui);
    let frame = Frame::new().fill(palette.muted).corner_radius(RADIUS).inner_margin(BANNER_MARGIN);
    framed(ui, frame, add_contents)
}

/// A frame that only gives room around its contents: no fill, no border, `margin` from the
/// look ([`COMPACT_MARGIN`](crate::look::COMPACT_MARGIN), [`STRIP_MARGIN`](crate::look::STRIP_MARGIN),
/// a `SPACE_*` step). Give it a palette fill when the room is painted (an editor's page).
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn inset(margin: egui::Margin) -> Frame {
    Frame::new().inner_margin(margin)
}

/// A card as wide as the space it is in, around `contents`.
pub fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    framed(ui, card_frame(ui), contents)
}

/// `frame` as wide as the space it is in, around `contents`.
pub fn framed<R>(ui: &mut Ui, frame: Frame, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        contents(ui)
    })
}

/// `contents` at most `width` points wide, leaving the rest of the row (a page's header
/// above it keeps the whole width).
pub fn narrow<R>(ui: &mut Ui, width: f32, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.scope(|ui| {
        ui.set_max_width(width.min(ui.available_width()));
        contents(ui)
    })
}

/// A card that folds away under its title, closed at first (a preferences group, a run's
/// parameters): the folding mark ([`crate::icons::paint_fold_before`]) then the title, and
/// `summary` in muted text beside it saying what is folded away (none without it); the whole
/// title row folds and unfolds it. `id_salt`, salted with `ui`'s id, keeps whether it is open:
/// cards with the same salt under different parents fold apart. Disabled, it does not fold,
/// and where the look has a [`DisabledStyle`] its title row is drawn in it, the title italic.
/// The card's response.
pub fn collapsible_card(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    title: &str,
    summary: Option<&str>,
    content: impl FnOnce(&mut Ui),
) -> InnerResponse<()> {
    let palette = Palette::of(ui);
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    card(ui, |ui| {
        let (rect, header) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).nav_row_height()), Sense::click());
        let open = state.is_open();
        header.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, title));
        if header.hovered() {
            ui.painter().rect_filled(rect, RADIUS, palette.veil(VEIL_HOVER));
        }
        let mark = if DisabledStyle::of(ui).is_some() { Ink::Disabled } else { Ink::Text };
        let text_left = crate::icons::paint_fold_before(ui.painter(), rect.left(), rect.center().y, !open, mark);
        let heading = ui.painter().layout_job(card_heading(ui, title, summary, &palette));
        let at = egui::pos2(text_left, rect.center().y - heading.size().y / 2.0);
        ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).galley(at, heading, palette.text);
        if header.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| {
            ui.add_space(SPACE_S);
            content(ui);
        });
    })
}

/// A [`collapsible_card`]'s title row: `title` in the buttons' text (in the look's
/// [`DisabledStyle`] where it has one), `summary` small and muted after it.
fn card_heading(ui: &Ui, title: &str, summary: Option<&str>, palette: &Palette) -> egui::text::LayoutJob {
    let mut heading = egui::text::LayoutJob::default();
    let font = ui.style().text_styles.get(&egui::TextStyle::Button).cloned().unwrap_or_default();
    let format = match DisabledStyle::of(ui) {
        Some(style) => style.text_format(font),
        None => egui::TextFormat { font_id: font, color: palette.text, ..Default::default() },
    };
    heading.append(title, 0.0, format);
    if let Some(summary) = summary {
        let format = egui::TextFormat {
            font_id: egui::FontId::proportional(SMALL_SIZE),
            color: palette.text_muted,
            ..Default::default()
        };
        heading.append(summary, SPACE_M, format);
    }
    heading
}

/// A section that folds away under `title` (a form's group, a log, extra options), made as
/// egui's collapsing header and built on as one (`id_salt`, `default_open`, `show`), its mark
/// the look's chevron (› folded, ⌄ open) instead of egui's filled triangle. Products make every
/// collapsing header here (clippy's `disallowed-methods` refuses egui's own).
#[expect(
    clippy::disallowed_methods,
    reason = "layout::collapsing itself: egui's CollapsingHeader given the look's chevron"
)]
pub fn collapsing(title: impl Into<egui::WidgetText>) -> egui::CollapsingHeader {
    egui::CollapsingHeader::new(title).icon(paint_fold_mark)
}

/// A [`collapsing`] header's mark at the header's left end (egui gives the icon's room centred
/// in the indent, which is the folding mark's [`FOLD_LEAD`](crate::look::FOLD_LEAD)): folded until more than half
/// open, in the header's ink.
fn paint_fold_mark(ui: &mut Ui, openness: f32, response: &Response) {
    let ink = ui.style().interact(response).fg_stroke.color;
    let left = response.rect.center().x - ui.spacing().indent / 2.0;
    crate::icons::paint_fold_before_raw(ui.painter(), left, response.rect.center().y, openness <= 0.5, ink);
}

/// A number people compare at a glance (a run's standard metrics): `value` large in a
/// bordered box, `label` small and muted above it.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn stat_tile(ui: &mut Ui, label: &str, value: &str) -> Response {
    let palette = Palette::of(ui);
    Frame::new()
        .stroke(palette.line(palette.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(BANNER_MARGIN)
        .show(ui, |ui| {
            ui.set_min_width(STAT_TILE_MIN_WIDTH);
            ui.vertical(|ui| {
                ui.label(RichText::new(label).small().color(palette.text_muted));
                ui.label(RichText::new(value).monospace().size(TITLE_SIZE));
            });
        })
        .response
}

/// `text` to copy as is (a command, a configuration) in a [`well`], under
/// its `title` with a Copy button. The response is the whole block's.
pub fn copy_block(ui: &mut Ui, title: &str, text: &str) -> Response {
    let response = ui
        .scope(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let copy = crate::words().text("trellis-copy");
                    if crate::controls::secondary_button(ui, copy).clicked() {
                        ui.ctx().copy_text(text.to_string());
                    }
                });
            });
            well(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(text).monospace()).wrap());
            });
        })
        .response;
    ui.add_space(SPACE_M);
    response
}

/// How far the content of a scroll area goes on below what it shows.
pub fn hidden_below(content: f32, offset: f32, shown: f32) -> f32 {
    (content - offset - shown).max(0.0)
}

/// Over the foot of a vertical scroll area with more below: the content fading into the
/// background and a down arrow, so a cut-off line reads as more to scroll to.
pub fn more_below<R>(ui: &Ui, output: &egui::scroll_area::ScrollAreaOutput<R>) {
    let rect = output.inner_rect;
    if hidden_below(output.content_size.y, output.state.offset.y, rect.height()) < 1.0 {
        return;
    }
    let fade = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - FADE_HEIGHT), rect.max);
    let background = ui.visuals().window_fill;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(fade.left_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(fade.right_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(fade.left_bottom(), background);
    mesh.colored_vertex(fade.right_bottom(), background);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    let painter = ui.painter_at(rect);
    painter.add(mesh);
    let centre = egui::pos2(fade.center().x, fade.bottom() - SPACE_S);
    let at = egui::Rect::from_center_size(centre, egui::Vec2::splat(ICON_SMALL));
    crate::icons::paint(&painter, at, Icon::ChevronDown, Ink::Muted);
}

/// A card that is chosen by a click (an environment, a model directory, a way to go on)
/// around `contents`: a click on it (not on its buttons, which stay on top) chooses it, its
/// border stronger under the pointer; `selected` is outlined in the accent. Disabled with the
/// `Ui` ([`enabled`](super::enabled)), it cannot be chosen, and its contents are disabled with
/// it; where the look has a [`DisabledStyle`] its edge is dashed. A card that cannot be chosen
/// while what it holds still works is a [`ChoiceCard`] made not selectable.
pub fn choice_card(ui: &mut Ui, selected: bool, contents: impl FnOnce(&mut Ui)) -> Response {
    ChoiceCard::new(selected).show(ui, contents)
}

/// A card chosen by a click, as [`choice_card`] draws it, set up and then shown
/// ([`ChoiceCard::show`]): selected or not, and selectable or not. One that is not selectable
/// cannot be chosen while what it holds stays usable (a choice not available here whose card
/// still has a link to why, or a field to fix it): it takes no click and no keyboard focus,
/// the pointer over it is no hand and its border does not strengthen. Nothing in it is
/// disabled or faded; where the look has a [`DisabledStyle`] its edge is dashed, a mark that
/// is not colour. Disabled with the `Ui` ([`enabled`](super::enabled)), it and its contents
/// are disabled together, selectable or not.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, chosen: &mut bool, ready: bool) {
/// use trellis_egui::{controls, layout};
/// let card = layout::ChoiceCard::new(*chosen).selectable(ready).show(ui, |ui| {
///     ui.label("Remote runner");
///     if !ready && controls::text_link(ui, "Set up a connection").clicked() {
///         // Open the connection settings.
///     }
/// });
/// if card.clicked() {
///     *chosen = true;
/// }
/// # }
/// ```
#[must_use = "a choice card shows nothing until `show`"]
pub struct ChoiceCard {
    selected: bool,
    selectable: bool,
}

impl ChoiceCard {
    /// A card outlined in the accent when `selected`, selectable.
    pub fn new(selected: bool) -> Self {
        Self { selected, selectable: true }
    }

    /// Chosen by a click or from the keyboard only when `selectable`; what it holds works
    /// either way.
    pub fn selectable(self, selectable: bool) -> Self {
        Self { selectable, ..self }
    }

    /// Add it around `contents`. Its response: clicked when chosen, never while it is not
    /// selectable or disabled.
    pub fn show(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui)) -> Response {
        let palette = Palette::of(ui);
        let choosable = self.selectable && ui.is_enabled();
        // A card that cannot be chosen, disabled or not selectable, is edged in dashes where the
        // look has a style for it; elsewhere it shows no hover and no hand, and nothing fades.
        let dashed = if choosable { None } else { palette.disabled_style() };
        let sense = if choosable { egui::Sense::click() } else { egui::Sense::hover() };
        let scoped = ui.scope_builder(egui::UiBuilder::new().sense(sense), |ui| {
            let hovered = choosable && ui.response().hovered();
            let mut frame = card_frame(ui);
            if self.selected {
                frame = frame.fill(palette.accent_soft).stroke(palette.emphasis_line(palette.accent_ink));
            } else if hovered {
                frame = frame.stroke(palette.line(palette.border_strong));
            }
            if dashed.is_some() {
                frame.stroke.color = Color32::TRANSPARENT;
            }
            let shown = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.style_mut().interaction.selectable_labels = false;
                contents(ui);
            });
            if let Some(style) = dashed {
                style.paint_outline(ui.painter(), shown.response.rect, f32::from(CARD_RADIUS));
            }
        });
        if choosable { scoped.response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { scoped.response }
    }
}

/// One of a few ways to go on, as a [`choice_card`]: `icon`, `title` in bold and what it
/// does (`about`) as a note below; disabled with the `Ui` ([`enabled`](super::enabled)), not
/// choosable and faded by egui's fade of the disabled `Ui` alone, as a button is, or drawn in
/// the look's [`DisabledStyle`] where it has one, its title italic. Clicked when chosen.
pub fn option_card<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, title: &str, about: &str) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let icon = icon.into();
    let (title, ink) = match disabled {
        Some(style) => (style.words(RichText::new(title).strong()), Ink::Disabled),
        None => (RichText::new(title).strong().color(palette.text), Ink::Accent),
    };
    choice_card(ui, false, |ui| {
        ui.horizontal(|ui| {
            ui.add(crate::icons::image(icon, ICON_SIZE, ink));
            ui.add_space(SPACE_XS);
            ui.vertical(|ui| {
                ui.label(title);
                crate::text::note(ui, about);
            });
        });
    })
}
