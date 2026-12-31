//! Picking one of a few views: a segmented control, a flow's steps, tabs with an optional
//! count (a page's tab bar and a panel's tabs, one tab now) and the editor's closable tabs.

use egui::{Color32, ImageSource, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use super::{badge, badge_width, faint, hover_fill, name_line, paint_line};
use crate::icons;
use crate::icons::Icon;
use crate::look::{
    BODY_SIZE, CARD_RADIUS, Density, DisabledStyle, ICON_SIZE, ICON_SMALL, Ink, Palette, RADIUS, SEGMENT_MIN_WIDTH,
    SPACE_M, SPACE_S, SPACE_XS, SPACE_XXS, STEP_MIN_WIDTH, TAB_MIN_WIDTH, VEIL_CLOSE,
};

/// One segment of a [`segmented`] control: a value, what it is called and, when it cannot be
/// picked now, why. A `(value, label)` pair converts into one.
pub struct Segment<T> {
    value: T,
    label: String,
    disabled: Option<String>,
}

impl<T> Segment<T> {
    /// A segment picking `value`, called `label`.
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self { value, label: label.into(), disabled: None }
    }

    /// Not to be picked now, `reason` saying why: on hover and to assistive technology.
    pub fn disabled(self, reason: impl Into<String>) -> Self {
        Self { disabled: Some(reason.into()), ..self }
    }
}

impl<T, S: Into<String>> From<(T, S)> for Segment<T> {
    fn from((value, label): (T, S)) -> Self {
        Self::new(value, label)
    }
}

/// A segmented control: a pill of `options` (each a [`Segment`], or a value and what it is
/// called), the one equal to `current` raised; the one clicked becomes `current`. Takes no
/// clicks while the `Ui` is disabled ([`layout::enabled`](crate::layout::enabled)), its edge
/// dashed and its words italic where the look has a [`DisabledStyle`]. A disabled segment
/// ([`Segment::disabled`]) alone is disabled the same way: it takes no click and no keyboard
/// focus, says its reason on hover and to assistive technology, and stays raised while it is
/// `current`, until another is picked. The segments' response, changed when a click changed
/// `current`.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, view: &mut u8, has_runs: bool) {
/// use trellis_egui::nav::{self, Segment};
/// let board = Segment::new(2, "Board");
/// let board = if has_runs { board } else { board.disabled("No runs to show yet") };
/// nav::segmented(ui, view, [Segment::new(0, "List"), Segment::new(1, "Grid"), board]);
/// nav::segmented(ui, view, [(0, "List"), (1, "Grid")]);
/// # }
/// ```
pub fn segmented<T: PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    options: impl IntoIterator<Item = impl Into<Segment<T>>>,
) -> Response {
    let palette = Palette::of(ui);
    let mut segments: Option<Response> = None;
    let mut picked = None;
    let pill = track(ui, &palette, |ui| {
        for option in options {
            let Segment { value, label, disabled } = option.into();
            let selected = value == *current;
            // A segment disabled while the group is not is dashed alone: the track dashes a
            // group disabled whole.
            let alone = ui.is_enabled();
            let response = match disabled {
                Some(reason) => {
                    crate::layout::enabled(ui, false, |ui| {
                        let response = segment(ui, &palette, &label, selected, alone);
                        ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(reason.as_str()));
                        response.on_disabled_hover_text(reason)
                    })
                    .inner
                }
                None => segment(ui, &palette, &label, selected, false),
            };
            if response.clicked() && !selected {
                picked = Some(value);
            }
            segments = Some(union(segments.take(), response));
        }
    });
    picked_response(segments.unwrap_or(pill), current, picked)
}

