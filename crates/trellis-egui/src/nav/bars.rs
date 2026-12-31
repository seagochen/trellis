//! The buttons of an activity bar and the items of a status bar: what
//! a program puts in the bars its workbench draws (the bars themselves are the shell's).

use egui::{Color32, ImageSource, Rect, Response, Sense, Ui, Vec2};

use super::{badge, badge_width, name_line, name_width, paint_line};
use crate::feedback::{Spinner, SpinnerSize};
use crate::icons;
use crate::look::{
    ACTIVITY_SIZE, BADGE_HEIGHT, DisabledStyle, HEADLINE_SIZE, ICON_LARGE, ICON_SIZE, Ink, Palette, ROW_HEIGHT,
    SMALL_SIZE, SPACE_S, SPACE_XS, SPACE_XXS, VEIL_BAR,
};

/// What a status bar item stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusEmphasis {
    /// The bar's own colour: muted ink, a muted fill under the pointer.
    Plain,
    /// A bar in the accent (while debugging): ink on the accent, a veil under the pointer.
    OnAccent,
    /// Its own accent fill on the bar (the remote indicator), a veil over it under the pointer.
    Accent,
}

impl StatusEmphasis {
    /// The item's `(ink, fill at rest, fill under the pointer)`.
    fn colours(self, palette: &Palette) -> (Color32, Option<Color32>, Color32) {
        match self {
            StatusEmphasis::Plain => (palette.text_muted, None, palette.muted),
            StatusEmphasis::OnAccent => (palette.on_accent, None, palette.veil(VEIL_BAR)),
            StatusEmphasis::Accent => (palette.on_accent, Some(palette.accent), palette.veil(VEIL_BAR)),
        }
    }
}

/// An item of a status bar: `icon` and `text` (either may be missing) as tall as the bar,
/// filled under the pointer or focused as `emphasis` says. The caller adds its tooltip.
/// Disabled where the look has a [`DisabledStyle`], drawn in it on its background with a
/// dashed frame, its text italic.
pub fn status_item(ui: &mut Ui, icon: Option<ImageSource<'_>>, text: &str, emphasis: StatusEmphasis) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let (ink, fill, hover) = emphasis.colours(&palette);
    // Room for a fill, or for the dashed edge where the look may draw one: the same enabled
    // and disabled, so the bar does not shift.
    let framed = fill.is_some() || palette.disabled_style().is_some();
    let padding = if framed { SPACE_S } else { SPACE_XS };
    // Off the accent, which the disabled colours are not held against.
    let (ink, fill) = disabled.map_or((ink, fill), |style| (style.text, Some(style.background)));
    let galley = (!text.is_empty()).then(|| name_line(ui, text, SMALL_SIZE));
    let icon_width = if icon.is_some() { ICON_SIZE } else { 0.0 };
    let gap = if icon.is_some() && galley.is_some() { SPACE_XS } else { 0.0 };
    let text_width = if galley.is_some() { name_width(ui, text, SMALL_SIZE) } else { 0.0 };
    let width = padding * 2.0 + icon_width + gap + text_width;
    let height = ui.available_height().max(ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 0.0, hover);
    }
    if let Some(style) = disabled {
        style.paint_outline(ui.painter(), rect, 0.0);
    }
    let mut x = rect.left() + padding;
    if let Some(icon) = icon {
        let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
        icons::paint_raw(ui.painter(), at, icon, ink);
        x += ICON_SIZE + gap;
    }
    if let Some(galley) = galley {
        paint_line(ui, galley, x, rect, ink);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}

/// Work in progress in a status bar: a small [`Spinner`] as tall as the bar, in the ink
/// `emphasis` gives the bar's items (on the accent while debugging), so it reads wherever
/// [`status_item`] does; in a disabled part under high contrast, the disabled icon colour, as
/// every [`Spinner`]. It is not a control and answers no click. The caller adds its tooltip.
pub fn status_spinner(ui: &mut Ui, emphasis: StatusEmphasis) -> Response {
    let (ink, _, _) = emphasis.colours(&Palette::of(ui));
    let size = SpinnerSize::Small;
    let height = ui.available_height().max(ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size.side() + SPACE_XS * 2.0, height), Sense::hover());
    Spinner::new().size(size).ink(ink).paint_at(ui, rect);
    response
}

