//! Small status tags, tinted with what they tag (a class's colour, a state's ink): whole,
//! cut to a width with the rest on hover, or wrapped inside a width. A tag writes in the ink
//! the look picks from its colour ([`Palette::tag_ink`]), which reads on its tint in every
//! theme, not in the colour itself.
//!
//! The colour is an [`Ink`]: a palette slot (a state: `Ink::Tone(Tone::Success)` …), a
//! colour the program declares in its scheme (`Ink::Custom`), or a data colour
//! (`Ink::Data`): a class's colour, as the program's data says it
//! ([`ClassColour`](crate::look::chart::ClassColour)), never a colour the program makes up.
//!
//! Where no widget is laid out (over a drawing, in a row painted by hand, in a button's
//! corner) [`paint_chip`] paints the same tag with a painter alone, outlined in its ink so it
//! stands apart from whatever is under it.
use std::sync::Arc;

use crate::look::{CHIP_ICON_GAP, CHIP_ICON_SIZE, CHIP_PAD_X, CHIP_PAD_Y, CHIP_RADIUS, Fill, Ink, Palette, TAG_MARGIN};
use crate::text::elided_galley_raw;
use egui::{Align2, Color32, Galley, ImageSource, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// The tinted background fill of a chip in `colour`, tuned for the active theme.
pub(crate) fn chip_fill(ui: &Ui, colour: Color32) -> Color32 {
    Palette::of(ui).tint(colour)
}

/// The ink of a chip's caption and icon in `colour` in the active theme.
fn chip_ink(ui: &Ui, colour: Color32) -> Color32 {
    Palette::of(ui).tag_ink(colour)
}

/// The frame of a small tag filled with `fill` in the theme `ui` is drawn in: a [`chip`], a
/// key cap.
pub fn tag_frame(ui: &Ui, fill: Fill) -> egui::Frame {
    tag_frame_raw(fill.resolve(ui))
}

/// [`tag_frame`] in a fill a part of Trellis works out itself.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn tag_frame_raw(fill: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).corner_radius(CHIP_RADIUS).inner_margin(TAG_MARGIN)
}

/// A small rounded tag, tinted with `colour`, with `icon` before its text: as tall as its
/// caption wherever it sits (a title bar's row included), never broken over lines (in a
/// narrow row it goes to the next one whole), read out as its text.
pub fn chip(ui: &mut Ui, text: impl Into<String>, colour: Ink, icon: Option<ImageSource<'_>>) -> Response {
    let colour = colour.hue(ui);
    let text = text.into();
    let font = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text.clone(), font, chip_ink(ui, colour));
    let response = paint_bounded(ui, galley, colour, icon, f32::INFINITY);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), &text));
    response
}

/// A [`chip`] bounded to `max_width`, its caption cut short with an ellipsis and shown whole on
/// hover when it does not fit.
pub fn chip_fitted(
    ui: &mut Ui,
    text: impl Into<String>,
    colour: Ink,
    icon: Option<ImageSource<'_>>,
    max_width: f32,
) -> Response {
    let colour = colour.hue(ui);
    let text = text.into();
    let max_width = max_width.max(0.0);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let ink = chip_ink(ui, colour);
    let natural = ui.painter().layout_no_wrap(text.clone(), font.clone(), ink);
    let max_text = (max_width - CHIP_PAD_X - icon_space(icon.is_some())).max(0.0);
    let truncated = natural.size().x > max_text + 0.5;
    let galley = if truncated { elided_galley_raw(ui.painter(), &text, max_text, font, ink) } else { natural };
    let response = paint_bounded(ui, galley, colour, icon, max_width);
    if truncated { response.on_hover_text(text) } else { response }
}

/// A [`chip`] whose caption wraps inside `max_width`, so a long one is never clipped at a
/// narrow container's edge.
pub fn chip_wrapped(
    ui: &mut Ui,
    text: impl Into<String>,
    colour: Ink,
    icon: Option<ImageSource<'_>>,
    max_width: f32,
) -> Response {
    let colour = colour.hue(ui);
    let max_width = max_width.max(0.0);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let text_width = (max_width - CHIP_PAD_X - icon_space(icon.is_some())).max(0.0);
    let job = egui::text::LayoutJob::simple(text.into(), font, chip_ink(ui, colour), text_width);
    let galley = ui.painter().layout_job(job);
    paint_bounded(ui, galley, colour, icon, max_width)
}

