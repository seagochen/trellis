//! The one entry that disables a part of a page ([`enabled`]).

use egui::{InnerResponse, Ui};

use crate::look::Palette;

/// Add `add` in a scope of `ui` that is disabled unless `enabled`: what it adds takes no
/// input, and reads [`Ui::is_enabled`] to draw itself disabled. In the standard and glass
/// themes egui fades it ([`Palette::disabled_alpha`]); under high contrast nothing fades, and
/// egui's own controls in it (a text field, a checkbox, a slider) are drawn in the look's
/// [`DisabledStyle`](crate::look::DisabledStyle), while what is not a control (a label, a
/// note) keeps its ink. Trellis's controls add marks that are not colour there (a dashed edge,
/// italic words). Disabled inside a part already disabled, it is not faded again. What `add`
/// gave, and the scope's response.
///
/// A single Trellis control in a row that wraps (a compact [`Button`](crate::controls::Button))
/// may be disabled with `ui.add_enabled(enabled, widget)` instead, which keeps it in the row:
/// Trellis's controls take their disabled look from the look themselves.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, can_undo: bool) {
/// use trellis_egui::{controls, icons::Icon, layout};
/// if layout::enabled(ui, can_undo, |ui| controls::icon_action(ui, Icon::Undo, "Undo")).inner.clicked() {
///     // Undo.
/// }
/// # }
/// ```
pub fn enabled<R>(ui: &mut Ui, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.scope(|ui| {
        if !enabled {
            if ui.is_enabled() {
                ui.disable();
            }
            if let Some(style) = Palette::of(ui).disabled_style() {
                style.apply(ui.visuals_mut());
            }
        }
        add(ui)
    })
}

#[cfg(test)]
mod tests {
    use egui::{Color32, Shape};

    use super::*;
    use crate::controls::{self, Button, ButtonVariant};
    use crate::look::{DISABLED_EDGE_WIDTH, Theme};
    use crate::testing::{frame_ctx, in_theme, shapes};

    /// A primary button, an egui text field and a label, as the tests draw them.
    fn parts(ui: &mut Ui) {
        Button::new("Save").variant(ButtonVariant::Primary).show(ui);
        let mut name = "run-042".to_string();
        ui.add(controls::text_field(&mut name));
        ui.label("A note");
    }

