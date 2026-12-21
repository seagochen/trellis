//! The palettes: what a theme is ([`Material`], [`Contrast`], [`Look`]), the colours of each
//! built-in theme ([`Palette`] and its six constants), what a part asks of them (a width, a
//! faded ink, a tag's tint) and the [`Tone`]s of messages.

use std::sync::Arc;

use egui::{Color32, Stroke, Ui};

use super::colour::{contrast_ratio, least_contrast, mix, opaque};
use super::tokens::*;
use super::{Scheme, SystemLook, Theme, contract, scheme, style};

/// What a window's grounds are made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Material {
    /// Opaque grounds: the colours as they are.
    #[default]
    Solid,
    /// Translucent page, surface and muted grounds, for a window over the system's material
    /// (Mica, Acrylic, vibrancy); a canvas, a log, inputs, menus and dialogs stay opaque.
    Glass,
}

/// How far apart a theme's colours stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Contrast {
    /// The everyday colours: text at 7:1, quieter text and every ink drawn as text (a tone's,
    /// the accent's, a tag's) at 4.5:1 on every ground it sits on, a control's edge at 3:1
    /// against what is beside it, dividers quiet but never gone ([`TEXT_CONTRAST`],
    /// [`INK_CONTRAST`], [`EDGE_CONTRAST`], [`DIVIDER_CONTRAST`]). Disabled text is exempt, as
    /// WCAG exempts inactive components.
    #[default]
    Standard,
    /// For people who need more: every text 7:1 on its ground, borders 3:1 against what is
    /// beside them, thicker borders and focus rings, states marked by more than colour (a
    /// tone's icon and edge, a chosen row's bar, a chart's markers and dashes). A disabled
    /// control is not faded: it keeps 7:1 in colours of its own and is told apart by more
    /// than colour ([`Palette::disabled_style`]). Text that does not apply (an entry or a step
    /// not reached) is exempt from 7:1, as WCAG exempts inactive components, so that it stands
    /// back from what can be used; it still keeps [`INK_CONTRAST`] on its ground as shown, so
    /// it reads ([`Palette::faint`]).
    High,
}

/// The material and contrast of a theme; light or dark comes from egui's theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    /// What the grounds are made of.
    pub material: Material,
    /// How far apart the colours stand.
    pub contrast: Contrast,
}

impl Look {
    /// The everyday look: solid, standard contrast; the one in effect before any is installed.
    pub const STANDARD: Look = Look { material: Material::Solid, contrast: Contrast::Standard };
    /// Glass at standard contrast.
    pub const GLASS: Look = Look { material: Material::Glass, contrast: Contrast::Standard };
    /// High contrast (always solid).
    pub const HIGH_CONTRAST: Look = Look { material: Material::Solid, contrast: Contrast::High };
    /// The looks that differ once in effect: standard, glass and high contrast.
    pub const ALL: [Look; 3] = [Look::STANDARD, Look::GLASS, Look::HIGH_CONTRAST];

    /// The look as drawn: high contrast drops glass, its colours need an opaque ground.
    pub const fn effective(self) -> Look {
        match self.contrast {
            Contrast::High => Look::HIGH_CONTRAST,
            Contrast::Standard => self,
        }
    }

    /// The look the user chose (`self`) as the system and the window allow: high contrast when
    /// the system asks for it, solid when the system asks for less transparency or when the
    /// window has no system material behind it (`backdrop`), and high contrast's own rule
    /// ([`Look::effective`]) last. A setting the system does not say (`None`) leaves the
    /// user's choice.
    ///
    /// `system` comes from `trellis_winframe::system_look`, `backdrop` from whether
    /// `trellis_winframe::apply_system_backdrop` gave the window a material. Glass needs that
    /// material showing through: the window made transparent
    /// (`egui::ViewportBuilder::with_transparent(true)`) and cleared to nothing (the
    /// `eframe::App::clear_color` returning `[0.0; 4]`), else glass grounds would show the
    /// clear colour through them, so without one the look is solid.
    pub const fn with_system(self, system: SystemLook, backdrop: bool) -> Look {
        let contrast = match system.high_contrast {
            Some(true) => Contrast::High,
            Some(false) | None => self.contrast,
        };
        let material = match (system.reduce_transparency, backdrop) {
            (Some(true), _) | (_, false) => Material::Solid,
            (Some(false) | None, true) => self.material,
        };
        Look { material, contrast }.effective()
    }

