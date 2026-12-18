//! What is drawn over a thumbnail or a picture: corner status badges,
//! single-line bottom bars, bottom bars with an action pill, and multi-line caption bars.
//! Every one draws from the look's overlay tokens so badge contrast, font size (>= 12 pt for
//! CJK legibility) and backdrop stay uniform; a badge's colours are its tone's solid pair
//! ([`Tone::solid`]).

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Id, ImageSource, Painter, Pos2, Rect, Response, Sense, StrokeKind, Ui, Vec2};

use crate::look::{
    OVERLAY_BACKDROP, OVERLAY_BAR_HEIGHT, OVERLAY_RADIUS, OVERLAY_SIZE, OVERLAY_TEXT, Palette, SPACE_XS, Tone,
};
/// Inset of a corner status badge from the image edges.
const BADGE_INSET: f32 = SPACE_XS;
/// Inner horizontal and vertical padding of a corner status badge.
const BADGE_PAD: Vec2 = Vec2::new(6.0, 2.0);
/// Gap between a badge's icon and its text.
const BADGE_ICON_GAP: f32 = 4.0;
/// Horizontal padding of text inside a single-line overlay bar.
const BAR_PAD_X: f32 = 6.0;
/// Inner padding of an interactive pill inside an overlay action bar.
const PILL_PAD: Vec2 = Vec2::new(5.0, 1.5);
/// Right inset and minimum vertical margin of a pill inside an overlay action bar.
const PILL_INSET: f32 = 2.0;
/// Minimum horizontal gap between left-aligned text and the right-aligned pill.
const PILL_GAP: f32 = 4.0;
/// Maximum fraction of a picture's height a wrapped caption bar may cover.
const CAPTION_SHARE: f32 = 0.4;
/// Opacity of a badge's ink-tinted border for separation over light or dark photos.
const BADGE_BORDER_ALPHA: u8 = 56;

/// A tone's subtle inside outline, tinted by its own ink so dark fills stay distinct on dark
/// photos and bright fills on light photos.
fn border(tone: Tone, palette: &Palette) -> Color32 {
    let (_, ink) = tone.solid(palette);
    ink.gamma_multiply_u8(BADGE_BORDER_ALPHA)
}

/// Corner of an image rect where a status badge sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayCorner {
    /// Top-left corner of the image.
    TopLeft,
    /// Top-right corner of the image.
    TopRight,
}

/// Optional right-aligned pill inside an [`overlay_action_bar`].
pub struct OverlayBarAction<'a> {
    /// Stable egui interaction id for the pill.
    pub id: Id,
    /// Pill label text.
    pub text: &'a str,
    /// Whether clicking the pill triggers an action; false draws a quiet neutral pill.
    pub clickable: bool,
    /// Optional tooltip shown while hovering the pill.
    pub hover_text: Option<&'a str>,
}

/// Draw a rounded status badge inside `rect` at `corner`, clipped and truncated
/// with an ellipsis if the text would exceed the image width. Returns the painted
/// badge rect (or [`Rect::NOTHING`] when empty).
pub fn overlay_badge(ui: &Ui, rect: Rect, corner: OverlayCorner, text: &str, tone: Tone) -> Rect {
    overlay_badge_with_icon(ui, rect, corner, text, tone, None)
}

