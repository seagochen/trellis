//! A whole theme: a [`Look`] in light or dark, the six that differ once in effect, each with
//! a name for files and command lines and a label for people.

use super::{Contrast, Look, Material, Palette};

/// A theme as drawn: a [`Look`] (material and contrast) in egui's light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Theme {
    /// Its material and contrast.
    pub look: Look,
    /// Whether it is dark.
    pub dark: bool,
}

impl Theme {
    /// Every theme that differs once in effect: each look of [`Look::ALL`], light then dark.
    pub const ALL: [Theme; 6] = [
        Theme { look: Look::STANDARD, dark: false },
        Theme { look: Look::STANDARD, dark: true },
        Theme { look: Look::GLASS, dark: false },
        Theme { look: Look::GLASS, dark: true },
        Theme { look: Look::HIGH_CONTRAST, dark: false },
        Theme { look: Look::HIGH_CONTRAST, dark: true },
    ];

    /// The theme `ui` is drawn in: the look installed in effect, in its light or dark (as
    /// [`Palette::of`] reads them).
    pub fn of(ui: &egui::Ui) -> Theme {
        Theme { look: Look::of_ctx(ui.ctx()).effective(), dark: ui.visuals().dark_mode }
    }

    /// The theme `ctx` is in: the look installed in effect, in the context's light or dark (as
    /// [`Palette::of_ctx`] reads them), for what is drawn before there is a `Ui`.
    pub fn of_ctx(ctx: &egui::Context) -> Theme {
        Theme { look: Look::of_ctx(ctx).effective(), dark: ctx.theme() == egui::Theme::Dark }
    }

    /// Its name in files' names and on command lines: `light`, `dark`, `glass-light`,
    /// `glass-dark`, `contrast-light` or `contrast-dark`.
    pub const fn name(self) -> &'static str {
        self.names().0
    }

    /// Its label in English, for a developer's tools, logs and tests (a program shows its own
    /// words to people): `Light`, `Glass · Dark`, `High contrast · Light` and so on.
    pub const fn label(self) -> &'static str {
        self.names().1
    }

    /// Its [`Theme::name`] and [`Theme::label`], from the look in effect.
    const fn names(self) -> (&'static str, &'static str) {
        let look = self.look.effective();
        match (look.contrast, look.material, self.dark) {
            (Contrast::High, _, false) => ("contrast-light", "High contrast · Light"),
            (Contrast::High, _, true) => ("contrast-dark", "High contrast · Dark"),
            (Contrast::Standard, Material::Glass, false) => ("glass-light", "Glass · Light"),
            (Contrast::Standard, Material::Glass, true) => ("glass-dark", "Glass · Dark"),
            (Contrast::Standard, Material::Solid, false) => ("light", "Light"),
            (Contrast::Standard, Material::Solid, true) => ("dark", "Dark"),
        }
    }

    /// egui's light or dark theme.
    pub const fn egui_theme(self) -> egui::Theme {
        if self.dark { egui::Theme::Dark } else { egui::Theme::Light }
    }

    /// Its palette.
    pub const fn palette(self) -> Palette {
        self.look.palette(self.dark)
    }

    /// Install its look in `ctx` ([`Look::install`]) and choose its light or dark.
    pub fn install(self, ctx: &egui::Context) {
        self.look.install(ctx);
        ctx.set_theme(self.egui_theme());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_six_themes_have_their_own_names_labels_and_palettes() {
        let names = Theme::ALL.map(Theme::name);
        assert_eq!(names, ["light", "dark", "glass-light", "glass-dark", "contrast-light", "contrast-dark"]);
        let labels = Theme::ALL.map(Theme::label);
        assert_eq!(labels[3], "Glass · Dark");
        assert_eq!(labels[4], "High contrast · Light");
        for (at, theme) in Theme::ALL.iter().enumerate() {
            assert!(Theme::ALL[..at].iter().all(|other| other.label() != theme.label()));
            assert_eq!(theme.palette().is_dark(), theme.dark);
            assert_eq!(theme.palette().is_glass(), theme.look == Look::GLASS, "{}", theme.name());
        }
    }

    #[test]
    fn high_contrast_glass_is_named_as_drawn() {
        let chosen = Theme { look: Look { material: Material::Glass, contrast: Contrast::High }, dark: true };
        assert_eq!(chosen.name(), "contrast-dark");
        assert_eq!(chosen.label(), "High contrast · Dark");
    }

    #[test]
    fn an_installed_theme_is_the_one_a_ui_is_drawn_in() {
        for theme in Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let mut seen = None;
            crate::testing::frame_ctx(&ctx, Vec::new(), |ui| seen = Some(Theme::of(ui)));
            assert_eq!(seen, Some(theme), "{}", theme.name());
            assert_eq!(Palette::of_ctx(&ctx), theme.palette());
        }
    }
}