    /// Its palette in the dark theme when `dark`, else the light one.
    pub const fn palette(self, dark: bool) -> Palette {
        match (self.effective().contrast, self.effective().material, dark) {
            (Contrast::High, _, false) => HIGH_CONTRAST_LIGHT,
            (Contrast::High, _, true) => HIGH_CONTRAST_DARK,
            (Contrast::Standard, Material::Glass, false) => GLASS_LIGHT,
            (Contrast::Standard, Material::Glass, true) => GLASS_DARK,
            (Contrast::Standard, Material::Solid, false) => LIGHT,
            (Contrast::Standard, Material::Solid, true) => DARK,
        }
    }
}

/// The colours one theme is made of, and which theme that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Behind everything: the page.
    pub page: Color32,
    /// Cards, bars, panels, inputs, dialogs.
    pub surface: Color32,
    /// A surface one step off: hovered rows, placeholders, side bars, disabled fills.
    pub muted: Color32,
    /// A divider or a card's edge: at least [`DIVIDER_CONTRAST`] against the grounds.
    pub border: Color32,
    /// A control's edge (inputs, unticked checkboxes, key caps, secondary buttons): at least
    /// [`EDGE_CONTRAST`] against the grounds.
    pub border_strong: Color32,
    /// Text.
    pub text: Color32,
    /// Text that matters less: hints, labels.
    pub text_muted: Color32,
    /// The accent as a fill: a primary button, a count pill on the window's chrome (a tab's,
    /// an activity's), a status bar in the accent, carrying [`Palette::on_accent`].
    pub accent: Color32,
    /// The accent as ink on the page's grounds: links, a chosen tab's or row's name, the
    /// focus ring, an outline or a thin bar in the accent; it reads on the grounds and on
    /// [`Palette::accent_soft`] at [`Palette::ink_floor`]. In the dark themes it is lighter
    /// than [`Palette::accent`], which must stay dark enough to carry white text, and in glass
    /// it keeps its contrast over any desktop.
    pub accent_ink: Color32,
    /// The accent under the pointer.
    pub accent_hover: Color32,
    /// Accent-tinted background for selected items.
    pub accent_soft: Color32,
    /// Text on an accent fill (a primary button).
    pub on_accent: Color32,
    /// The accent as the fill of a badge or pill over a picture ([`Tone::solid`] of
    /// [`Tone::Info`]), at least 4.5:1 with [`Palette::on_accent_solid`] at rest and as a
    /// pill under the pointer turns towards [`Palette::shade`]. In the dark themes that shade
    /// is light, so this fill is lighter than [`Palette::accent`] and its text dark; on the
    /// chrome a count pill is [`Palette::accent`].
    pub accent_solid: Color32,
    /// Text on [`Palette::accent_solid`].
    pub on_accent_solid: Color32,
    /// Danger: errors, destructive steps; as text, it reads on the grounds and on
    /// [`Palette::danger_soft`] at [`Palette::ink_floor`].
    pub danger: Color32,
    /// Danger-tinted background.
    pub danger_soft: Color32,
    /// Text on a danger fill.
    pub on_danger: Color32,
    /// Success as text, icons and tags, read on the grounds and on [`Palette::success_soft`] at
    /// [`Palette::ink_floor`].
    pub success: Color32,
    /// A success button's fill: `success` is too light to carry text.
    pub success_solid: Color32,
    /// Text on [`Palette::success_solid`].
    pub on_success: Color32,
    /// Success-tinted background.
    pub success_soft: Color32,
    /// A warning as text, icons and tags, read on the grounds and on [`Palette::warning_soft`]
    /// at [`Palette::ink_floor`].
    pub warning: Color32,
    /// A warning badge or button's fill.
    pub warning_solid: Color32,
    /// Text on [`Palette::warning_solid`].
    pub on_warning: Color32,
    /// Warning-tinted background.
    pub warning_soft: Color32,
    /// Neutral fill of badges and inactive pills drawn over images.
    pub overlay_neutral: Color32,
    /// Text on [`Palette::overlay_neutral`].
    pub on_overlay_neutral: Color32,
    /// Ink of a contextual help icon when hovered; at rest it fades
    /// ([`Palette::info_resting`]). Both keep [`EDGE_CONTRAST`] on the grounds it sits on
    /// ([`TEXT_CONTRAST`] under high contrast), glass over any desktop.
    pub info_ink: Color32,
    /// Behind an image or a diagram being worked on: dark grey in both themes, so the
    /// picture, not the page, sets the brightness.
    pub canvas: Color32,
    /// A chart's plot: opaque in every theme, glass included. A colour scheme changes it as
    /// `plot`, apart from the surface.
    pub plot: Color32,
    /// A log or terminal's paper.
    pub log: Color32,
    /// A log or terminal's text.
    pub log_ink: Color32,
    /// Whether this is a dark theme.
    pub dark: bool,
    /// The material and contrast it is drawn in (as in effect: high contrast is solid).
    pub look: Look,
}