/// One segment saying `label`, raised when `selected`; in the look's [`DisabledStyle`] while
/// disabled where it has one, edged in dashes as well when it is disabled `alone` (the track
/// dashes the edge of a group disabled whole).
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
fn segment(ui: &mut Ui, palette: &Palette, label: &str, selected: bool, alone: bool) -> Response {
    let disabled = DisabledStyle::of(ui);
    let (fill, mut stroke) = raised(palette, selected);
    let text = segment_text(palette, label, selected, false);
    let text = match disabled {
        Some(style) => style.words(text),
        None => text,
    };
    let dashed = disabled.filter(|_| alone);
    if dashed.is_some() {
        stroke = Stroke::NONE;
    }
    let button = egui::Button::new(text)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(RADIUS)
        .min_size(Vec2::new(SEGMENT_MIN_WIDTH, Density::of(ui).control_height() - SPACE_XS));
    let response = ui.add(button);
    if let Some(style) = dashed {
        style.paint_outline(ui.painter(), response.rect, f32::from(RADIUS));
    }
    if ui.is_enabled() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// `response` joined to `all` so far: hovered, clicked or changed when any is.
fn union(all: Option<Response>, response: Response) -> Response {
    match all {
        Some(all) => all | response,
        None => response,
    }
}

/// `response`, `current` made `picked` and the response marked changed when one was.
fn picked_response<T>(mut response: Response, current: &mut T, picked: Option<T>) -> Response {
    if let Some(picked) = picked {
        *current = picked;
        response.mark_changed();
    }
    response
}

/// Each step's width in [`steps`], fitted to its strong label and scaled down proportionally
/// only when the sum exceeds `available`.
pub(super) fn step_widths<T>(ui: &Ui, steps: &[(T, impl AsRef<str>)], available: f32) -> Vec<f32> {
    let palette = Palette::of(ui);
    let mut widths: Vec<f32> = steps
        .iter()
        .map(|(_, label)| {
            let galley = egui::WidgetText::from(segment_text(&palette, label.as_ref(), true, false)).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            );
            (galley.size().x + SPACE_M * 2.0 + SPACE_XS).max(STEP_MIN_WIDTH)
        })
        .collect();
    let gaps = steps.len().saturating_sub(1) as f32 * SPACE_XXS;
    let budget = (available - gaps).max(0.0);
    let sum: f32 = widths.iter().sum();
    if sum > budget && sum > 0.0 {
        let scale = budget / sum;
        for width in &mut widths {
            *width *= scale;
        }
    }
    widths
}

/// The same pill showing where a flow is, not a way to jump: `faint` steps do not apply yet.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn steps<T: Copy + PartialEq>(ui: &mut Ui, current: T, steps: &[(T, impl AsRef<str>)], faint: impl Fn(T) -> bool) {
    let palette = Palette::of(ui);
    let available = (ui.available_width() - SPACE_XS).max(0.0);
    let widths = step_widths(ui, steps, available);
    track(ui, &palette, |ui| {
        for ((step, label), width) in steps.iter().zip(widths) {
            let selected = *step == current;
            let (fill, stroke) = raised(&palette, selected);
            let inner_width = (width - SPACE_M * 2.0).max(0.0);
            egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(RADIUS)
                .inner_margin(egui::Margin::symmetric(SPACE_M as i8, 0))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(inner_width, Density::of(ui).control_height() - SPACE_XS),
                        egui::Label::new(segment_text(&palette, label.as_ref(), selected, faint(*step)))
                            .selectable(false)
                            .truncate(),
                    );
                });
        }
    });
}

/// The pill segments and steps sit in; its response.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn track(ui: &mut Ui, palette: &Palette, add_contents: impl FnOnce(&mut Ui)) -> Response {
    // Under high contrast the track shows its edge too: dashed while disabled.
    let disabled = DisabledStyle::of(ui);
    let edge =
        if disabled.is_some() { Stroke::NONE } else { palette.by_contrast(Stroke::NONE, palette.line(palette.border)) };
    let response = egui::Frame::new()
        .fill(palette.muted)
        .stroke(edge)
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::same(SPACE_XXS as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_XXS;
                add_contents(ui);
            });
        })
        .response;
    if let Some(style) = disabled {
        style.paint_outline(ui.painter(), response.rect, f32::from(CARD_RADIUS));
    }
    response
}

/// The fill and border of a segment: raised when selected, else none.
fn raised(palette: &Palette, selected: bool) -> (Color32, Stroke) {
    let edge = palette.by_contrast(palette.border, palette.border_strong);
    if selected { (palette.surface, palette.line(edge)) } else { (Color32::TRANSPARENT, Stroke::NONE) }
}

/// A segment's label: strong when selected, fainter when `faint`.
fn segment_text(palette: &Palette, label: &str, selected: bool, faint_step: bool) -> RichText {
    let colour = if selected {
        palette.text
    } else if faint_step {
        faint(palette, palette.muted)
    } else {
        palette.text_muted
    };
    let text = RichText::new(label).color(colour);
    if selected { text.strong() } else { text }
}