/// The width a leading icon and its gap take.
fn icon_space(icon: bool) -> f32 {
    if icon { CHIP_ICON_SIZE + CHIP_ICON_GAP } else { 0.0 }
}

/// A chip painted with `painter` alone, where no widget is laid out: over a drawing, in a row
/// painted by hand, in a button's corner. Tinted with `colour` as a [`chip`] is and outlined in
/// its ink, `icon` before its caption, it is placed inside `room` as `align` says (its left
/// middle for a row of tags, its bottom right for a corner) and is at most as wide as `room`,
/// the caption cut short with an ellipsis beyond. Its colours follow the theme of the
/// painter's context ([`Ink::resolve_ctx`]). Where it was painted ([`Rect::NOTHING`] for no
/// text or no room); it takes no input, so a program that wants a tooltip on it asks over that
/// rect.
pub fn paint_chip(
    painter: &Painter,
    room: Rect,
    align: Align2,
    text: &str,
    colour: Ink,
    icon: Option<ImageSource<'_>>,
) -> Rect {
    if text.is_empty() || !room.is_positive() {
        return Rect::NOTHING;
    }
    let ctx = painter.ctx();
    let palette = Palette::of_ctx(ctx);
    let hue = colour.hue_ctx(ctx);
    let ink = palette.tag_ink(hue);
    let font = egui::TextStyle::Small.resolve(&ctx.global_style());
    let max_text = (room.width() - CHIP_PAD_X - icon_space(icon.is_some())).max(0.0);
    let galley = elided_galley_raw(painter, text, max_text, font, ink);
    let rect = align.align_size_within_rect(chip_size(&galley, icon.is_some(), room.width()), room);
    let colours = Colours { fill: palette.tint(hue), ink, edge: Some(palette.line(ink)) };
    paint_at(painter, rect, galley, colours, icon);
    rect
}

/// The colours a chip is painted in: its tint, its caption's and icon's ink, and its edge
/// when it has one.
struct Colours {
    fill: Color32,
    ink: Color32,
    edge: Option<Stroke>,
}

/// The size of a chip holding `galley` after an icon (when `icon`), at most `max_width` across.
fn chip_size(galley: &Galley, icon: bool, max_width: f32) -> Vec2 {
    let min_height = if icon { CHIP_ICON_SIZE } else { 0.0 };
    Vec2::new(
        (CHIP_PAD_X + icon_space(icon) + galley.size().x).min(max_width),
        galley.size().y.max(min_height) + CHIP_PAD_Y,
    )
}