/// The light theme.
pub const LIGHT: Palette = Palette {
    page: Color32::from_rgb(0xF6, 0xF6, 0xF7),
    surface: Color32::WHITE,
    muted: Color32::from_rgb(0xF0, 0xF0, 0xF2),
    border: Color32::from_rgb(0xE4, 0xE4, 0xE7),
    border_strong: Color32::from_rgb(0x87, 0x87, 0x8F),
    text: Color32::from_rgb(0x18, 0x18, 0x1B),
    text_muted: Color32::from_rgb(0x6B, 0x6B, 0x74),
    accent: Color32::from_rgb(0x25, 0x63, 0xEB),
    accent_ink: Color32::from_rgb(0x25, 0x63, 0xEB),
    accent_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),
    accent_soft: Color32::from_rgb(0xEC, 0xF2, 0xFE),
    on_accent: Color32::WHITE,
    accent_solid: Color32::from_rgb(0x25, 0x63, 0xEB),
    on_accent_solid: Color32::WHITE,
    danger: Color32::from_rgb(0xD2, 0x23, 0x23),
    danger_soft: Color32::from_rgb(0xFE, 0xF1, 0xF1),
    on_danger: Color32::WHITE,
    success: Color32::from_rgb(0x15, 0x7C, 0x3C),
    success_solid: Color32::from_rgb(0x15, 0x80, 0x3D),
    on_success: Color32::WHITE,
    success_soft: Color32::from_rgb(0xF0, 0xFD, 0xF4),
    warning: Color32::from_rgb(0xAF, 0x50, 0x0A),
    warning_solid: Color32::from_rgb(0xB4, 0x53, 0x09),
    on_warning: Color32::WHITE,
    warning_soft: Color32::from_rgb(0xFE, 0xF7, 0xE6),
    overlay_neutral: Color32::from_rgb(0x52, 0x52, 0x5B),
    on_overlay_neutral: Color32::WHITE,
    info_ink: Color32::from_rgb(0x69, 0x71, 0x76),
    canvas: Color32::from_rgb(0x3A, 0x3A, 0x40),
    plot: Color32::WHITE,
    log: Color32::from_rgb(0xF8, 0xF5, 0xEC),
    log_ink: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    dark: false,
    look: Look::STANDARD,
};

