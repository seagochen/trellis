//! Semantic buttons. The caller owns the label, icon, dimensions and palette.
use crate::theme::{Theme, mix};
use egui::{Color32, Response, Stroke, Ui};

/// A button's look.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    DangerOutline,
    /// Red text that shows a frame only under the pointer: remove, dismiss.
    DangerGhost,
    Danger,
    /// Product-specific solid action with its own foreground colour.
    Solid {
        fill: Color32,
        text: Color32,
    },
}

/// Add `button` in `variant`'s colours for each state (resting, hovered,
/// pressed, disabled), leaving the states themselves to egui.
pub fn button(ui: &mut Ui, button: egui::Button<'_>, variant: ButtonVariant, colours: Theme, radius: u8) -> Response {
    let enabled = ui.is_enabled();
    ui.scope(|ui| {
        let shade = if ui.visuals().dark_mode { Color32::WHITE } else { Color32::BLACK };
        let (fill, hover, pressed, text, border) = match variant {
            ButtonVariant::Primary => (
                colours.accent,
                colours.accent_hover,
                mix(colours.accent_hover, shade, 0.18),
                colours.on_accent,
                colours.accent,
            ),
            ButtonVariant::Secondary => {
                (colours.surface, colours.muted, colours.accent_soft, colours.text, colours.border_strong)
            }
            ButtonVariant::DangerOutline => (
                colours.surface,
                colours.danger_soft,
                mix(colours.danger_soft, colours.danger, 0.18),
                colours.danger,
                colours.danger,
            ),
            ButtonVariant::DangerGhost => (
                Color32::TRANSPARENT,
                colours.danger_soft,
                mix(colours.danger_soft, colours.danger, 0.18),
                colours.danger,
                Color32::TRANSPARENT,
            ),
            ButtonVariant::Danger | ButtonVariant::Solid { .. } => {
                let (fill, text) = match variant {
                    ButtonVariant::Solid { fill, text } => (fill, text),
                    _ => (colours.danger, colours.on_danger),
                };
                (fill, mix(fill, shade, 0.12), mix(fill, shade, 0.24), text, fill)
            }
        };
        let disabled_fill = if fill == Color32::TRANSPARENT { fill } else { mix(fill, colours.muted, 0.65) };
        let disabled_text = mix(text, colours.surface, 0.6);
        let secondary = variant == ButtonVariant::Secondary;
        let visuals = ui.visuals_mut();
        // egui picks the state for pointer, keyboard focus and activation.
        for (state, background, stroke) in [
            (&mut visuals.widgets.inactive, fill, Stroke::new(1.0, border)),
            (
                &mut visuals.widgets.hovered,
                hover,
                Stroke::new(1.0, if secondary { colours.border_strong } else { border }),
            ),
            (&mut visuals.widgets.active, pressed, Stroke::new(2.0, if secondary { colours.accent } else { border })),
            (&mut visuals.widgets.noninteractive, disabled_fill, Stroke::new(1.0, colours.border)),
        ] {
            state.weak_bg_fill = if enabled { background } else { disabled_fill };
            state.bg_fill = state.weak_bg_fill;
            state.bg_stroke = if enabled {
                stroke
            } else if border == Color32::TRANSPARENT {
                Stroke::NONE
            } else {
                Stroke::new(1.0, colours.border)
            };
            state.fg_stroke = Stroke::new(1.0, if enabled { text } else { disabled_text });
            state.corner_radius = radius.into();
            state.expansion = 0.0;
        }
        visuals.override_text_color = None;
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        ui.add(button)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_styles_are_scoped_and_respect_disabled_ui() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for palette in [crate::theme::LIGHT, crate::theme::DARK] {
                ui.visuals_mut().dark_mode = palette == crate::theme::DARK;
                for variant in [
                    ButtonVariant::Primary,
                    ButtonVariant::Secondary,
                    ButtonVariant::DangerOutline,
                    ButtonVariant::DangerGhost,
                    ButtonVariant::Danger,
                    ButtonVariant::Solid { fill: palette.success, text: palette.text },
                ] {
                    let before = ui.visuals().clone();
                    for enabled in [true, false] {
                        let response = ui
                            .add_enabled_ui(enabled, |ui| button(ui, egui::Button::new("Test"), variant, palette, 6))
                            .inner;
                        assert_eq!(response.enabled(), enabled);
                    }
                    assert_eq!(ui.visuals(), &before);
                }
            }
        });
        output.textures_delta.clear();
    }
}