/// [`overlay_badge`] with an optional `icon` before the text (a padlock on a
/// plan's badge), drawn [`OVERLAY_SIZE`] square in the tone's ink so it
/// keeps the badge's contrast.
pub fn overlay_badge_with_icon(
    ui: &Ui,
    rect: Rect,
    corner: OverlayCorner,
    text: &str,
    tone: Tone,
    icon: Option<ImageSource<'_>>,
) -> Rect {
    if text.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return Rect::NOTHING;
    }
    let palette = Palette::of(ui);
    let (fill, ink) = tone.solid(&palette);
    let painter = ui.painter_at(rect);
    let icon_room = if icon.is_some() { OVERLAY_SIZE + BADGE_ICON_GAP } else { 0.0 };
    let max_outer = (rect.width() - 2.0 * BADGE_INSET).max(1.0);
    let max_text = (max_outer - 2.0 * BADGE_PAD.x - icon_room).max(1.0);
    let galley = single_line_galley(&painter, text, max_text, ink);
    let size = Vec2::new(
        (galley.size().x + icon_room + 2.0 * BADGE_PAD.x).min(max_outer),
        galley.size().y.max(if icon.is_some() { OVERLAY_SIZE } else { 0.0 }) + 2.0 * BADGE_PAD.y,
    );
    let min = match corner {
        OverlayCorner::TopLeft => Pos2::new(rect.min.x + BADGE_INSET, rect.min.y + BADGE_INSET),
        OverlayCorner::TopRight => {
            Pos2::new((rect.max.x - size.x - BADGE_INSET).max(rect.min.x + BADGE_INSET), rect.min.y + BADGE_INSET)
        }
    };
    let badge = Rect::from_min_size(min, size);
    painter.rect(badge, OVERLAY_RADIUS, fill, palette.line(border(tone, &palette)), StrokeKind::Inside);
    if let Some(icon) = icon {
        let at = Rect::from_min_size(
            Pos2::new(badge.min.x + BADGE_PAD.x, badge.center().y - OVERLAY_SIZE / 2.0),
            Vec2::splat(OVERLAY_SIZE),
        );
        crate::icons::paint(ui.painter(), at.intersect(badge), icon, ink);
    }
    let pos = Pos2::new(badge.min.x + BADGE_PAD.x + icon_room, badge.center().y - galley.size().y / 2.0);
    painter.with_clip_rect(badge.intersect(painter.clip_rect())).galley(pos, galley, ink);
    badge
}

/// Draw a single-line bottom caption bar inside `rect` with [`OVERLAY_BACKDROP`]
/// and ellipsis-truncated white text. Returns the painted bar rect, or `None`
/// when `text` or `rect` is empty.
pub fn overlay_bar(painter: &Painter, rect: Rect, text: &str) -> Option<Rect> {
    if text.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let band = bottom_band(rect, OVERLAY_BAR_HEIGHT);
    let clipped = painter.with_clip_rect(band.intersect(painter.clip_rect()));
    clipped.rect_filled(band, 0.0, OVERLAY_BACKDROP);
    let max_width = (band.width() - 2.0 * BAR_PAD_X).max(1.0);
    let galley = single_line_galley(&clipped, text, max_width, OVERLAY_TEXT);
    let pos = Pos2::new(band.min.x + BAR_PAD_X, band.center().y - galley.size().y / 2.0);
    clipped.galley(pos, galley, OVERLAY_TEXT);
    Some(band)
}