/// The dark theme.
pub const DARK: Palette = Palette {
    page: Color32::from_rgb(0x11, 0x11, 0x13),
    surface: Color32::from_rgb(0x19, 0x19, 0x1C),
    muted: Color32::from_rgb(0x23, 0x23, 0x27),
    border: Color32::from_rgb(0x2C, 0x2C, 0x31),
    border_strong: Color32::from_rgb(0x6E, 0x6E, 0x76),
    text: Color32::from_rgb(0xEC, 0xEC, 0xEF),
    text_muted: Color32::from_rgb(0xA1, 0xA1, 0xAA),
    accent: Color32::from_rgb(0x25, 0x63, 0xEB),
    accent_ink: Color32::from_rgb(0x4C, 0x92, 0xF8),
    accent_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),
    accent_soft: Color32::from_rgb(0x1C, 0x2A, 0x45),
    on_accent: Color32::WHITE,
    accent_solid: Color32::from_rgb(0x3B, 0x82, 0xF6),
    on_accent_solid: Color32::from_rgb(0x07, 0x10, 0x21),
    danger: Color32::from_rgb(0xF8, 0x71, 0x71),
    danger_soft: Color32::from_rgb(0x2E, 0x18, 0x1A),
    on_danger: Color32::from_rgb(0x45, 0x0A, 0x0A),
    success: Color32::from_rgb(0x4A, 0xDE, 0x80),
    success_solid: Color32::from_rgb(0x4A, 0xDE, 0x80),
    on_success: Color32::from_rgb(0x05, 0x2E, 0x16),
    success_soft: Color32::from_rgb(0x15, 0x2A, 0x1D),
    warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
    warning_solid: Color32::from_rgb(0xFB, 0xBF, 0x24),
    on_warning: Color32::from_rgb(0x45, 0x1A, 0x03),
    warning_soft: Color32::from_rgb(0x2D, 0x25, 0x14),
    overlay_neutral: Color32::from_rgb(0x3F, 0x3F, 0x46),
    on_overlay_neutral: Color32::from_rgb(0xF4, 0xF4, 0xF5),
    info_ink: Color32::from_rgb(0xAC, 0xB5, 0xBA),
    canvas: Color32::from_rgb(0x0B, 0x0B, 0x0D),
    plot: Color32::from_rgb(0x19, 0x19, 0x1C),
    log: Color32::from_rgb(0x0B, 0x0B, 0x0D),
    log_ink: Color32::from_rgb(0x9A, 0xE6, 0xA6),
    dark: true,
    look: Look::STANDARD,
};

/// The light theme under high contrast: black text, borders at 3:1 or more against every
/// ground, accent and status fills that carry white text at 7:1.
pub const HIGH_CONTRAST_LIGHT: Palette = Palette {
    page: Color32::WHITE,
    surface: Color32::WHITE,
    muted: Color32::from_rgb(0xED, 0xED, 0xF0),
    border: Color32::from_rgb(0x75, 0x75, 0x7E),
    border_strong: Color32::from_rgb(0x3F, 0x3F, 0x46),
    text: Color32::BLACK,
    text_muted: Color32::from_rgb(0x3F, 0x3F, 0x46),
    accent: Color32::from_rgb(0x1E, 0x40, 0xAF),
    accent_ink: Color32::from_rgb(0x1E, 0x40, 0xAF),
    accent_hover: Color32::from_rgb(0x1E, 0x3A, 0x8A),
    accent_soft: Color32::from_rgb(0xE6, 0xED, 0xFD),
    on_accent: Color32::WHITE,
    accent_solid: Color32::from_rgb(0x1E, 0x40, 0xAF),
    on_accent_solid: Color32::WHITE,
    danger: Color32::from_rgb(0x99, 0x1B, 0x1B),
    danger_soft: Color32::from_rgb(0xFD, 0xEC, 0xEC),
    on_danger: Color32::WHITE,
    success: Color32::from_rgb(0x14, 0x53, 0x2D),
    success_solid: Color32::from_rgb(0x14, 0x53, 0x2D),
    on_success: Color32::WHITE,
    success_soft: Color32::from_rgb(0xE6, 0xF6, 0xEC),
    // A dark brown, not the orange of the other themes: at 7:1 an orange sits on top of the
    // danger red, so the warning stands apart by being darker.
    warning: Color32::from_rgb(0x4E, 0x16, 0x00),
    warning_solid: Color32::from_rgb(0x4E, 0x16, 0x00),
    on_warning: Color32::WHITE,
    warning_soft: Color32::from_rgb(0xFD, 0xF1, 0xE2),
    overlay_neutral: Color32::from_rgb(0x27, 0x27, 0x2A),
    on_overlay_neutral: Color32::WHITE,
    info_ink: Color32::from_rgb(0x3F, 0x3F, 0x46),
    canvas: Color32::from_rgb(0x3A, 0x3A, 0x40),
    plot: Color32::WHITE,
    log: Color32::WHITE,
    log_ink: Color32::BLACK,
    dark: false,
    look: Look::HIGH_CONTRAST,
};