    /// The colour of the text saying `words` among `shapes`: its glyphs' own, or the shape's.
    fn ink_of(shapes: &[&Shape], words: &str) -> Color32 {
        shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == words => {
                    let glyph = text.galley.rows.iter().flat_map(|row| &row.visuals.mesh.vertices).next()?.color;
                    let fallback = text.override_text_color.unwrap_or(text.fallback_color);
                    Some(if glyph == Color32::PLACEHOLDER { fallback } else { glyph })
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{words} is painted"))
    }

    /// What one frame in `theme` paints with `add`, as text to compare.
    fn painted(theme: Theme, add: impl FnMut(&mut Ui)) -> String {
        format!("{:?}", frame_ctx(&in_theme(theme), Vec::new(), add).shapes)
    }

    /// Under high contrast a disabled part is not faded: a Trellis button's words and egui's
    /// text field's are the disabled style's colour, whole; the field's edge is in it; the
    /// button's edge is dashed and its accent gone; a label keeps its ink.
    #[test]
    fn under_high_contrast_controls_take_the_disabled_style_and_labels_keep_their_ink() {
        for theme in Theme::ALL.into_iter().filter(|theme| theme.palette().is_high_contrast()) {
            let palette = theme.palette();
            let style = palette.disabled_style().expect("high contrast");
            let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
                enabled(ui, false, parts);
            });
            let shapes = shapes(&output.shapes);
            assert_eq!(ink_of(&shapes, "Save"), style.text, "{}", theme.label());
            assert_eq!(ink_of(&shapes, "run-042"), style.text, "{}", theme.label());
            assert_eq!(ink_of(&shapes, "A note"), palette.text, "{}", theme.label());
            let field_edge =
                shapes.iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.stroke.color == style.border));
            assert!(field_edge, "{}: the field's edge", theme.label());
            let dashes = dashes(&shapes, style.border);
            assert!(dashes > 8, "{}: {dashes} dashes", theme.label());
            let accent = shapes.iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == palette.accent));
            assert!(!accent, "{}: a disabled primary button keeps no accent fill", theme.label());
        }
    }

    /// A part disabled inside a disabled part is not faded again, in every theme: drawn as
    /// one disabled once is.
    #[test]
    fn a_nested_disabled_part_is_not_faded_twice() {
        for theme in Theme::ALL {
            let once = painted(theme, |ui| {
                enabled(ui, false, |ui| ui.scope(parts));
            });
            let twice = painted(theme, |ui| {
                enabled(ui, false, |ui| enabled(ui, false, parts));
            });
            assert_eq!(once, twice, "{}", theme.label());
        }
    }

    /// In the standard and glass themes the entry draws what egui's own disabled scope draws,
    /// egui's fade alone: nothing there changes.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "the entry is compared with egui's own disabled scope")]
    fn the_standard_and_glass_themes_fade_as_egui_does() {
        for theme in Theme::ALL.into_iter().filter(|theme| !theme.palette().is_high_contrast()) {
            for on in [true, false] {
                let ours = painted(theme, |ui| {
                    enabled(ui, on, parts);
                });
                let egui = painted(theme, |ui| {
                    ui.add_enabled_ui(on, parts);
                });
                assert_eq!(ours, egui, "{} enabled {on}", theme.label());
            }
        }
    }

    /// The dashes in `stroke`'s colour and the disabled edge's width among `shapes`.
    fn dashes(shapes: &[&Shape], colour: Color32) -> usize {
        shapes
            .iter()
            .filter(|shape| {
                matches!(shape, Shape::LineSegment { stroke, .. }
                    if stroke.color == colour && stroke.width == DISABLED_EDGE_WIDTH)
            })
            .count()
    }

    /// Under high contrast the marks that are not colour: a menu entry ends in ⊘, a tab and a
    /// frameless tool button are dashed, the tool button's icon in the disabled icon colour.
    /// Elsewhere none of them, and the tool button's icon is its resting ink faded once.
    #[test]
    fn disabled_parts_carry_marks_that_are_not_colour_under_high_contrast() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let ctx = in_theme(theme);
            crate::testing::with_icons(&ctx);
            let draw = |part: fn(&mut Ui)| {
                frame_ctx(&ctx, Vec::new(), |ui| {
                    enabled(ui, false, part);
                })
            };
            let menu = draw(|ui| {
                crate::nav::MenuItem::new("Export").keys("Ctrl+E").show(ui);
            });
            let tab = draw(|ui| {
                crate::nav::tab(ui, "Log", None, false);
            });
            let tool = draw(|ui| {
                controls::icon_action(ui, crate::testing::icon(), "Refresh");
            });
            let (menu, tab, tool) = (shapes(&menu.shapes), shapes(&tab.shapes), shapes(&tool.shapes));
            let tint = tool.iter().find_map(|shape| match shape {
                Shape::Mesh(mesh) => mesh.vertices.first().map(|vertex| vertex.color),
                _ => None,
            });
            let ring = |colour| {
                menu.iter().any(|shape| matches!(shape, Shape::Circle(circle) if circle.stroke.color == colour))
            };
            match palette.disabled_style() {
                Some(style) => {
                    assert!(ring(style.icon), "{}: ⊘ after the entry", theme.label());
                    assert!(dashes(&tab, style.border) > 2, "{}: the tab's dashed underline", theme.label());
                    assert!(dashes(&tool, style.border) > 8, "{}: the tool button's dashed frame", theme.label());
                    assert_eq!(tint, Some(style.icon), "{}", theme.label());
                }
                None => {
                    let any = |shapes: &[&Shape]| {
                        shapes.iter().any(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.width == DISABLED_EDGE_WIDTH))
                    };
                    assert!(!any(&menu) && !any(&tab) && !any(&tool), "{}: no dashes", theme.label());
                    assert!(!menu.iter().any(|shape| matches!(shape, Shape::Circle(_))), "{}", theme.label());
                    let faded = palette.text_muted.gamma_multiply(palette.disabled_alpha());
                    assert_eq!(tint, Some(faded), "{}: faded once", theme.label());
                }
            }
        }
    }

    /// Enabled, the entry is a plain scope: what it holds takes clicks.
    #[test]
    fn enabled_it_takes_clicks() {
        let ctx = in_theme(Theme::ALL[0]);
        let mut rect = egui::Rect::NOTHING;
        frame_ctx(&ctx, Vec::new(), |ui| rect = enabled(ui, true, |ui| Button::new("Go").show(ui)).inner.rect);
        let mut clicked = false;
        for event in crate::testing::click(rect.center()) {
            frame_ctx(&ctx, vec![event], |ui| {
                clicked |= enabled(ui, true, |ui| Button::new("Go").show(ui)).inner.clicked()
            });
        }
        assert!(clicked);
    }
}
