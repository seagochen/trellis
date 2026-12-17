//! Small status tags and the dimensions used by width-constrained variants.
use egui::{Color32, Margin, Response, RichText, Ui};

/// Padding around a chip caption.
const MARGIN: Margin = Margin::symmetric(6, 1);

/// Geometry shared by all tag chips: corner radius, horizontal and vertical
/// padding (both sides together), icon side and icon-to-text gap.
pub const CHIP_RADIUS: u8 = 4;
/// Total horizontal padding.
pub const CHIP_PAD_X: f32 = 2.0 * MARGIN.left as f32;
/// Total vertical padding.
pub const CHIP_PAD_Y: f32 = 2.0 * MARGIN.top as f32;
/// Leading icon side.
pub const CHIP_ICON_SIZE: f32 = 11.0;
/// Space between the icon and the caption.
pub const CHIP_ICON_GAP: f32 = 3.0;

/// The tinted background fill of a chip in `colour`, tuned for the active theme.
pub fn chip_fill(ui: &Ui, colour: Color32) -> Color32 {
    colour.gamma_multiply(if ui.visuals().dark_mode { 0.28 } else { 0.14 })
}

/// The frame of a small tag filled with `fill`: a [`chip`], a key cap.
pub fn tag_frame(fill: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).corner_radius(CHIP_RADIUS).inner_margin(MARGIN)
}

/// A small rounded tag, tinted with `colour`, with `icon` before its text.
pub fn chip(ui: &mut Ui, text: impl Into<String>, colour: Color32, icon: Option<egui::Image<'_>>) -> Response {
    tag_frame(chip_fill(ui, colour))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CHIP_ICON_GAP;
                if let Some(icon) = icon {
                    ui.add(icon.fit_to_exact_size(egui::Vec2::splat(CHIP_ICON_SIZE)));
                }
                // Never broken over lines: in a narrow row it goes to the next one whole.
                ui.add(
                    egui::Label::new(RichText::new(text.into()).small().color(colour))
                        .selectable(false)
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            });
        })
        .response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_tint_and_icon_spacing_match_bounded_chips() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for (dark, opacity) in [(true, 0.28), (false, 0.14)] {
                ui.visuals_mut().dark_mode = dark;
                let ink = Color32::WHITE;
                assert_eq!(chip_fill(ui, ink), ink.gamma_multiply(opacity));
                ui.horizontal(|ui| {
                    let plain = chip(ui, "A", ink, None);
                    let image = egui::Image::new((egui::TextureId::default(), egui::Vec2::splat(CHIP_ICON_SIZE)));
                    let with_icon = chip(ui, "A", ink, Some(image));
                    assert!((with_icon.rect.width() - plain.rect.width() - CHIP_ICON_SIZE - CHIP_ICON_GAP).abs() < 0.5);
                });
            }
        });
        output.textures_delta.clear();
    }
}