/// A tab a control's height: `label`, softly filled in the accent while `selected`, with
/// `count` in a badge after it; outlined under the pointer, or chosen and focused from the
/// keyboard (a tab that keeps the focus of a click once another is chosen is not outlined).
/// Disabled where the look has a [`DisabledStyle`], drawn in it with a dashed underline and
/// its label italic.
pub fn tab(ui: &mut Ui, label: &str, count: Option<usize>, selected: bool) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let ink = match disabled {
        Some(style) => style.text,
        None if selected => palette.accent_ink,
        None => palette.text_muted,
    };
    let galley = name_line(ui, label, BODY_SIZE);
    let count = count.filter(|count| *count > 0);
    let badge_room = count.map_or(0.0, |count| badge_width(ui, count) + SPACE_XS);
    let width = SPACE_M + galley.size().x + badge_room + SPACE_M;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, Density::of(ui).control_height()), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label));
    if selected {
        ui.painter().rect_filled(rect, RADIUS, palette.accent_soft);
    }
    match disabled {
        Some(style) => {
            style.paint_underline(ui.painter(), rect);
        }
        None if selected => super::paint_chosen_underline(ui, rect),
        None => {}
    }
    crate::look::focus_ring_for(ui, &response, rect);
    if response.hovered() && !response.has_focus() {
        ui.painter().rect_stroke(rect, RADIUS, palette.line(palette.accent_ink), egui::StrokeKind::Inside);
    }
    let text_width = galley.size().x;
    paint_line(ui, galley, rect.left() + SPACE_M, rect, ink);
    if let Some(count) = count {
        badge(ui, rect.left() + SPACE_M + text_width + SPACE_XS, rect.center().y, count);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row of [`tab`]s, wrapping when narrow, one for each of `tabs`, a value and what it is
/// called; the one equal to `current` selected, the one clicked becomes `current`. Takes no
/// clicks while the `Ui` is disabled ([`layout::enabled`](crate::layout::enabled)). The tabs' response, changed when
/// a click changed `current`.
pub fn tab_bar<T: PartialEq, S: AsRef<str>>(
    ui: &mut Ui,
    current: &mut T,
    tabs: impl IntoIterator<Item = (T, S)>,
) -> Response {
    let mut all: Option<Response> = None;
    let mut picked = None;
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_XS;
        for (value, label) in tabs {
            let selected = value == *current;
            let response = tab(ui, label.as_ref(), None, selected);
            if response.clicked() && !selected {
                picked = Some(value);
            }
            all = Some(union(all.take(), response));
        }
    });
    picked_response(all.unwrap_or(row.response), current, picked)
}

/// What an editor tab shows.
pub struct EditorTab<'a> {
    /// The file's name.
    pub name: &'a str,
    /// The file's icon (the program's).
    pub icon: ImageSource<'a>,
    /// The icon's colour: a palette slot, a tone, a colour of the program's scheme (a file's
    /// kind) or data.
    pub tint: Ink,
    /// The tab shown in its pane.
    pub selected: bool,
    /// Whether its pane is the one chosen.
    pub pane_chosen: bool,
    /// It has changes not saved: a dot where its close button is.
    pub dirty: bool,
    /// Changed elsewhere as well as here: its name in the danger colour and, under high
    /// contrast, the danger tone's icon after it.
    pub conflict: bool,
}

/// What happened to an editor tab.
pub struct TabResponse {
    /// The whole tab's: a click shows it, a middle click closes it, a right click is its menu.
    pub response: Response,
    /// Its close button was clicked.
    pub close: bool,
}