/// The dark theme under high contrast: white text on black, light borders, accent and status
/// fills that carry black text at 7:1.
pub const HIGH_CONTRAST_DARK: Palette = Palette {
    page: Color32::BLACK,
    surface: Color32::from_rgb(0x0D, 0x0D, 0x0F),
    muted: Color32::from_rgb(0x1C, 0x1C, 0x20),
    border: Color32::from_rgb(0x8B, 0x8B, 0x94),
    border_strong: Color32::from_rgb(0xC4, 0xC4, 0xCC),
    text: Color32::WHITE,
    text_muted: Color32::from_rgb(0xD4, 0xD4, 0xD8),
    accent: Color32::from_rgb(0x8A, 0xB8, 0xFF),
    accent_ink: Color32::from_rgb(0x8A, 0xB8, 0xFF),
    accent_hover: Color32::from_rgb(0xA8, 0xCB, 0xFF),
    accent_soft: Color32::from_rgb(0x10, 0x24, 0x48),
    on_accent: Color32::BLACK,
    accent_solid: Color32::from_rgb(0x8A, 0xB8, 0xFF),
    on_accent_solid: Color32::BLACK,
    danger: Color32::from_rgb(0xFF, 0x90, 0x90),
    danger_soft: Color32::from_rgb(0x3A, 0x12, 0x14),
    on_danger: Color32::BLACK,
    success: Color32::from_rgb(0x6E, 0xE7, 0xA0),
    success_solid: Color32::from_rgb(0x6E, 0xE7, 0xA0),
    on_success: Color32::BLACK,
    success_soft: Color32::from_rgb(0x0F, 0x2E, 0x1C),
    warning: Color32::from_rgb(0xFF, 0xD2, 0x4D),
    warning_solid: Color32::from_rgb(0xFF, 0xD2, 0x4D),
    on_warning: Color32::BLACK,
    warning_soft: Color32::from_rgb(0x33, 0x28, 0x0A),
    overlay_neutral: Color32::from_rgb(0xD4, 0xD4, 0xD8),
    on_overlay_neutral: Color32::BLACK,
    info_ink: Color32::from_rgb(0xE4, 0xE4, 0xE7),
    canvas: Color32::from_rgb(0x0B, 0x0B, 0x0D),
    plot: Color32::from_rgb(0x0D, 0x0D, 0x0F),
    log: Color32::BLACK,
    log_ink: Color32::WHITE,
    dark: true,
    look: Look::HIGH_CONTRAST,
};