/// A button of an activity bar: `icon` (large) on a square as wide as the bar, the view shown
/// (`active`) marked by a bar at its left, a count (`badge`) at its lower right; `label` read
/// out. The caller adds its tooltip. Disabled where the look has a [`DisabledStyle`], drawn in
/// it with a dashed frame.
pub fn activity_item<'a>(
    ui: &mut Ui,
    icon: impl Into<ImageSource<'a>>,
    label: &str,
    badge: Option<usize>,
    active: bool,
) -> Response {
    activity_button(ui, (Mark::Icon(icon.into()), None), label, active, badge)
}

/// An [`activity_item`] whose icon is in an ink of its own, chosen or not: what it stands for is
/// on whichever view is shown (a connection made, in [`Ink::Accent`]). `label` says so too, never
/// the colour alone. Disabled where the look has a [`DisabledStyle`], drawn in it.
pub fn activity_item_inked(ui: &mut Ui, icon: (ImageSource<'_>, Ink), label: &str, active: bool) -> Response {
    let (icon, ink) = icon;
    activity_button(ui, (Mark::Icon(icon), Some(ink)), label, active, None)
}

/// An activity button marked by a short word instead of an icon, with the same hit area and
/// active mark; disabled, as an [`activity_item`], its word italic.
pub fn activity_text_item(ui: &mut Ui, mark: &str, label: &str, active: bool) -> Response {
    activity_button(ui, (Mark::Word(mark), None), label, active, None)
}

/// The foot of an activity bar: `items` ([`activity_item`]s) kept at the bar's bottom, the
/// first lowest, for what is no view (the program's settings). Called after the bar's other
/// buttons, with what is left of the bar; when that is less than a button, the items follow
/// the others instead of being drawn over them.
pub fn activity_foot<R>(ui: &mut Ui, items: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let up = ui.available_height() >= ACTIVITY_SIZE;
    let direction = if up { egui::Layout::bottom_up } else { egui::Layout::top_down };
    ui.with_layout(direction(egui::Align::Min), items)
}

/// What marks an activity button.
enum Mark<'a> {
    Icon(ImageSource<'a>),
    Word(&'a str),
}

/// An activity button's square, mark (in an ink of its own or the bar's), active bar and count.
fn activity_button(
    ui: &mut Ui,
    (mark, own): (Mark<'_>, Option<Ink>),
    label: &str,
    active: bool,
    count: Option<usize>,
) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ACTIVITY_SIZE), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    let lit = active || response.hovered() || response.has_focus();
    let (ink, bar_ink) = match disabled {
        Some(style) => {
            style.paint_outline(ui.painter(), rect, 0.0);
            (style.icon, style.icon)
        }
        None => {
            let ink = own.unwrap_or(if lit { Ink::Text } else { Ink::Muted });
            (ink.resolve(ui), palette.accent_ink)
        }
    };
    if active {
        let bar = Rect::from_min_size(rect.left_top(), egui::vec2(SPACE_XXS, rect.height()));
        ui.painter().rect_filled(bar, 0.0, bar_ink);
    }
    match mark {
        Mark::Icon(icon) => {
            icons::paint_raw(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(ICON_LARGE)), icon, ink)
        }
        Mark::Word(word) => {
            let galley = name_line(ui, word, HEADLINE_SIZE);
            let at = rect.center() - galley.size() / 2.0;
            ui.painter().galley(at, galley, ink);
        }
    }
    if let Some(count) = count.filter(|count| *count > 0) {
        let left = rect.right() - SPACE_S - badge_width(ui, count);
        badge(ui, left, rect.bottom() - SPACE_S - BADGE_HEIGHT / 2.0, count);
    }
    response
}