/// Allocate and paint a chip at most `max_width` wide holding `galley` after `icon`.
fn paint_bounded(
    ui: &mut Ui,
    galley: Arc<Galley>,
    colour: Color32,
    icon: Option<ImageSource<'_>>,
    max_width: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(chip_size(&galley, icon.is_some(), max_width), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let colours = Colours { fill: chip_fill(ui, colour), ink: chip_ink(ui, colour), edge: None };
    paint_at(&painter, rect, galley, colours, icon);
    response
}

/// Paint a chip at `rect` in `colours`: its tint, its edge, `icon` and `galley` after it, all
/// clipped to the chip.
fn paint_at(painter: &Painter, rect: Rect, galley: Arc<Galley>, colours: Colours, icon: Option<ImageSource<'_>>) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let edge = colours.edge.unwrap_or(Stroke::NONE);
    painter.rect(rect, f32::from(CHIP_RADIUS), colours.fill, edge, StrokeKind::Inside);
    let mut text_left = rect.left() + CHIP_PAD_X / 2.0;
    if let Some(icon) = icon {
        let at = egui::pos2(text_left + CHIP_ICON_SIZE / 2.0, rect.center().y);
        crate::icons::paint_raw(&painter, Rect::from_center_size(at, Vec2::splat(CHIP_ICON_SIZE)), icon, colours.ink);
        text_left += icon_space(true);
    }
    let text_top = rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(text_left, text_top), galley, colours.ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Tone;
    use crate::look::chart::ClassColour;
    use crate::testing::icon;

    /// A class's colour: red.
    const RED: Ink = Ink::Data(ClassColour::rgb(255, 0, 0));

    #[test]
    fn bounded_chips_keep_to_their_width_and_wrap_or_cut_their_caption() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                let long = "A caption far too long for the narrow column it sits in";
                let fitted = chip_fitted(ui, long, RED, Some(icon()), 80.0);
                assert!(fitted.rect.width() <= 80.0 + 0.5);
                let one_line = fitted.rect.height();
                let wrapped = chip_wrapped(ui, long, RED, None, 80.0);
                assert!(wrapped.rect.width() <= 80.0 + 0.5);
                assert!(wrapped.rect.height() > one_line, "wrapped over lines");
                let short = chip_fitted(ui, "ok", RED, None, 80.0);
                assert!(short.rect.width() < 80.0, "a short one keeps its size");
                let frame = tag_frame(ui, Fill::Muted);
                assert_eq!(frame.inner_margin, TAG_MARGIN);
            });
        }
    }

    /// A chip is as tall as a bounded chip with the same caption, whatever the row's controls'
    /// height, and centred on that row, in both themes.
    #[test]
    fn a_chip_is_as_tall_as_its_caption_not_a_control() {
        for theme in crate::look::Theme::ALL {
            let dark = theme.dark;
            let ctx = crate::testing::in_theme(theme);
            crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                let plain = chip(ui, "Object detection", RED, None);
                let bounded = chip_fitted(ui, "Object detection", RED, None, 400.0);
                assert!((plain.rect.height() - bounded.rect.height()).abs() < 0.5, "{plain:?} / {bounded:?}");
                assert!(plain.rect.height() < crate::look::CONTROL_HEIGHT, "dark {dark}: {:?}", plain.rect);
                // Centred on a row of controls, as in a title bar.
                ui.horizontal(|ui| {
                    let control = crate::controls::secondary_button(ui, "Name");
                    let tag = chip(ui, "Object detection", RED, None);
                    assert!((control.rect.center().y - tag.rect.center().y).abs() < 0.5, "{control:?} / {tag:?}");
                });
            });
        }
    }

    /// The text a chip paints reads on the fill it paints, whatever colour it is given (a
    /// fill slot, an ink, a class's colour through `data_colour`), in every theme: the chip
    /// picks its ink from the colour, it does not write in the colour itself.
    #[test]
    fn a_chip_s_text_reads_on_its_fill_in_every_theme() {
        for theme in crate::look::Theme::ALL {
            let palette = theme.palette();
            let ctx = crate::testing::in_theme(theme);
            let class = Ink::Data(ClassColour::rgba(240, 220, 40, 255));
            let tones = [Tone::Success, Tone::Warning, Tone::Danger].map(Ink::Tone);
            for colour in [Ink::Accent].into_iter().chain(tones).chain([class]) {
                let mut tag = Rect::NOTHING;
                let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                    tag = chip(ui, "needs review", colour, Some(icon())).rect;
                });
                let painted = crate::testing::shapes(&output.shapes);
                let fills = crate::testing::fills(&output.shapes);
                let fill = fills.iter().find(|(rect, _)| *rect == tag).map(|(_, fill)| *fill).expect("the chip's fill");
                let ink = painted
                    .iter()
                    .find_map(|shape| match shape {
                        egui::Shape::Text(text) => Some(text.galley.job.sections[0].format.color),
                        _ => None,
                    })
                    .expect("a caption");
                assert!(fill.is_opaque(), "{}: {fill:?}", theme.label());
                let ratio = crate::look::contrast_ratio(ink, fill);
                assert!(ratio >= palette.ink_floor(), "{}: {colour:?}: {ink:?} on {fill:?}: {ratio:.2}", theme.label());
            }
        }
    }

    /// A painted chip sits in its room as aligned, never wider than the room, its caption cut
    /// to fit; its caption and edge read on its tint in every theme, whatever its colour.
    #[test]
    fn a_painted_chip_is_placed_in_its_room_and_reads_in_every_theme() {
        let room = Rect::from_min_size(egui::pos2(100.0, 100.0), Vec2::new(120.0, 40.0));
        for theme in crate::look::Theme::ALL {
            let palette = theme.palette();
            let ctx = crate::testing::in_theme(theme);
            let class = Ink::Data(ClassColour::rgba(240, 220, 40, 255));
            let tones = [Tone::Success, Tone::Warning, Tone::Danger].map(Ink::Tone);
            for colour in [Ink::Accent, Ink::Muted].into_iter().chain(tones).chain([class]) {
                let mut placed = [Rect::NOTHING; 3];
                let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                    let painter = ui.painter();
                    placed[0] = paint_chip(painter, room, Align2::LEFT_CENTER, "main", colour, Some(icon()));
                    placed[1] = paint_chip(painter, room, Align2::RIGHT_BOTTOM, "Pro", colour, None);
                    placed[2] = paint_chip(painter, room, Align2::LEFT_TOP, "a branch name far too long", colour, None);
                });
                let [row, corner, cut] = placed;
                assert_eq!(row.left(), room.left(), "{}", theme.label());
                assert!((row.center().y - room.center().y).abs() < 0.01, "{}", theme.label());
                assert_eq!(corner.right_bottom(), room.right_bottom(), "{}", theme.label());
                let filled = room.width() - CHIP_PAD_X..=room.width();
                assert!(filled.contains(&cut.width()), "{}: cut to its room: {cut:?}", theme.label());
                for (rect, fill, edge) in
                    crate::testing::shapes(&output.shapes).iter().filter_map(|shape| match shape {
                        egui::Shape::Rect(chip) => Some((chip.rect, chip.fill, chip.stroke)),
                        _ => None,
                    })
                {
                    assert!(placed.contains(&rect), "{}: {rect:?}", theme.label());
                    assert!(fill.is_opaque(), "{}: {fill:?}", theme.label());
                    assert_eq!(edge.width, palette.line_width(), "{}", theme.label());
                    let ratio = crate::look::contrast_ratio(edge.color, fill);
                    assert!(ratio >= palette.ink_floor(), "{}: {colour:?}: edge {ratio:.2}", theme.label());
                }
                for shape in crate::testing::shapes(&output.shapes) {
                    if let egui::Shape::Text(text) = shape {
                        assert!(text.galley.size().x <= room.width() - CHIP_PAD_X, "{}: cut to fit", theme.label());
                        let ink = text.galley.job.sections[0].format.color;
                        let fill = palette.tint(colour.hue_ctx(&ctx));
                        let ratio = crate::look::contrast_ratio(ink, fill);
                        assert!(ratio >= palette.ink_floor(), "{}: {colour:?}: {ratio:.2}", theme.label());
                    }
                }
            }
        }
    }

    /// No text, or no room, paints nothing.
    #[test]
    fn a_painted_chip_without_text_or_room_is_nothing() {
        let ctx = crate::testing::themed(false);
        let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let room = Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(40.0));
            assert_eq!(paint_chip(ui.painter(), room, Align2::LEFT_TOP, "", RED, None), Rect::NOTHING);
            assert_eq!(paint_chip(ui.painter(), Rect::NOTHING, Align2::LEFT_TOP, "x", RED, None), Rect::NOTHING);
        });
        assert!(crate::testing::texts(&output.shapes).is_empty());
    }

    #[test]
    fn theme_tint_and_icon_spacing_match_bounded_chips() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for dark in [true, false] {
                ui.visuals_mut().dark_mode = dark;
                let ink = Ink::Data(ClassColour::rgb(255, 255, 255));
                assert_eq!(chip_fill(ui, ink.hue(ui)), Palette::of(ui).tint(Color32::WHITE));
                ui.horizontal(|ui| {
                    let plain = chip(ui, "A", ink, None);
                    let with_icon = chip(ui, "A", ink, Some(icon()));
                    assert!((with_icon.rect.width() - plain.rect.width() - CHIP_ICON_SIZE - CHIP_ICON_GAP).abs() < 0.5);
                });
            }
        });
        output.textures_delta.clear();
    }
}