/// The light theme in glass: [`LIGHT`] with translucent grounds, and quieter text, inks and
/// edges dark enough to keep their contrast over any desktop, a black one included.
pub const GLASS_LIGHT: Palette = Palette {
    border: Color32::from_rgb(0xB8, 0xB8, 0xBE),
    border_strong: Color32::from_rgb(0x6A, 0x6A, 0x72),
    text_muted: Color32::from_rgb(0x4A, 0x4A, 0x52),
    accent_ink: Color32::from_rgb(0x1E, 0x44, 0xBC),
    danger: Color32::from_rgb(0x9D, 0x1B, 0x1B),
    success: Color32::from_rgb(0x15, 0x5C, 0x31),
    warning: Color32::from_rgb(0x85, 0x3A, 0x0E),
    info_ink: Color32::from_rgb(0x44, 0x49, 0x4C),
    ..glass(LIGHT)
};

/// The dark theme in glass: [`DARK`] with translucent grounds, and quieter text, inks and
/// edges light enough to keep their contrast over any desktop, a white one included.
pub const GLASS_DARK: Palette = Palette {
    border: Color32::from_rgb(0x55, 0x55, 0x5C),
    border_strong: Color32::from_rgb(0x9C, 0x9C, 0xA4),
    text_muted: Color32::from_rgb(0xC4, 0xC4, 0xCC),
    accent_ink: Color32::from_rgb(0x8F, 0xC2, 0xFD),
    danger: Color32::from_rgb(0xFC, 0xA8, 0xA8),
    info_ink: Color32::from_rgb(0xAF, 0xB8, 0xBD),
    ..glass(DARK)
};

/// `base` with its page, surface and muted grounds at [`GLASS_ALPHA`]; every other slot stays
/// opaque (a canvas, a log, fills and inks), the glass theme choosing its own inks and edges.
const fn glass(base: Palette) -> Palette {
    Palette {
        page: translucent(base.page),
        surface: translucent(base.surface),
        muted: translucent(base.muted),
        look: Look::GLASS,
        ..base
    }
}

/// `colour` at [`GLASS_ALPHA`].
pub(super) const fn translucent(colour: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied_const(colour.r(), colour.g(), colour.b(), GLASS_ALPHA)
}

impl Palette {
    /// The palette of the theme `ui` is drawn in: its light or dark, in the [`Look`] installed,
    /// with the slots the [`Scheme`] installed changes ([`Scheme::install`]).
    pub fn of(ui: &Ui) -> Palette {
        Palette::in_ctx(ui.ctx(), ui.visuals().dark_mode)
    }

    /// The palette of the theme `ctx` is in: for what is drawn before there is a `Ui`.
    pub fn of_ctx(ctx: &egui::Context) -> Palette {
        Palette::in_ctx(ctx, ctx.theme() == egui::Theme::Dark)
    }

    /// The palette of `ctx`'s look in light or `dark`, with the scheme installed in `ctx`.
    pub(super) fn in_ctx(ctx: &egui::Context, dark: bool) -> Palette {
        let (look, scheme) = ctx
            .data(|data| (data.get_temp::<Look>(style::look_id()), data.get_temp::<Arc<Scheme>>(scheme::scheme_id())));
        let theme = Theme { look: look.unwrap_or_default().effective(), dark };
        scheme.map_or_else(|| theme.palette(), |scheme| scheme.palette(theme))
    }

    /// A help icon's ink at rest: [`Palette::info_ink`] faded [`MIX_RESTING`] into the
    /// opaque surface, or under high contrast the ink itself (states shown by more than
    /// colour). The look's contract holds it on the grounds as it holds the ink.
    pub fn info_resting(&self) -> Color32 {
        self.by_contrast(mix(self.info_ink, opaque(self.surface), MIX_RESTING), self.info_ink)
    }

    /// The ink of a mark for something that cannot be used, drawn where nothing fades it: the
    /// quieter text faded into the surface, or under high contrast the disabled style's icon
    /// colour ([`Palette::disabled_style`]).
    pub(crate) fn disabled_ink(&self) -> Color32 {
        self.disabled_style().map_or_else(|| mix(self.text_muted, self.surface, MIX_FAINT), |style| style.icon)
    }