/// An editor tab, a tab strip's height: its icon and name, then a close button that shows
/// while the tab is shown or under the pointer (always where it is tapped), or a dot when it has changes not saved; the
/// tab shown has the page's colour and a line along its top (the accent's while its pane is
/// chosen). Disabled, it neither shows its close button under the pointer nor closes; where
/// the look has a [`DisabledStyle`] it is drawn in it with a dashed underline, its name italic.
pub fn editor_tab(ui: &mut Ui, tab: &EditorTab<'_>) -> TabResponse {
    let palette = Palette::of(ui);
    let density = Density::of(ui);
    let disabled = DisabledStyle::of(ui);
    let ink = disabled.map_or_else(|| editor_tab_ink(&palette, tab), |style| style.text);
    let galley = name_line(ui, tab.name, BODY_SIZE);
    let conflict_mark = conflict_mark(&palette, tab);
    let mark_width = if conflict_mark.is_some() { SPACE_XS + ICON_SMALL } else { 0.0 };
    let name_width = galley.size().x + mark_width;
    let width = (SPACE_M + ICON_SIZE + SPACE_S + name_width + SPACE_XS + density.control_height()).max(TAB_MIN_WIDTH);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, density.title_height()), Sense::click());
    paint_editor_tab_ground(ui, rect, tab, response.hovered());
    if let Some(style) = disabled {
        // Above the line under the tabs, apart from it.
        style.paint_underline(ui.painter(), rect.shrink2(Vec2::new(SPACE_S, SPACE_XXS)));
    }
    let x = rect.left() + SPACE_M;
    let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
    icons::paint(ui.painter(), at, tab.icon.clone(), tab.tint);
    let name_right = x + ICON_SIZE + SPACE_S + galley.size().x;
    paint_line(ui, galley, x + ICON_SIZE + SPACE_S, rect, ink);
    if let Some(mark) = conflict_mark {
        let at = egui::pos2(name_right + SPACE_XS + ICON_SMALL / 2.0, rect.center().y);
        icons::paint_raw(ui.painter(), Rect::from_center_size(at, Vec2::splat(ICON_SMALL)), mark, ink);
    }
    let close_rect = Rect::from_center_size(
        egui::pos2(rect.right() - density.control_height() / 2.0, rect.center().y),
        Vec2::splat(density.dismiss_size()),
    );
    // A finger is never over a tab before it presses it: every tab shows its button.
    let over_tab = ui.is_enabled() && (density.is_touch() || ui.rect_contains_pointer(rect));
    let close = ui.interact(close_rect, response.id.with("close"), Sense::click());
    if close.hovered() {
        ui.painter().rect_filled(close_rect, RADIUS, palette.veil(VEIL_CLOSE));
    }
    let mark = Rect::from_center_size(close_rect.center(), Vec2::splat(ICON_SMALL));
    if tab.dirty && !close.hovered() {
        crate::icons::paint_raw(ui.painter(), mark, Icon::Dot, ink);
    } else if tab.selected || over_tab {
        crate::icons::paint_raw(ui.painter(), mark, Icon::Close, ink);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, tab.selected, tab.name));
    let shown = tab.selected || over_tab || tab.dirty;
    TabResponse { response, close: shown && close.clicked() }
}

/// The mark after an editor tab's name under high contrast when it is in conflict: the danger
/// tone's icon, so the conflict does not rest on the name's colour.
fn conflict_mark(palette: &Palette, tab: &EditorTab<'_>) -> Option<Icon> {
    crate::feedback::tone_icon(crate::look::Tone::Danger).filter(|_| tab.conflict && palette.is_high_contrast())
}

/// An editor tab's ink: danger on a conflict, the text colour when shown, muted otherwise.
fn editor_tab_ink(palette: &Palette, tab: &EditorTab<'_>) -> Color32 {
    if tab.conflict {
        palette.danger
    } else if tab.selected {
        palette.text
    } else {
        palette.text_muted
    }
}

/// An editor tab's fill, hover veil and borders: the line between tabs, the line under the
/// tabs not shown, the line over the tab shown.
fn paint_editor_tab_ground(ui: &Ui, rect: Rect, tab: &EditorTab<'_>, hovered: bool) {
    let palette = Palette::of(ui);
    let fill = if tab.selected { palette.page } else { palette.surface };
    ui.painter().rect_filled(rect, 0.0, fill);
    if !tab.selected && hovered {
        ui.painter().rect_filled(rect, 0.0, hover_fill(&palette));
    }
    let border = palette.line(palette.border);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), border);
    if tab.selected {
        let top = if tab.pane_chosen { palette.accent_ink } else { palette.border };
        ui.painter().hline(rect.x_range(), rect.top() + 0.5, palette.line(top));
    } else {
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, border);
    }
}
