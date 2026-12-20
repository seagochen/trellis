//! The arithmetic of colours: mixing, laying one over another, taking the translucency off,
//! and WCAG 2's contrast, as the look and its contract measure them.

use egui::Color32;

use super::tokens::{ICON_DEPTH_OPACITY, MIX_PRESS_STEP};

/// `colour` without its translucency: the colour itself, opaque.
pub fn opaque(colour: Color32) -> Color32 {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}

/// A pressed fill from its `hovered` one: [`MIX_PRESS_STEP`] further from `ink`, the text it
/// carries, so pressing never takes the text's contrast away (a primary button's).
pub fn press_from(hovered: Color32, ink: Color32) -> Color32 {
    mix(hovered, ink_on(ink), MIX_PRESS_STEP)
}

/// Black or white, whichever reads better on `fill` (a label on a class's colour).
pub fn ink_on(fill: Color32) -> Color32 {
    let fill = fill.to_opaque();
    if contrast_ratio(Color32::BLACK, fill) >= contrast_ratio(Color32::WHITE, fill) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// The ink of an icon's depth copy: the icon's `ink`, lighter (design-product-icons).
pub fn icon_depth(ink: Color32) -> Color32 {
    ink.gamma_multiply(ICON_DEPTH_OPACITY)
}

/// `from` moved `amount` of the way to `to`.
pub fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Color32::from_rgb(channel(from.r(), to.r()), channel(from.g(), to.g()), channel(from.b(), to.b()))
}

/// The WCAG 2 contrast ratio of two opaque colours.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    luminance_ratio(luminance(a), luminance(b))
}

/// The least contrast an opaque `ink` has on `ground` as shown, whatever lies behind it. An
/// opaque ground is itself; a translucent one (glass) takes every colour between itself over a
/// black and over a white desktop, so the ink's contrast is the one at the nearer of those
/// ends, or 1 when some desktop between them makes the ground as light as the ink.
pub fn least_contrast(ink: Color32, ground: Color32) -> f32 {
    let (ink, darkest, lightest) =
        (luminance(ink), luminance(over(ground, Color32::BLACK)), luminance(over(ground, Color32::WHITE)));
    if (darkest..=lightest).contains(&ink) {
        1.0
    } else {
        luminance_ratio(ink, darkest).min(luminance_ratio(ink, lightest))
    }
}

/// WCAG 2's relative luminance of an opaque `colour`, 0 for black to 1 for white.
fn luminance(colour: Color32) -> f32 {
    let [r, g, b] = linear_rgb(colour);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The WCAG 2 contrast ratio of two relative luminances.
fn luminance_ratio(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The red, green and blue of an opaque `colour` as linear light, each 0 to 1: sRGB's
/// transfer function undone.
pub(crate) fn linear_rgb(colour: Color32) -> [f32; 3] {
    [colour.r(), colour.g(), colour.b()].map(|channel| {
        let channel = f32::from(channel) / 255.0;
        if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
    })
}

/// The colour a translucent `top` shows over an opaque `bottom`.
pub fn over(top: Color32, bottom: Color32) -> Color32 {
    let [r, g, b, a] = top.to_srgba_unmultiplied();
    mix(bottom, Color32::from_rgb(r, g, b), f32::from(a) / 255.0)
}