    /// Whether this is a dark theme's palette.
    pub fn is_dark(&self) -> bool {
        self.dark
    }

    /// Whether this is a high-contrast palette.
    pub fn is_high_contrast(&self) -> bool {
        self.look.contrast == Contrast::High
    }

    /// Whether this is a glass palette, its grounds translucent.
    pub fn is_glass(&self) -> bool {
        self.look.material == Material::Glass
    }

    /// The least contrast an ink drawn as text keeps on its ground in this theme:
    /// [`INK_CONTRAST`], or [`TEXT_CONTRAST`] under high contrast.
    pub fn ink_floor(&self) -> f32 {
        self.by_contrast(INK_CONTRAST, TEXT_CONTRAST)
    }

    /// `standard`, or `high` under high contrast: every width that thickens for people with
    /// low vision is picked here.
    pub fn by_contrast<T>(&self, standard: T, high: T) -> T {
        if self.is_high_contrast() { high } else { standard }
    }

    /// `ink` faded `amount` of the way into `ground`: what cannot be used now (a disabled
    /// control's text or mark, an entry or a step that does not apply). Exempt from the text
    /// floors, as WCAG exempts inactive components; under high contrast it fades no further
    /// than keeps [`INK_CONTRAST`] on `ground`, taking up to [`FAINT_STEPS`] steps back towards
    /// `ink` (see [`Contrast::High`]).
    pub fn faint(&self, ink: Color32, ground: Color32, amount: f32) -> Color32 {
        if !self.is_high_contrast() {
            return mix(ink, ground, amount);
        }
        (0..=FAINT_STEPS)
            .map(|step| mix(ink, ground, amount * f32::from(FAINT_STEPS - step) / f32::from(FAINT_STEPS)))
            .find(|faint| least_contrast(*faint, ground) >= INK_CONTRAST)
            .unwrap_or(ink)
    }

    /// How opaque egui draws a disabled `Ui` in this theme: [`DISABLED_OPACITY`], or
    /// [`DISABLED_OPACITY_HIGH`] (not faded: [`Palette::disabled_style`]) under high contrast.
    pub fn disabled_alpha(&self) -> f32 {
        self.by_contrast(DISABLED_OPACITY, DISABLED_OPACITY_HIGH)
    }

    /// The width of a border, divider or outline: [`LINE_WIDTH`], or [`LINE_WIDTH_HIGH`]
    /// under high contrast.
    pub fn line_width(&self) -> f32 {
        self.by_contrast(LINE_WIDTH, LINE_WIDTH_HIGH)
    }

    /// The width of a keyboard focus ring: [`FOCUS_WIDTH`], or [`FOCUS_WIDTH_HIGH`] under high
    /// contrast.
    pub fn focus_width(&self) -> f32 {
        self.by_contrast(FOCUS_WIDTH, FOCUS_WIDTH_HIGH)
    }

    /// The width of a pressed button's border: [`PRESS_WIDTH`], or [`PRESS_WIDTH_HIGH`] under
    /// high contrast.
    pub fn press_width(&self) -> f32 {
        self.by_contrast(PRESS_WIDTH, PRESS_WIDTH_HIGH)
    }

    /// The width of an outline that calls for attention: [`EMPHASIS_WIDTH`], or
    /// [`EMPHASIS_WIDTH_HIGH`] under high contrast.
    pub fn emphasis_width(&self) -> f32 {
        self.by_contrast(EMPHASIS_WIDTH, EMPHASIS_WIDTH_HIGH)
    }

    /// A border, divider or outline in `colour`, [`Palette::line_width`] wide.
    pub fn line(&self, colour: Color32) -> Stroke {
        Stroke::new(self.line_width(), colour)
    }

