//! The colours one theme is made of (homology#68, Crescent's `theme::Theme`): the program installs
//! its own light and dark colours ([`install`]); until it does, [`LIGHT`] and [`DARK`] are
//! used. Which of the two applies follows the `Ui`'s theme. A program's own look (its
//! styles, its editor's parts) stays in the program; the parts of this crate draw in these.

use egui::{Color32, Ui};

/// The colours one theme is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Behind everything: the page.
    pub page: Color32,
    /// Bars, panels, inputs, dialogs.
    pub surface: Color32,
    /// A surface one step off: hovered rows, disabled fills.
    pub muted: Color32,
    /// A border.
    pub border: Color32,
    /// A border that stands out: hovered controls.
    pub border_strong: Color32,
    /// Text.
    pub text: Color32,
    /// Text that matters less: hints, labels.
    pub text_muted: Color32,
    /// The accent: what is chosen, what goes ahead.
    pub accent: Color32,
    /// The accent under the pointer.
    pub accent_hover: Color32,
    /// Accent-tinted background for selected items.
    pub accent_soft: Color32,
    /// Text on an accent fill.
    pub on_accent: Color32,
    /// Danger: errors, destructive steps.
    pub danger: Color32,
    /// Danger-tinted background.
    pub danger_soft: Color32,
    /// Text on a danger fill.
    pub on_danger: Color32,
    /// Success as text, icons and tags.
    pub success: Color32,
    /// Success-tinted background.
    pub success_soft: Color32,
    /// A warning.
    pub warning: Color32,
    /// Warning-tinted background.
    pub warning_soft: Color32,
}

/// The light colours until a program installs its own: VS Code's default light theme.
pub const LIGHT: Theme = Theme {
    page: Color32::WHITE,
    surface: Color32::from_rgb(0xFA, 0xFA, 0xFD),
    muted: Color32::from_rgb(0xEA, 0xEA, 0xED),
    border: Color32::from_rgb(0xE5, 0xE5, 0xE5),
    border_strong: Color32::from_rgb(0xD8, 0xD8, 0xD8),
    text: Color32::from_rgb(0x20, 0x20, 0x20),
    text_muted: Color32::from_rgb(0x60, 0x60, 0x60),
    accent: Color32::from_rgb(0x00, 0x69, 0xCC),
    accent_hover: Color32::from_rgb(0x00, 0x63, 0xC1),
    accent_soft: Color32::from_rgb(0xE5, 0xF0, 0xFA),
    on_accent: Color32::WHITE,
    danger: Color32::from_rgb(0xE5, 0x14, 0x00),
    danger_soft: Color32::from_rgb(0xFD, 0xEC, 0xEA),
    on_danger: Color32::WHITE,
    success: Color32::from_rgb(0x38, 0x8A, 0x34),
    success_soft: Color32::from_rgb(0xEB, 0xF4, 0xEB),
    warning: Color32::from_rgb(0xBF, 0x88, 0x03),
    warning_soft: Color32::from_rgb(0xFB, 0xF3, 0xE0),
};

/// The dark colours until a program installs its own: VS Code's default dark theme.
pub const DARK: Theme = Theme {
    page: Color32::from_rgb(0x12, 0x13, 0x14),
    surface: Color32::from_rgb(0x19, 0x1A, 0x1B),
    muted: Color32::from_rgb(0x2A, 0x2B, 0x2C),
    border: Color32::from_rgb(0x2A, 0x2B, 0x2C),
    border_strong: Color32::from_rgb(0x33, 0x35, 0x36),
    text: Color32::from_rgb(0xBF, 0xBF, 0xBF),
    text_muted: Color32::from_rgb(0x8C, 0x8C, 0x8C),
    accent: Color32::from_rgb(0x29, 0x7A, 0xA0),
    accent_hover: Color32::from_rgb(0x2B, 0x7D, 0xA3),
    accent_soft: Color32::from_rgb(0x1E, 0x2C, 0x33),
    on_accent: Color32::WHITE,
    danger: Color32::from_rgb(0xF4, 0x87, 0x71),
    danger_soft: Color32::from_rgb(0x3A, 0x22, 0x20),
    on_danger: Color32::from_rgb(0x1B, 0x0E, 0x0C),
    success: Color32::from_rgb(0x89, 0xD1, 0x85),
    success_soft: Color32::from_rgb(0x1F, 0x2B, 0x1F),
    warning: Color32::from_rgb(0xCC, 0xA7, 0x00),
    warning_soft: Color32::from_rgb(0x2E, 0x29, 0x14),
};

/// Where the program's colours are kept in egui's memory.
fn key() -> egui::Id {
    egui::Id::new("trellis-theme")
}

/// Use `light` and `dark` (the program's colours) from now on.
pub fn install(ctx: &egui::Context, light: Theme, dark: Theme) {
    ctx.data_mut(|data| data.insert_temp(key(), (light, dark)));
}

/// The light and dark colours installed in `ctx` ([`LIGHT`] and [`DARK`] until then).
pub fn installed(ctx: &egui::Context) -> (Theme, Theme) {
    ctx.data(|data| data.get_temp::<(Theme, Theme)>(key())).unwrap_or((LIGHT, DARK))
}

impl Theme {
    /// The colours of the theme `ui` is drawn in.
    pub fn of(ui: &Ui) -> Theme {
        let (light, dark) = installed(ui.ctx());
        if ui.visuals().dark_mode { dark } else { light }
    }
}

/// `from` moved `amount` of the way to `to`.
pub fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Color32::from_rgb(channel(from.r(), to.r()), channel(from.g(), to.g()), channel(from.b(), to.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_mix_by_amount() {
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
        assert_eq!(mix(Color32::BLACK, Color32::from_rgb(200, 100, 50), 0.5), Color32::from_rgb(100, 50, 25));
    }

    #[test]
    fn the_installed_colours_follow_the_ui_s_theme() {
        let ctx = egui::Context::default();
        let mut mine = LIGHT;
        mine.accent = Color32::from_rgb(1, 2, 3);
        install(&ctx, mine, DARK);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.visuals_mut().dark_mode = false;
            assert_eq!(Theme::of(ui).accent, Color32::from_rgb(1, 2, 3));
            ui.visuals_mut().dark_mode = true;
            assert_eq!(Theme::of(ui), DARK);
        });
        output.textures_delta.clear();
    }
}