/// Draw a single-line bottom overlay bar inside `rect` with left-aligned `text`
/// and an optional right-aligned interactive pill. Returns the pill's response
/// when `action` is set.
pub fn overlay_action_bar(
    ui: &mut Ui,
    rect: Rect,
    text: &str,
    action: Option<OverlayBarAction<'_>>,
) -> Option<Response> {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let band = bottom_band(rect, OVERLAY_BAR_HEIGHT);
    let painter = ui.painter_at(band);
    painter.rect_filled(band, 0.0, OVERLAY_BACKDROP);
    let Some(action) = action else {
        if !text.is_empty() {
            let max_width = (band.width() - 2.0 * BAR_PAD_X).max(1.0);
            let galley = single_line_galley(&painter, text, max_width, OVERLAY_TEXT);
            let pos = Pos2::new(band.min.x + BAR_PAD_X, band.center().y - galley.size().y / 2.0);
            painter.galley(pos, galley, OVERLAY_TEXT);
        }
        return None;
    };
    let palette = Palette::of(ui);
    let tone = if action.clickable { Tone::Info } else { Tone::Muted };
    let (rest_fill, ink) = tone.solid(&palette);
    let max_pill_outer = (band.width() * 0.62).max(40.0).min((band.width() - 2.0 * PILL_INSET).max(1.0));
    let max_pill_text = (max_pill_outer - 2.0 * PILL_PAD.x).max(1.0);
    let pill_galley = single_line_galley(&painter, action.text, max_pill_text, ink);
    let pill_size = Vec2::new(
        (pill_galley.size().x + 2.0 * PILL_PAD.x).min(max_pill_outer),
        (pill_galley.size().y + 2.0 * PILL_PAD.y).min((band.height() - 2.0 * PILL_INSET).max(1.0)),
    );
    let pill = Rect::from_min_size(
        Pos2::new(band.max.x - pill_size.x - PILL_INSET, band.center().y - pill_size.y / 2.0),
        pill_size,
    );
    if !text.is_empty() {
        let left_width = pill.min.x - band.min.x - BAR_PAD_X - PILL_GAP;
        if left_width > 1.0 {
            let left_galley = single_line_galley(&painter, text, left_width, OVERLAY_TEXT);
            let pos = Pos2::new(band.min.x + BAR_PAD_X, band.center().y - left_galley.size().y / 2.0);
            let left_clip = Rect::from_min_max(band.min, Pos2::new(pill.min.x - PILL_GAP, band.max.y));
            painter.with_clip_rect(left_clip.intersect(painter.clip_rect())).galley(pos, left_galley, OVERLAY_TEXT);
        }
    }
    let sense = if action.clickable { Sense::click() } else { Sense::hover() };
    let mut response = ui.interact(pill, action.id, sense);
    let fill = if action.clickable && response.hovered() { palette.accent_hover } else { rest_fill };
    painter.rect(pill, OVERLAY_RADIUS, fill, palette.line(border(tone, &palette)), StrokeKind::Inside);
    let text_pos = Pos2::new(pill.min.x + PILL_PAD.x, pill.center().y - pill_galley.size().y / 2.0);
    painter.with_clip_rect(pill.intersect(painter.clip_rect())).galley(text_pos, pill_galley, ink);
    if action.clickable {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if let Some(hint) = action.hover_text {
        response = response.on_hover_text(hint);
    }
    Some(response)
}

/// Draw a wrapped caption bar over the foot of `shown`, using
/// [`OVERLAY_BACKDROP`] and [`OVERLAY_TEXT`], clamped to at least
/// [`OVERLAY_SIZE`] and at most `CAPTION_SHARE` of the picture's height.
/// Returns the painted bar rect, or `None` when `caption` or `shown` is empty.
pub fn overlay_caption_bar(painter: &Painter, shown: Rect, caption: &str, size: f32) -> Option<Rect> {
    let caption = caption.trim();
    if caption.is_empty() || shown.width() <= 0.0 || shown.height() <= 0.0 {
        return None;
    }
    let size = size.max(OVERLAY_SIZE);
    let pad = (size * 0.6).round();
    let mut job = egui::text::LayoutJob::simple(
        caption.to_string(),
        FontId::proportional(size),
        OVERLAY_TEXT,
        (shown.width() - 2.0 * pad).max(1.0),
    );
    job.wrap.max_rows = caption_rows(shown.height(), size);
    let galley = painter.layout_job(job);
    let band = bottom_band(shown, galley.size().y + 2.0 * pad);
    let clipped = painter.with_clip_rect(band.intersect(painter.clip_rect()));
    clipped.rect_filled(band, 0.0, OVERLAY_BACKDROP);
    clipped.galley(band.min + Vec2::splat(pad), galley, OVERLAY_TEXT);
    Some(band)
}

/// Single-line text laid out at [`OVERLAY_SIZE`] and truncated with an ellipsis at `max_width`.
fn single_line_galley(painter: &Painter, text: &str, max_width: f32, ink: Color32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat::simple(FontId::proportional(OVERLAY_SIZE), ink),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    painter.layout_job(job)
}

/// Maximum rows of `size`-point caption text over a picture `height` tall: at least one.
fn caption_rows(height: f32, size: f32) -> usize {
    ((height * CAPTION_SHARE / (size * 1.3)).floor() as usize).max(1)
}

/// The band `height` tall at the foot of `shown`, never above its top edge.
fn bottom_band(shown: Rect, height: f32) -> Rect {
    Rect::from_min_max(Pos2::new(shown.min.x, (shown.max.y - height).max(shown.min.y)), shown.max)
}