    /// A pressed button's border in `colour`, [`Palette::press_width`] wide.
    pub fn press_line(&self, colour: Color32) -> Stroke {
        Stroke::new(self.press_width(), colour)
    }

    /// An outline that calls for attention in `colour`, [`Palette::emphasis_width`] wide.
    pub fn emphasis_line(&self, colour: Color32) -> Stroke {
        Stroke::new(self.emphasis_width(), colour)
    }

    /// The ring round what has the keyboard, [`Palette::focus_width`] wide: the accent's ink,
    /// or under high contrast the text's colour, which stands out on every fill and ground.
    pub fn focus_ring(&self) -> Stroke {
        Stroke::new(self.focus_width(), self.by_contrast(self.accent_ink, self.text))
    }

    /// A translucent shade over the page, `alpha` of 255: black on the light theme, white on
    /// the dark one. Hover, pressed and selection veils over rows and tool buttons.
    pub fn veil(&self, alpha: u8) -> Color32 {
        if self.is_dark() { Color32::from_white_alpha(alpha) } else { Color32::from_black_alpha(alpha) }
    }

    /// What pressing or hovering moves a solid fill towards: black on the light theme,
    /// white on the dark one.
    pub fn shade(&self) -> Color32 {
        if self.is_dark() { Color32::WHITE } else { Color32::BLACK }
    }

    /// The tinted fill of a tag in `colour`: the colour mixed into the opaque surface, so what
    /// lies under the tag (a glass ground, a hovered row) cannot take its ink's contrast away.
    pub fn tint(&self, colour: Color32) -> Color32 {
        mix(opaque(self.surface), opaque(colour), if self.is_dark() { MIX_TINT_DARK } else { MIX_TINT })
    }

    /// The ink of a tag's text and icon in `colour`: the colour itself where it reads on its
    /// [`Palette::tint`] at [`Palette::ink_floor`], else moved towards the text's colour in
    /// [`TAG_INK_STEPS`] steps until it does (the text's colour reads on every tint).
    pub fn tag_ink(&self, colour: Color32) -> Color32 {
        let (colour, fill) = (opaque(colour), self.tint(colour));
        contract::step_until(colour, self.text, TAG_INK_STEPS, |ink| contrast_ratio(ink, fill) >= self.ink_floor())
            .unwrap_or(self.text)
    }
}

/// What a message, banner or tag says about what it shows; its colours come from the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// An error or a destructive step.
    Danger,
    /// Something to look at before going on.
    Warning,
    /// Something done.
    Success,
    /// Something to know.
    Info,
    /// Something that matters less.
    Muted,
}

impl Tone {
    /// The soft fill behind it.
    pub fn fill(self, palette: &Palette) -> Color32 {
        match self {
            Tone::Danger => palette.danger_soft,
            Tone::Warning => palette.warning_soft,
            Tone::Success => palette.success_soft,
            Tone::Info => palette.accent_soft,
            Tone::Muted => palette.muted,
        }
    }

    /// The ink of its text and marks.
    pub fn ink(self, palette: &Palette) -> Color32 {
        match self {
            Tone::Danger => palette.danger,
            Tone::Warning => palette.warning,
            Tone::Success => palette.success,
            Tone::Info => palette.accent_ink,
            Tone::Muted => palette.text_muted,
        }
    }

    /// The solid `(fill, ink)` of a badge or pill drawn over a picture, AA in both themes:
    /// the solid slots for danger, warning and success, the solid accent for info, the
    /// overlay's neutral for muted.
    pub fn solid(self, palette: &Palette) -> (Color32, Color32) {
        match self {
            Tone::Danger => (palette.danger, palette.on_danger),
            Tone::Warning => (palette.warning_solid, palette.on_warning),
            Tone::Success => (palette.success_solid, palette.on_success),
            Tone::Info => (palette.accent_solid, palette.on_accent_solid),
            Tone::Muted => (palette.overlay_neutral, palette.on_overlay_neutral),
        }
    }
}
