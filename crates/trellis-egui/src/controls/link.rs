//! Links in the look: words in the link ink that do something when clicked (open a page,
//! follow an address, show more). Every link of Trellis is drawn here, so they all read alike:
//! underlined always (a link in a sentence is told from its words by more than colour), the
//! pointer a hand over them, faint and inert while the [`Ui`] is disabled, reached with Tab
//! (ringed as every focusable part is) and said as a link to a screen reader.

use egui::{Color32, ImageSource, Rect, Response, RichText, Sense, Ui, Vec2};

use crate::icons;
use crate::look::{DisabledStyle, ICON_SIZE, MIX_FAINT, Palette, ROW_HEIGHT, SPACE_S, SPACE_XXS, focus_ring_for};

/// `text` as a link, as tall as its line: a summary's “Show full content”, a link in a
/// paragraph (set in the text's size and style the [`RichText`] gives; its colour is the
/// link's). Never broken over lines: a caller that wraps a long link sets each piece.
pub fn text_link(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    paint_link(ui, None, text.into(), 0.0)
}

/// `icon` then `text` as a link, a row high: a start page's New file, a list's More.
pub fn icon_link<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str) -> Response {
    paint_link(ui, Some(icon.into()), RichText::new(text), ROW_HEIGHT)
}

/// The ink a link is drawn in: the accent's, faint while disabled ([`Palette::faint`]), or
/// the look's [`DisabledStyle`] where it has one.
fn link_ink(ui: &Ui) -> Color32 {
    let palette = Palette::of(ui);
    match DisabledStyle::of(ui) {
        Some(style) => style.text,
        None if ui.is_enabled() => palette.accent_ink,
        None => palette.faint(palette.accent_ink, palette.page, MIX_FAINT),
    }
}

/// A link of `text` after `icon` (if any), at least `height` tall, the text centred on it and
/// underlined.
fn paint_link(ui: &mut Ui, icon: Option<ImageSource<'_>>, text: RichText, height: f32) -> Response {
    let ink = link_ink(ui);
    let said = text.text().to_owned();
    let galley = egui::WidgetText::from(crate::controls::button::words(ui, text.color(ink))).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let lead = if icon.is_some() { ICON_SIZE + SPACE_S } else { 0.0 };
    let size = Vec2::new(lead + galley.size().x, galley.size().y.max(height));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if let Some(icon) = icon {
        let at =
            Rect::from_center_size(egui::pos2(rect.left() + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
        icons::paint_raw(ui.painter(), at, icon, ink);
    }
    let text_rect =
        Rect::from_min_size(egui::pos2(rect.left() + lead, rect.center().y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(text_rect.min, galley, ink);
    ui.painter().hline(text_rect.x_range(), text_rect.bottom(), Palette::of(ui).line(ink));
    // Round the words with a little room: the ring does not cross the underline.
    focus_ring_for(ui, &response, rect.expand(SPACE_XXS));
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, enabled, &said));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Theme;
    use crate::testing::{click, frame_ctx, in_theme};
    use egui::Event;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// A link's underline in `shapes`: a line in `ink` along a rect's bottom.
    fn underlined(shapes: &[egui::epaint::ClippedShape], ink: Color32) -> bool {
        crate::testing::shapes(shapes)
            .into_iter()
            .any(|shape| matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == ink))
    }

    #[test]
    fn a_link_is_underlined_in_the_link_ink_and_clicks_in_every_theme() {
        for theme in Theme::ALL {
            let ctx = in_theme(theme);
            let palette = theme.palette();
            let rect = std::cell::Cell::new(Rect::NOTHING);
            let clicked = std::cell::Cell::new(false);
            let run = |events: Vec<Event>| {
                frame_ctx(&ctx, events, |ui| {
                    let link = text_link(ui, "Show more");
                    rect.set(link.rect);
                    clicked.set(clicked.get() | link.clicked());
                })
            };
            let output = run(Vec::new());
            assert!(underlined(&output.shapes, palette.accent_ink), "{}: underlined at rest", theme.name());
            for event in click(rect.get().center()) {
                run(vec![event]);
            }
            assert!(clicked.get(), "{}", theme.name());
        }
    }

    #[test]
    fn a_disabled_link_is_faint_and_inert_and_every_link_says_it_is_one() {
        for theme in Theme::ALL {
            let ctx = in_theme(theme);
            let palette = theme.palette();
            let rect = std::cell::Cell::new(Rect::NOTHING);
            let clicked = std::cell::Cell::new(false);
            let run = |events: Vec<Event>| {
                frame_ctx(&ctx, events, |ui| {
                    let link =
                        crate::layout::enabled(ui, false, |ui| icon_link(ui, crate::testing::icon(), "New file")).inner;
                    rect.set(link.rect);
                    clicked.set(clicked.get() | link.clicked());
                })
            };
            let output = run(Vec::new());
            let shapes = crate::testing::shapes(&output.shapes);
            let faint = shapes.iter().any(
                |shape| matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.color != palette.accent_ink),
            );
            assert!(faint && !underlined(&output.shapes, palette.accent_ink), "{}: faint", theme.name());
            if palette.is_high_contrast() {
                let readable = shapes.iter().all(|shape| match shape {
                    egui::Shape::LineSegment { stroke, .. } => {
                        crate::look::contrast_ratio(crate::look::over(stroke.color, palette.page), palette.page)
                            >= crate::look::INK_CONTRAST
                    }
                    _ => true,
                });
                assert!(readable, "{}: a disabled link still reads under high contrast", theme.name());
            }
            assert!((rect.get().height() - ROW_HEIGHT).abs() < 0.5, "an icon link is a row high");
            for event in click(rect.get().center()) {
                run(vec![event]);
            }
            assert!(!clicked.get(), "{}: inert", theme.name());
        }
        let mut harness = egui_kittest::Harness::new_ui(|ui| {
            text_link(ui, "Show more");
        });
        harness.run();
        let node = harness.get_by_label("Show more");
        assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Link);
    }
}
