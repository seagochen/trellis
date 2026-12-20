//! The one look every program built on Trellis has: the colours of the
//! light and dark themes ([`Palette`]), the spacing, radius, height and type scales, the
//! line widths, and egui's styles made from them ([`install`]). Nothing else makes a colour
//! or a size: the parts of this crate and the programs read them here, so a change of look
//! is a change of this file alone. Controls take no colour; a drawing function (text, an
//! icon, a border, a label, a chip) takes an [`Ink`], [`Fill`] or [`Edge`]: a palette slot,
//! a data colour (a [`chart::ClassColour`], one the program gives at run time entering through
//! [`chart::data_colour`]) or a colour of the program's own [`Scheme`], which [`install_scheme`]
//! keeps in the context and which is checked against the same [`contract`] as the built-ins.
//!
//! A theme is light or dark × a [`Material`] × a [`Contrast`]. egui's own light and dark
//! themes carry the first (so following the system's theme keeps working); the other two make
//! up a [`Look`], which [`install_look`] keeps in the context and writes into both of egui's
//! styles. [`Palette::of`] reads both, so a part asks for its colours the same way in every
//! theme. High contrast ignores glass: its colours need an opaque ground. [`Look::with_system`]
//! merges the user's choice with the system's settings and whether the window has a system
//! material behind it (glass falls back to solid without one). A [`Theme`] is a look in light
//! or dark: [`Theme::ALL`] lists the six that differ once in effect, each named.
#![expect(clippy::disallowed_methods, reason = "the look: where every colour is made from numbers, once")]

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Ui, Vec2};
/// What [`Look::with_system`] takes, re-exported so a program with only the egui feature can
/// name it: the one item this crate re-exports from another Trellis crate.
pub use trellis_winframe::SystemLook;

pub mod annotate;
pub mod chart;
pub mod contract;
mod focus;
mod ink;
pub mod scheme;
mod theme;
pub use annotate::AnnotateColours;
pub use chart::{ChartColours, MarkerShape};
pub use focus::{focus_ring_for, paint_focus_ring};
pub use ink::{Edge, Fill, Ink};
pub use scheme::{
    BorderColour, DataHue, FillColour, Handle, Scheme, SchemeError, SchemeErrors, TextColour, Usage, install_scheme,
    uninstall_scheme,
};
pub use theme::Theme;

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
    /// tone's icon and edge, a chosen row's bar, a chart's markers and dashes). Text that cannot
    /// be used now (a disabled control, an entry or a step that does not apply) is exempt from
    /// 7:1, as WCAG exempts inactive components, so that it stands back from what can be used;
    /// it still keeps [`INK_CONTRAST`] on its ground as shown, so it reads ([`Palette::faint`],
    /// [`Palette::disabled_alpha`]).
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
    /// The everyday look: solid, standard contrast. [`install`] installs it.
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

    /// The look installed in `ctx` by [`install_look`]; the standard one before any is.
    pub fn of_ctx(ctx: &egui::Context) -> Look {
        ctx.data(|data| data.get_temp::<Look>(look_id())).unwrap_or_default()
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

/// Where the context keeps the [`Look`] installed.
fn look_id() -> egui::Id {
    egui::Id::new("trellis-look")
}

/// The width of a border, a divider and an outline; under high contrast, of one as thick as
/// people with low vision need.
pub const LINE_WIDTH: f32 = 1.0;
/// See [`LINE_WIDTH`].
pub const LINE_WIDTH_HIGH: f32 = 2.0;
/// The width of the ring round what has the keyboard; under high contrast, of a bold one.
pub const FOCUS_WIDTH: f32 = 1.0;
/// See [`FOCUS_WIDTH`].
pub const FOCUS_WIDTH_HIGH: f32 = 3.0;
/// The width of a pressed button's border; under high contrast, twice the bold line.
pub const PRESS_WIDTH: f32 = 2.0;
/// See [`PRESS_WIDTH`].
pub const PRESS_WIDTH_HIGH: f32 = 2.0 * LINE_WIDTH_HIGH;
/// The width of an outline that calls for attention (a drop zone dragged over, a canvas
/// navigator's view): half again a line, under high contrast half again the bold line.
pub const EMPHASIS_WIDTH: f32 = 1.5 * LINE_WIDTH;
/// See [`EMPHASIS_WIDTH`].
pub const EMPHASIS_WIDTH_HIGH: f32 = 1.5 * LINE_WIDTH_HIGH;

/// How strong [`Palette::veil`] is over a row or tool button under the pointer, of 255.
pub const VEIL_HOVER: u8 = 0x14;
/// How strong the veil is over an item of a bar (the status bar, the menu bar) under the
/// pointer or opened.
pub const VEIL_BAR: u8 = 0x1A;
/// How strong the veil is over a tab's close button under the pointer.
pub const VEIL_CLOSE: u8 = 0x1F;
/// How strong the veil is over the title bar's command centre under the pointer.
pub const VEIL_FIELD: u8 = 0x0F;
/// How strong the veil is over every other row of a data table.
pub const VEIL_STRIPE: u8 = 0x0A;

/// How far ([`mix`]) a solid fill moves towards [`Palette::shade`] under the pointer.
pub const MIX_HOVER: f32 = 0.12;
/// How far a solid fill moves towards [`Palette::shade`] pressed.
pub const MIX_PRESS: f32 = 0.24;
/// How far a pressed fill moves past its hovered one: a primary button's, a danger outline's.
pub const MIX_PRESS_STEP: f32 = 0.18;
/// How far a disabled button's fill moves towards the muted ground.
pub const MIX_DISABLED_FILL: f32 = 0.65;
/// How far a disabled button's text moves towards the surface.
pub const MIX_DISABLED_TEXT: f32 = 0.6;
/// How far a disabled mark (a tool button's icon, a link) fades into its ground
/// ([`Palette::faint`]).
pub const MIX_FAINT: f32 = 0.5;
/// How far text that does not apply (a disabled entry, a step not reached) fades into its
/// ground.
pub const MIX_INAPPLICABLE: f32 = 0.45;
/// How opaque egui draws a disabled `Ui` (its `disabled_alpha`): egui's own.
pub const DISABLED_ALPHA: f32 = 0.5;
/// See [`DISABLED_ALPHA`]: under high contrast, where faint text still keeps [`INK_CONTRAST`].
pub const DISABLED_ALPHA_HIGH: f32 = 0.8;
/// How many steps [`Palette::faint`] may take back towards the ink to keep it readable.
pub const FAINT_STEPS: u8 = 8;
/// How far a help icon at rest fades into the surface, until the pointer is over it.
pub const MIX_RESTING: f32 = 0.18;
/// How far a tag's colour is mixed into the surface for its fill ([`Palette::tint`]) in the
/// light themes.
pub const MIX_TINT: f32 = 0.14;
/// See [`MIX_TINT`]: in the dark themes, where a fainter tint would not show.
pub const MIX_TINT_DARK: f32 = 0.28;
/// How many steps a tag's colour may take towards the text's colour to read on its tint
/// ([`Palette::tag_ink`]).
pub const TAG_INK_STEPS: u8 = 8;
/// How many steps a colour scheme's left-out value takes towards the theme's text, surface
/// or built-in value until it keeps the contract ([`scheme`]).
pub const SCHEME_STEPS: u8 = 16;
/// How opaque a glass theme's page, surface and muted grounds are: enough that text keeps
/// [`TEXT_CONTRAST`] and quieter text [`INK_CONTRAST`] over a white or a black desktop.
pub const GLASS_ALPHA: u8 = 208;

/// The least contrast of body text on every ground, and of every text under high contrast:
/// WCAG's AAA.
pub const TEXT_CONTRAST: f32 = 7.0;
/// The least contrast quieter text and every ink drawn as text (a tone's, the accent's, a
/// tag's) keep on the grounds they sit on, their own soft fills included: WCAG's AA. Under
/// high contrast they keep [`TEXT_CONTRAST`] ([`Palette::ink_floor`]).
pub const INK_CONTRAST: f32 = 4.5;
/// The least contrast a control's edge (an input's, a checkbox's, a key cap's), and under high
/// contrast every border, keeps against the grounds beside it: WCAG 1.4.11's for what
/// identifies a control.
pub const EDGE_CONTRAST: f32 = 3.0;
/// The least contrast a divider or a card's edge keeps against the grounds beside it outside
/// high contrast: they only group what is readable on its own (WCAG 1.4.11 asks nothing of
/// them) and stay quiet, but never vanish, a glass one over any desktop included.
pub const DIVIDER_CONTRAST: f32 = 1.1;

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
const fn translucent(colour: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied_const(colour.r(), colour.g(), colour.b(), GLASS_ALPHA)
}

/// `colour` without its translucency: the colour itself, opaque.
pub fn opaque(colour: Color32) -> Color32 {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}

impl Palette {
    /// The palette of the theme `ui` is drawn in: its light or dark, in the [`Look`] installed,
    /// with the slots the [`Scheme`] installed changes ([`install_scheme`]).
    pub fn of(ui: &Ui) -> Palette {
        Palette::in_ctx(ui.ctx(), ui.visuals().dark_mode)
    }

    /// The palette of the theme `ctx` is in: for what is drawn before there is a `Ui`.
    pub fn of_ctx(ctx: &egui::Context) -> Palette {
        Palette::in_ctx(ctx, ctx.theme() == egui::Theme::Dark)
    }

    /// The palette of `ctx`'s look in light or `dark`, with the scheme installed in `ctx`.
    fn in_ctx(ctx: &egui::Context, dark: bool) -> Palette {
        let (look, scheme) =
            ctx.data(|data| (data.get_temp::<Look>(look_id()), data.get_temp::<Arc<Scheme>>(scheme::scheme_id())));
        let theme = Theme { look: look.unwrap_or_default().effective(), dark };
        scheme.map_or_else(|| theme.palette(), |scheme| scheme.palette(theme))
    }

    /// A help icon's ink at rest: [`Palette::info_ink`] faded [`MIX_RESTING`] into the
    /// opaque surface, or under high contrast the ink itself (states shown by more than
    /// colour). The look's contract holds it on the grounds as it holds the ink.
    pub fn info_resting(&self) -> Color32 {
        self.by_contrast(mix(self.info_ink, opaque(self.surface), MIX_RESTING), self.info_ink)
    }

    /// The ink of a disabled mark (a tool button's icon): the quieter text faded into the
    /// surface, or under high contrast the quieter text itself, egui's fade of the disabled
    /// `Ui` being the only one there ([`Palette::disabled_alpha`]).
    pub(crate) fn disabled_ink(&self) -> Color32 {
        self.by_contrast(mix(self.text_muted, self.surface, MIX_FAINT), self.text_muted)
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

    /// How opaque egui draws a disabled `Ui` in this theme: [`DISABLED_ALPHA`], or
    /// [`DISABLED_ALPHA_HIGH`] under high contrast.
    pub fn disabled_alpha(&self) -> f32 {
        self.by_contrast(DISABLED_ALPHA, DISABLED_ALPHA_HIGH)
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

    /// The shadow under a window or dialog in this theme.
    pub fn window_shadow(&self) -> Shadow {
        window_shadow(self.dark)
    }

    /// The shadow under a menu or popup in this theme.
    pub fn popup_shadow(&self) -> Shadow {
        popup_shadow(self.dark)
    }

    /// The shadow under a card the pointer is over in this theme.
    pub fn card_shadow(&self) -> Shadow {
        card_shadow(self.dark)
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

/// Behind caption and candidate bands over images: dark enough for white text over white.
pub const OVERLAY_BACKDROP: Color32 = Color32::from_black_alpha(170);
/// Corner radius of badges and pills drawn over images.
pub const OVERLAY_RADIUS: u8 = RADIUS_SMALL;
/// A window's close button under the pointer, in both themes: red, as every system draws it.
pub const WINDOW_CLOSE_HOVER: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
/// Text drawn on the overlay backdrop.
pub const OVERLAY_TEXT: Color32 = Color32::WHITE;
/// A window's close button's mark on [`WINDOW_CLOSE_HOVER`].
pub const WINDOW_CLOSE_INK: Color32 = Color32::WHITE;
/// The tint that leaves a picture's colours as they are, for `Painter::image`.
pub const NO_TINT: Color32 = Color32::WHITE;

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

/// The spacing scale: every gap, margin and padding is one of these.
pub const SPACE_XXS: f32 = 2.0;
/// See [`SPACE_XXS`].
pub const SPACE_XS: f32 = 4.0;
/// See [`SPACE_XXS`].
pub const SPACE_S: f32 = 8.0;
/// See [`SPACE_XXS`].
pub const SPACE_M: f32 = 12.0;
/// See [`SPACE_XXS`].
pub const SPACE_L: f32 = 16.0;
/// See [`SPACE_XXS`].
pub const SPACE_XL: f32 = 24.0;
/// See [`SPACE_XXS`].
pub const SPACE_XXL: f32 = 32.0;

/// Corner radii: of tags, key caps, badges and small parts.
pub const RADIUS_SMALL: u8 = 4;
/// Of controls: buttons, inputs, menus, tabs.
pub const RADIUS: u8 = 6;
/// Of cards, dialogs and windows.
pub const CARD_RADIUS: u8 = 8;

/// The height of a button, input or tab: one row of controls.
pub const CONTROL_HEIGHT: f32 = 28.0;
/// The height of a row of a tree, a list or a menu.
pub const ROW_HEIGHT: f32 = 24.0;
/// Side of a square tool button showing only an icon (`icon_action`), and the height of a
/// compact button over a canvas or in a bar.
pub const ACTION_SIZE: f32 = ROW_HEIGHT;
/// Side of the small × that dismisses a notice or removes a row's thing.
pub const DISMISS_SIZE: f32 = 22.0;
/// The height of a slider's row: egui sizes the handle from it (a fifth each side of the centre).
pub const SLIDER_HEIGHT: f32 = 18.0;
/// The height of the title bar.
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// The height of the status bar.
pub const STATUS_BAR_HEIGHT: f32 = 24.0;

/// The type scale: a page's title.
pub const TITLE_SIZE: f32 = 20.0;
/// An empty page's title, what the window waits for, a figure on a card.
pub const HEADLINE_SIZE: f32 = 18.0;
/// A card's, panel's or dialog's title.
pub const SECTION_SIZE: f32 = 15.0;
/// Body text, buttons and inputs: CJK glyphs need the half point.
pub const BODY_SIZE: f32 = 13.5;
/// Notes, hints and states: at 12 points CJK glyphs crowd.
pub const SMALL_SIZE: f32 = 12.5;
/// Captions of badges, counts and the status bar.
pub const LABEL_SIZE: f32 = 11.5;
/// Code and logs.
pub const CODE_SIZE: f32 = 13.0;
/// Text over images: at least 12 points so CJK glyphs stay legible.
pub const OVERLAY_SIZE: f32 = 12.0;

/// The inner margin of a text field people type in: with egui's 4 × 2, CJK glyphs touch
/// the border.
pub const FIELD_MARGIN: Margin = Margin::symmetric(8, 5);
/// A search box's.
pub const SEARCH_MARGIN: Margin = Margin::symmetric(12, 6);
/// The inner margin of a strip across a page or dialog: an error, a job.
pub const BANNER_MARGIN: Margin = Margin::symmetric(12, 8);
/// The padding around a tag's caption: a chip, a key cap.
pub const TAG_MARGIN: Margin = Margin::symmetric(6, 1);
/// The inner margin of a card.
pub const CARD_MARGIN: Margin = Margin::same(16);
/// The inner margin of a menu or popup.
pub const POPUP_MARGIN: Margin = Margin::same(4);
/// Room inside small boxes and strips: a view's tool strip, an attachment, a notebook cell.
pub const COMPACT_MARGIN: Margin = Margin::symmetric(SPACE_S as i8, SPACE_XS as i8);
/// Room around a line of words under a tool strip: a hint, a note, a legend.
pub const STRIP_MARGIN: Margin = Margin::symmetric(SPACE_S as i8, SPACE_XXS as i8);
/// The inner margin of a window or dialog.
pub const WINDOW_MARGIN: Margin = Margin::same(16);

/// Dialog widths: a question, a form, a wide form or table.
pub const DIALOG_NARROW_WIDTH: f32 = 380.0;
/// See [`DIALOG_NARROW_WIDTH`].
pub const DIALOG_MEDIUM_WIDTH: f32 = 560.0;
/// See [`DIALOG_NARROW_WIDTH`].
pub const DIALOG_WIDE_WIDTH: f32 = 860.0;

/// The room kept between a dialog and the window's edges.
pub const DIALOG_CLEARANCE: f32 = 64.0;
/// The height a dialog's title, padding and fixed footer take from its scrolling body.
pub const DIALOG_CHROME_HEIGHT: f32 = 180.0;
/// The height a dialog's footer takes below its body: its spacing, a button and the frame's padding.
pub const DIALOG_FOOTER_ROOM: f32 = 64.0;

/// The widest a floating notice grows before its text wraps.
pub const TOAST_MAX_WIDTH: f32 = 460.0;
/// Side of the dot that gives a floating notice's tone.
pub const TOAST_DOT: f32 = 8.0;
/// How far over the window's bottom edge the lowest floating message stands: over a status
/// bar, by the gap that parts two messages.
pub const FLOOR_BASE: f32 = STATUS_BAR_HEIGHT + FLOOR_GAP;
/// The room between two floating messages stacked at the window's bottom.
pub const FLOOR_GAP: f32 = SPACE_S;

/// A choice list's narrowest width, and its widest and tallest before it scrolls.
pub const MENU_MIN_WIDTH: f32 = 120.0;
/// See [`MENU_MIN_WIDTH`].
pub const MENU_MAX_WIDTH: f32 = 320.0;
/// See [`MENU_MIN_WIDTH`].
pub const MENU_MAX_HEIGHT: f32 = 320.0;
/// The width of the notification centre's list, and its height before it scrolls.
pub const NOTIFICATIONS_WIDTH: f32 = 400.0;
/// See [`NOTIFICATIONS_WIDTH`].
pub const NOTIFICATIONS_HEIGHT: f32 = 360.0;
/// The width of a suggestion list under the text it completes, and its height before it scrolls.
pub const SUGGESTIONS_WIDTH: f32 = 360.0;
/// See [`SUGGESTIONS_WIDTH`].
pub const SUGGESTIONS_HEIGHT: f32 = 180.0;

/// A tall row of a side navigation (an icon and a page's name).
pub const NAV_ROW_HEIGHT: f32 = SPACE_XXL;
/// How far a tree's level is set in past its parent's.
pub const TREE_INDENT: f32 = SPACE_S;
/// The room a tree row whose trailing controls can give way keeps for its name before them.
pub const TREE_NAME_MIN_WIDTH: f32 = 100.0;
/// The side of an activity bar's button, and the bar's width.
pub const ACTIVITY_SIZE: f32 = 48.0;
/// A tab's height in a tab strip (the editor's tabs), as a part's title row.
pub const TAB_HEIGHT: f32 = TITLE_BAR_HEIGHT;
/// The least width of an editor tab.
pub const TAB_MIN_WIDTH: f32 = 120.0;
/// The least width of a segment of a segmented control, and of a step.
pub const SEGMENT_MIN_WIDTH: f32 = 104.0;
/// The least width of a step of a flow.
pub const STEP_MIN_WIDTH: f32 = 72.0;
/// The height of a count badge (on a tab, on an activity button).
pub const BADGE_HEIGHT: f32 = ICON_SIZE;
/// Where a menu item's text starts, past the room for its tick.
pub const MENU_TEXT_INSET: f32 = SPACE_XL + SPACE_XXS;
/// The height of a progress track.
pub const PROGRESS_HEIGHT: f32 = 6.0;
/// The height of a single-line bar over a picture.
pub const OVERLAY_BAR_HEIGHT: f32 = 22.0;
/// The width of a form's label column ([`crate::layout::form_row`]): room for a long label in
/// any language, wrapped within it.
pub const FORM_LABEL_WIDTH: f32 = 160.0;
/// The room between a form's label column and its controls.
pub const FORM_LABEL_GAP: f32 = SPACE_S;
/// The room between the cells of a grid (a table of figures, a matrix of switches), across and
/// down.
pub const GRID_GAP: Vec2 = Vec2::new(SPACE_L, SPACE_S - SPACE_XXS);
/// The least width of a number field ([`crate::controls::number_field`]): room for a few digits
/// and a short unit.
pub const NUMBER_FIELD_WIDTH: f32 = 64.0;
/// The least width of a board's column, and the least height of a board.
pub const KANBAN_COLUMN_MIN_WIDTH: f32 = 220.0;
/// The least height of a board.
pub const KANBAN_MIN_HEIGHT: f32 = 320.0;
/// The least width of a stat tile.
pub const STAT_TILE_MIN_WIDTH: f32 = 120.0;
/// How tall the fade over the foot of a scroll area with more below is.
pub const FADE_HEIGHT: f32 = SPACE_XXL + SPACE_XS;
/// The width of a data table's row number column.
pub const TABLE_NUMBER_WIDTH: f32 = 56.0;
/// The narrowest a data table's column starts.
pub const TABLE_COLUMN_MIN_WIDTH: f32 = 64.0;
/// The widest a data table's column starts.
pub const TABLE_COLUMN_MAX_WIDTH: f32 = 320.0;
/// The widest a quick pick's box is, and the narrowest.
pub const QUICK_WIDTH: f32 = 600.0;
/// See [`QUICK_WIDTH`].
pub const QUICK_MIN_WIDTH: f32 = 240.0;
/// How many rows a quick pick's list shows before it scrolls.
pub const QUICK_ROWS: f32 = 14.0;
/// The height of the bar under a canvas.
pub const VIEW_BAR_HEIGHT: f32 = 40.0;
/// The width of the zoom's percentage between the zoom buttons.
pub const ZOOM_PERCENT_WIDTH: f32 = 56.0;
/// The room kept around content fitted into a canvas, on each side.
pub const CANVAS_FIT_MARGIN: f32 = SPACE_XL;
/// How tall a canvas's navigator map is at most.
pub const NAVIGATOR_MAX_HEIGHT: f32 = 170.0;
/// The room inside a label drawn on a canvas, across and down.
pub const CANVAS_LABEL_PAD: Vec2 = Vec2::new(SPACE_XS, SPACE_XXS);
/// The least size of text drawn at a canvas's zoom ([`crate::canvas::zoomed_font`]): a glyph
/// still drawn when the content is zoomed far out.
pub const CANVAS_TEXT_MIN_SIZE: f32 = 4.0;
/// The greatest size of text drawn at a canvas's zoom: a glyph still fits the font atlas when
/// the content is zoomed far in.
pub const CANVAS_TEXT_MAX_SIZE: f32 = 128.0;
/// The width of the keys column in a shortcut table, the same in every group.
pub const SHORTCUT_KEYS_WIDTH: f32 = 240.0;
/// The room kept at the right of a shortcut row for its reset button.
pub const SHORTCUT_RESET_WIDTH: f32 = 90.0;
/// The least width of a shortcut's description.
pub const SHORTCUT_ACTION_MIN_WIDTH: f32 = 80.0;
/// A workbench side bar's width at first. It holds a source-control branch row whole: a
/// typical branch name at [`TREE_NAME_MIN_WIDTH`] with the more button and sync carrying its
/// counts, and a short name with every action at [`ACTION_SIZE`] buttons and
/// [`LABEL_SIZE`] counts.
pub const SIDE_BAR_WIDTH: f32 = 280.0;
/// The least a workbench side bar is dragged to.
pub const SIDE_BAR_MIN_WIDTH: f32 = 170.0;
/// A page's side navigation, its edge fixed (a project's sections).
pub const NAV_WIDTH: f32 = 216.0;
/// The strip of the editing area a side bar always leaves when the window narrows.
pub const EDITOR_MIN_WIDTH: f32 = 80.0;
/// A workbench auxiliary bar's width at first (an assistant at the right), and its least.
pub const AUXILIARY_WIDTH: f32 = 360.0;
/// See [`AUXILIARY_WIDTH`].
pub const AUXILIARY_MIN_WIDTH: f32 = 260.0;
/// A workbench panel's height at first (under the editing area), and the least it is dragged to.
pub const PANEL_HEIGHT: f32 = 200.0;
/// See [`PANEL_HEIGHT`].
pub const PANEL_MIN_HEIGHT: f32 = 90.0;
/// The room inside a workbench panel: its tab row runs to its top edge.
pub const PANEL_MARGIN: Margin = Margin { left: 8, right: 8, top: 0, bottom: 4 };
/// The least width of a menu bar's menu.
pub const MENU_BAR_MENU_WIDTH: f32 = 240.0;
/// The widest a title bar's command centre is, and the narrowest it is still shown.
pub const COMMAND_CENTRE_MAX_WIDTH: f32 = 600.0;
/// See [`COMMAND_CENTRE_MAX_WIDTH`].
pub const COMMAND_CENTRE_MIN_WIDTH: f32 = 120.0;
/// The share of the title bar's width the command centre takes, at most
/// [`COMMAND_CENTRE_MAX_WIDTH`].
pub const COMMAND_CENTRE_SHARE: f32 = 0.38;
/// A welcome page's title, its subtitle and a section's name.
pub const WELCOME_TITLE_SIZE: f32 = 32.0;
/// See [`WELCOME_TITLE_SIZE`].
pub const WELCOME_SUBTITLE_SIZE: f32 = HEADLINE_SIZE;
/// See [`WELCOME_TITLE_SIZE`].
pub const WELCOME_SECTION_SIZE: f32 = 19.0;
/// The widest a welcome page's column is.
pub const WELCOME_MAX_WIDTH: f32 = 960.0;
/// The side of a program's logo where it stands for the program: a welcome page, an About box.
pub const LOGO_SIZE: f32 = 64.0;
/// A preferences window's size at first.
pub const PREFERENCES_SIZE: f32 = 570.0;
/// The gap between a Markdown document's blocks (`trellis-markdown`).
pub const MARKDOWN_BLOCK_GAP: f32 = 6.0;
/// The inner margin of a Markdown code block or diagram.
pub const MARKDOWN_CODE_MARGIN: Margin = Margin::same(8);
/// The inner margin of a Markdown table.
pub const MARKDOWN_TABLE_MARGIN: Margin = Margin::same(6);
/// The inner margin of a Markdown quote, room on the left for its bar.
pub const MARKDOWN_QUOTE_MARGIN: Margin = Margin { left: 10, right: 4, top: 2, bottom: 2 };
/// The width of a Markdown quote's bar.
pub const MARKDOWN_QUOTE_BAR: f32 = 3.0;
/// How much larger bold Markdown text is than the text around it.
pub const MARKDOWN_STRONG_GROWTH: f32 = 0.5;
/// How much smaller inline code is than the text around it (never below [`SMALL_SIZE`]).
pub const MARKDOWN_CODE_SHRINK: f32 = 1.0;
/// The least size Markdown maths is set at, however small it is asked for or its scripts
/// shrink: a glyph still drawn.
pub const MARKDOWN_MATH_MIN_SIZE: f32 = 4.0;
/// The greatest size Markdown maths is set at, however large it is asked for: a glyph still
/// fits the font atlas.
pub const MARKDOWN_MATH_MAX_SIZE: f32 = 128.0;
/// The gap between a Markdown flowchart's layers, and between the nodes of a layer.
pub const MARKDOWN_FLOW_LAYER_GAP: f32 = 48.0;
/// See [`MARKDOWN_FLOW_LAYER_GAP`].
pub const MARKDOWN_FLOW_NODE_GAP: f32 = 16.0;
/// How far a flowchart's link bends out for each layer it passes over.
pub const MARKDOWN_FLOW_BEND: f32 = 26.0;
/// How far apart the middles of flowchart links joining the same two nodes run (one each
/// way, or the same way twice): room for a link's text between them.
pub const MARKDOWN_FLOW_LANE: f32 = SPACE_XL;
/// The room round a flowchart node's text, across and down: a box's, and a diamond's.
pub const MARKDOWN_FLOW_BOX_PAD: Vec2 = Vec2::new(20.0, 12.0);
/// See [`MARKDOWN_FLOW_BOX_PAD`].
pub const MARKDOWN_FLOW_DIAMOND_PAD: Vec2 = Vec2::new(28.0, 18.0);
/// The room round a flowchart, past its nodes and bent links.
pub const MARKDOWN_FLOW_EDGE: f32 = SPACE_XS;
/// The width of a flowchart's links; under high contrast, as much bolder as a line is.
pub const MARKDOWN_FLOW_LINE: f32 = 1.3;
/// See [`MARKDOWN_FLOW_LINE`].
pub const MARKDOWN_FLOW_LINE_HIGH: f32 = MARKDOWN_FLOW_LINE * LINE_WIDTH_HIGH / LINE_WIDTH;
/// A dotted flowchart link's dash, and the gap between dashes.
pub const MARKDOWN_FLOW_DASH: f32 = 5.0;
/// See [`MARKDOWN_FLOW_DASH`].
pub const MARKDOWN_FLOW_DASH_GAP: f32 = SPACE_XS;
/// A flowchart arrowhead's length, and its half-width.
pub const MARKDOWN_FLOW_ARROW: Vec2 = Vec2::new(SPACE_S, SPACE_XS);

/// The room macOS's three window buttons take at the title bar's left end.
pub const WINDOW_MAC_BUTTONS: f32 = 72.0;
/// The width of a title bar's window button.
pub const WINDOW_BUTTON_WIDTH: f32 = 44.0;
/// How close to a window's edge the pointer resizes it, for a program that draws its frame.
pub const RESIZE_EDGE: f32 = 5.0;
/// Half the room a dragged edge can be grabbed in, either side of its line.
pub const EDGE_GRAB: f32 = SPACE_XS - LINE_WIDTH;
/// The room a thin upright or level separator takes across: a tool strip's, a menu's.
pub const SEPARATOR_ROOM: f32 = SPACE_S + LINE_WIDTH;
/// The most room a welcome page keeps above its column, however tall the page.
pub const WELCOME_TOP_MAX: f32 = 200.0;
/// The box a help icon (`controls::info`) takes, round the icon.
pub const INFO_BOX: Vec2 = Vec2::new(ICON_SIZE + SPACE_XS, ICON_SIZE + SPACE_S);
/// The room a choice list keeps past its widest entry: the tick, the margins and a scroll bar.
pub const CHOICE_ROOM: f32 = 3.0 * ICON_SIZE;
/// The room after a counted tool button's counts.
pub const COUNTED_PADDING: f32 = 3.0;
/// How far a counted tool button's counts start inside its icon square: a point after the
/// icon, in the square's own margin, so the counts take little of a crowded row.
pub const COUNTED_OVERLAP: f32 = (ACTION_SIZE - ICON_SIZE) / 2.0 - LINE_WIDTH;
/// Side of the soft circle behind an empty view's icon, and of the icon in it.
pub const EMPTY_BADGE: f32 = 88.0;
/// See [`EMPTY_BADGE`].
pub const EMPTY_BADGE_ICON: f32 = 48.0;

/// The corner radius of a chip.
pub const CHIP_RADIUS: u8 = RADIUS_SMALL;
/// A chip's total padding across, and down.
pub const CHIP_PAD_X: f32 = 2.0 * TAG_MARGIN.left as f32;
/// See [`CHIP_PAD_X`].
pub const CHIP_PAD_Y: f32 = 2.0 * TAG_MARGIN.top as f32;
/// The side of a chip's leading icon.
pub const CHIP_ICON_SIZE: f32 = 11.0;
/// The room between a chip's icon and its caption.
pub const CHIP_ICON_GAP: f32 = 3.0;

/// How far a corner status badge over a picture sits in from its edges.
pub const OVERLAY_BADGE_INSET: f32 = SPACE_XS;
/// The room inside a corner status badge, across and down.
pub const OVERLAY_BADGE_PAD: Vec2 = Vec2::new(6.0, 2.0);
/// The room between a badge's icon and its text.
pub const OVERLAY_BADGE_ICON_GAP: f32 = SPACE_XS;
/// How opaque a badge's border, tinted with its ink, is (of 255): it parts the badge from a
/// light or dark photo.
pub const OVERLAY_BADGE_BORDER_ALPHA: u8 = 56;
/// The room across inside a single-line bar over a picture.
pub const OVERLAY_BAR_PAD_X: f32 = 6.0;
/// The room inside an action pill in a bar over a picture, across and down.
pub const OVERLAY_PILL_PAD: Vec2 = Vec2::new(5.0, 1.5);
/// How far a pill sits in from the bar's right end, and the least room above and below it.
pub const OVERLAY_PILL_INSET: f32 = SPACE_XXS;
/// The least room between a bar's text and its pill.
pub const OVERLAY_PILL_GAP: f32 = SPACE_XS;
/// The most of a picture's height a wrapped caption bar covers.
pub const OVERLAY_CAPTION_SHARE: f32 = 0.4;

/// Side of an icon in a control, of one in a tag, and of a large one (an activity bar's).
pub const ICON_SIZE: f32 = 16.0;
/// See [`ICON_SIZE`].
pub const ICON_SMALL: f32 = 12.0;
/// The room from a folding mark's left edge to the title it folds: the mark
/// ([`ICON_SMALL`]) and a gap. Every folding title keeps it ([`crate::icons::paint_fold_before`]),
/// egui's collapsing headers too (their indent).
pub const FOLD_LEAD: f32 = ICON_SMALL + SPACE_XS;
/// See [`ICON_SIZE`].
pub const ICON_LARGE: f32 = 24.0;
/// The smallest side an icon is drawn with its depth: smaller, the lighter copy would blur the
/// line art (16 points has no room for it).
pub const ICON_DEPTH_MIN: f32 = ICON_LARGE;
/// How far an icon's depth copy lies down and right, as a share of the icon's side (1.2 units
/// of its 24 grid).
pub const ICON_DEPTH_SHIFT: f32 = 1.2 / 24.0;
/// How strong an icon's depth copy is against its ink.
pub const ICON_DEPTH_ALPHA: f32 = 0.3;

/// The ink of an icon's depth copy: the icon's `ink`, lighter (design-product-icons).
pub fn icon_depth(ink: Color32) -> Color32 {
    ink.gamma_multiply(ICON_DEPTH_ALPHA)
}

/// Install both themes' styles in the standard look. egui follows the system theme until the
/// program picks one. The same as [`install_look`] with [`Look::STANDARD`].
pub fn install(ctx: &egui::Context) {
    install_look(ctx, Look::STANDARD);
}

/// Install both themes' styles in `look`, and keep `look` in `ctx` for [`Palette::of`]. Call
/// it again to change the look; light or dark stays egui's theme (the system's, until the
/// program picks one). With a [`Scheme`] installed ([`install_scheme`]), the styles take its
/// palettes.
pub fn install_look(ctx: &egui::Context, look: Look) {
    let look = look.effective();
    ctx.data_mut(|data| data.insert_temp(look_id(), look));
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        let palette = Palette::in_ctx(ctx, dark);
        ctx.style_mut_of(theme, |style| apply(style, &palette));
    }
    ctx.add_plugin(focus::FocusRing::default());
}

/// Set `style` from `palette`: the type scale, spacing, and every widget state's colours.
pub fn apply(style: &mut egui::Style, palette: &Palette) {
    style.text_styles = [
        (TextStyle::Small, FontId::new(SMALL_SIZE, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(BODY_SIZE, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(BODY_SIZE, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(SECTION_SIZE, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(CODE_SIZE, FontFamily::Monospace)),
    ]
    .into();
    apply_spacing(&mut style.spacing);
    style.interaction.tooltip_delay = 0.5;
    style.visuals = visuals(palette);
}

/// The spacing egui's own widgets take.
fn apply_spacing(spacing: &mut egui::style::Spacing) {
    spacing.item_spacing = Vec2::new(SPACE_S, SPACE_S - SPACE_XXS);
    spacing.button_padding = Vec2::new(SPACE_M, SPACE_XS);
    spacing.interact_size = Vec2::new(ROW_HEIGHT + SPACE_M, CONTROL_HEIGHT);
    spacing.window_margin = WINDOW_MARGIN;
    spacing.menu_margin = POPUP_MARGIN;
    spacing.indent = FOLD_LEAD;
    spacing.combo_width = 120.0;
    spacing.slider_rail_height = SPACE_XS;
    spacing.icon_width = ICON_SIZE;
    spacing.icon_width_inner = 9.0;
    spacing.icon_spacing = SPACE_S - SPACE_XXS;
    spacing.scroll = egui::style::ScrollStyle::floating();
    spacing.scroll.bar_width = 10.0;
    spacing.scroll.floating_width = SPACE_XS;
    spacing.scroll.handle_min_length = 20.0;
}

/// egui's visuals in `palette`.
fn visuals(palette: &Palette) -> egui::Visuals {
    let mut visuals = if palette.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = palette.page;
    // Windows, menus and inputs float over content of any colour: opaque in glass too.
    visuals.window_fill = opaque(palette.surface);
    visuals.window_stroke =
        palette.line(if palette.is_high_contrast() { palette.border_strong } else { palette.border });
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS);
    visuals.window_shadow = palette.window_shadow();
    visuals.popup_shadow = palette.popup_shadow();
    visuals.window_highlight_topmost = false;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    visuals.slider_trailing_fill = false;
    visuals.faint_bg_color = palette.muted;
    visuals.extreme_bg_color = opaque(palette.surface);
    visuals.text_edit_bg_color = Some(opaque(palette.surface));
    visuals.code_bg_color = palette.muted;
    visuals.hyperlink_color = palette.accent_ink;
    visuals.error_fg_color = palette.danger;
    visuals.warn_fg_color = palette.warning;
    visuals.weak_text_color = Some(palette.text_muted);
    visuals.override_text_color = None;
    visuals.selection.bg_fill = palette.accent_soft;
    // A focused text field's border: its resting one, the look's ring drawn over it.
    visuals.selection.stroke = palette.line(palette.border_strong);
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.text);
    visuals.collapsing_header_frame = false;
    visuals.striped = false;
    visuals.indent_has_left_vline = false;
    visuals.disabled_alpha = palette.disabled_alpha();
    widget_visuals(&mut visuals.widgets, palette);
    visuals
}

/// Every widget state's colours: inputs and checkboxes take the stronger border so they
/// read as controls; cards keep the soft one.
fn widget_visuals(widgets: &mut egui::style::Widgets, palette: &Palette) {
    let radius = CornerRadius::same(RADIUS);
    widgets.noninteractive.bg_fill = palette.surface;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke = palette.line(palette.border);
    widgets.noninteractive.fg_stroke = palette.line(palette.text);
    widgets.noninteractive.corner_radius = radius;
    // egui draws a control with the keyboard, one pressed and a drop zone under a dragged
    // thing in the active state: a pressed border in the accent's ink, never the focus ring,
    // which the look adds itself ([`focus_ring_for`]).
    for (state, fill, border) in [
        (&mut widgets.inactive, palette.surface, palette.line(palette.border_strong)),
        (&mut widgets.hovered, palette.muted, palette.line(palette.text_muted)),
        (&mut widgets.active, palette.accent_soft, palette.press_line(palette.accent_ink)),
        (&mut widgets.open, palette.surface, palette.line(palette.accent_ink)),
    ] {
        state.bg_fill = palette.surface;
        state.weak_bg_fill = fill;
        state.bg_stroke = border;
        state.fg_stroke = palette.line(palette.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    // Checkbox and radio marks, slider rails.
    widgets.inactive.bg_fill = palette.muted;
    widgets.hovered.bg_fill = palette.muted;
    widgets.active.bg_fill = palette.accent_soft;
}

/// The shadow under a window or dialog.
pub fn window_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(if dark { 140 } else { 22 }) }
}

/// The shadow under a menu or popup.
pub fn popup_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(if dark { 140 } else { 22 }) }
}

/// The shadow under a card the pointer is over.
pub fn card_shadow(dark: bool) -> Shadow {
    Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 22 }) }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's settings: `high_contrast` and `reduce_transparency`, each said or not.
    fn system(high_contrast: Option<bool>, reduce_transparency: Option<bool>) -> SystemLook {
        SystemLook { high_contrast, reduce_transparency }
    }

    #[test]
    fn unknown_or_quiet_system_settings_leave_the_user_s_choice() {
        for look in [Look::STANDARD, Look::GLASS, Look::HIGH_CONTRAST] {
            assert_eq!(look.with_system(SystemLook::default(), true), look, "{look:?}");
            assert_eq!(look.with_system(system(Some(false), Some(false)), true), look, "{look:?}");
        }
    }

    #[test]
    fn the_system_s_high_contrast_wins_and_drops_glass() {
        for look in [Look::STANDARD, Look::GLASS, Look::HIGH_CONTRAST] {
            assert_eq!(look.with_system(system(Some(true), None), true), Look::HIGH_CONTRAST, "{look:?}");
        }
        assert_eq!(
            Look::GLASS.with_system(system(Some(true), Some(false)), true),
            Look::HIGH_CONTRAST,
            "glass is dropped even where transparency is welcome"
        );
    }

    #[test]
    fn less_transparency_or_no_material_makes_glass_solid() {
        assert_eq!(Look::GLASS.with_system(system(None, Some(true)), true), Look::STANDARD);
        assert_eq!(Look::GLASS.with_system(SystemLook::default(), false), Look::STANDARD, "no material behind");
        assert_eq!(Look::GLASS.with_system(system(Some(false), Some(true)), false), Look::STANDARD);
        assert_eq!(Look::GLASS.with_system(system(None, Some(false)), true), Look::GLASS);
    }

    #[test]
    fn a_solid_choice_stays_solid_whatever_the_material() {
        assert_eq!(Look::STANDARD.with_system(system(Some(false), Some(false)), true), Look::STANDARD);
        assert_eq!(Look::STANDARD.with_system(SystemLook::default(), false), Look::STANDARD);
        assert_eq!(Look::HIGH_CONTRAST.with_system(system(Some(false), None), false), Look::HIGH_CONTRAST);
    }

    /// The page, surface and muted grounds of `palette`: what text and lines sit on.
    fn grounds(palette: &Palette) -> [Color32; 3] {
        contract::grounds(palette).map(|(_, ground)| ground)
    }

    /// Every built-in theme's breaches of one rule of the contract ([`contract`]), each with
    /// its theme's label: empty when every theme keeps it.
    fn breaches_of(rule: fn(&Palette) -> Vec<contract::Breach>) -> Vec<String> {
        Theme::ALL
            .into_iter()
            .flat_map(|theme| {
                rule(&theme.palette()).into_iter().map(move |breach| format!("{}: {breach}", theme.label()))
            })
            .collect()
    }

    /// Body text is readable on every ground: 7:1 in every theme, glass over any desktop.
    #[test]
    fn text_is_readable_on_every_surface_in_every_theme() {
        assert_eq!(breaches_of(contract::text_breaches), Vec::<String>::new());
    }

    /// The contract of every ink with the ground it actually sits on: 4.5:1 in the standard
    /// and glass themes (glass over any desktop), 7:1 under high contrast. In all six themes.
    #[test]
    fn every_ink_reads_on_the_grounds_it_sits_on() {
        assert_eq!(breaches_of(contract::ink_breaches), Vec::<String>::new());
    }

    /// The whole contract, every rule at once: what a colour scheme's palettes are held to.
    #[test]
    fn every_built_in_palette_keeps_the_whole_contract() {
        assert_eq!(breaches_of(contract::palette_breaches), Vec::<String>::new());
    }

    /// A breach says its rule, its slots, the contrast found and the one asked.
    #[test]
    fn a_breach_names_its_rule_slots_and_contrasts() {
        let palette = Palette { text_muted: LIGHT.surface, ..LIGHT };
        let breaches = contract::ink_breaches(&palette);
        let breach = breaches.iter().find(|breach| breach.ground == "surface").expect("muted text on the surface");
        assert_eq!((breach.rule, breach.ink.as_str(), breach.least), (contract::Rule::Ink, "text-muted", INK_CONTRAST));
        assert_eq!(breach.to_string(), "ink on the grounds it sits on: text-muted on surface: 1.00:1, at least 4.5:1");
    }

    /// A chart's plot is its own slot, apart from the surface, and the contract holds the
    /// series' hues, the "Other" grey and the axes on it; and the status text drawn on a canvas, in the ink that reads there,
    /// at body text's contrast. A glass chart is drawn on its solid theme's opaque grounds.
    #[test]
    fn the_chart_s_marks_and_a_canvas_s_text_keep_the_contract() {
        let grey = Color32::from_rgb(0x77, 0x77, 0x77);
        let warm = Color32::from_rgb(0xF5, 0xF0, 0xE6);
        assert_eq!(contract::chart_breaches(&Palette { surface: warm, ..LIGHT }), Vec::new(), "not the plot");
        let breaches = contract::chart_breaches(&Palette { plot: warm, ..LIGHT });
        assert!(breaches.iter().all(|breach| breach.rule == contract::Rule::Chart && breach.ground == "plot"));
        assert!(breaches.iter().any(|breach| breach.ink.starts_with("series")), "{breaches:?}");
        let canvas = contract::canvas_breaches(&Palette { canvas: grey, ..DARK });
        assert_eq!(canvas.len(), 1);
        assert_eq!(
            (canvas[0].rule, canvas[0].ground.as_str(), canvas[0].least),
            (contract::Rule::Canvas, "canvas", TEXT_CONTRAST)
        );
        for (glass, solid) in [(GLASS_LIGHT, LIGHT), (GLASS_DARK, DARK)] {
            assert_eq!(glass.chart(), solid.chart());
        }
    }

    /// The accent's ink is its fill wherever the fill reads as ink, and its own colour only
    /// where it does not (the dark themes, whose fill must carry white text, and glass).
    #[test]
    fn the_accent_s_ink_splits_from_its_fill_only_where_the_fill_cannot_be_read() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let fill_reads = grounds(&palette)
                .into_iter()
                .chain([palette.accent_soft])
                .all(|ground| least_contrast(palette.accent, ground) >= palette.ink_floor());
            assert_eq!(palette.accent_ink == palette.accent, fill_reads, "{}", theme.label());
        }
    }

    /// A tag's text and icon read on its fill whatever its colour (a class's, a tone's ink or
    /// fill, the extremes), and the fill is opaque, so the ground under the tag (a glass one
    /// over any desktop) cannot take that away.
    #[test]
    fn a_tag_s_ink_reads_on_its_tint_whatever_its_colour() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let named = [palette.accent, palette.accent_ink, palette.danger, palette.warning, palette.success];
            let extremes =
                [Color32::WHITE, Color32::BLACK, Color32::GRAY, Color32::YELLOW, Color32::from_rgb(0, 255, 255)];
            for colour in palette.chart().categorical.into_iter().chain(named).chain(extremes) {
                let (ink, fill) = (palette.tag_ink(colour), palette.tint(colour));
                assert!(fill.is_opaque(), "{}: {fill:?}", theme.label());
                let ratio = contrast_ratio(ink, fill);
                assert!(
                    ratio >= palette.ink_floor(),
                    "{}: {colour:?} as {ink:?} on {fill:?}: {ratio:.2}",
                    theme.label()
                );
            }
        }
    }

    /// A control's edge (an input's, an unticked checkbox's, a key cap's: egui's resting
    /// border, which is `border_strong`) stands 3:1 against every ground beside it, and a
    /// divider or card edge never vanishes: 1.1:1, 3:1 under high contrast. Glass over any
    /// desktop.
    #[test]
    fn edges_stand_out_against_the_grounds_beside_them() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let ctx = egui::Context::default();
            theme.install(&ctx);
            let resting = ctx.style_of(theme.egui_theme()).visuals.widgets.inactive.bg_stroke.color;
            assert_eq!(resting, palette.border_strong, "{}", theme.label());
        }
        assert_eq!(breaches_of(contract::edge_breaches), Vec::<String>::new());
    }

    /// The least distance between two status colours under high contrast, in OKLab ΔE ×100
    /// (the measure the chart's hues are held to): the data-viz method's normal-vision floor
    /// for colours meant to be told apart, the one neighbouring series keep. The 7:1 floor
    /// drives every status ink of the light theme dark, towards each other; this keeps them
    /// apart for normal vision. Colour-vision deficiency is not held to it (red and orange meet
    /// there by nature): a tone's icon carries it for every vision.
    const STATUS_DISTANCE: f64 = 15.0;

    /// Under high contrast danger, warning and success stand apart as inks (text, icons) and
    /// as solid fills (badges): a warning is never read as an error.
    #[test]
    fn status_colours_stand_apart_under_high_contrast() {
        use chart::tests::{delta_e, linear};
        for theme in Theme::ALL.into_iter().filter(|theme| theme.look.contrast == Contrast::High) {
            let palette = theme.palette();
            for (what, set) in [
                ("ink", [palette.danger, palette.warning, palette.success]),
                ("solid", [palette.danger, palette.warning_solid, palette.success_solid]),
            ] {
                for (index, a) in set.iter().enumerate() {
                    for b in &set[index + 1..] {
                        let distance = delta_e(linear(*a), linear(*b));
                        let label = theme.label();
                        assert!(distance >= STATUS_DISTANCE, "{label}: {what} {a:?} and {b:?}: ΔE {distance:.1}");
                    }
                }
            }
        }
    }

    /// Text that cannot be used now (a disabled control, an entry or a step that does not
    /// apply) is exempt from the text floors, as WCAG exempts inactive components, but under
    /// high contrast it still reads at [`INK_CONTRAST`] on its ground as shown: faded by
    /// [`Palette::faint`] where Trellis fades it, by egui's `disabled_alpha` in a disabled
    /// `Ui`. In the other themes `faint` is the plain mix and egui's fade its own.
    #[test]
    fn faint_text_still_reads_under_high_contrast() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let ctx = egui::Context::default();
            theme.install(&ctx);
            let alpha = ctx.style_of(theme.egui_theme()).visuals.disabled_alpha;
            assert_eq!(alpha, palette.disabled_alpha(), "{}", theme.label());
            if !palette.is_high_contrast() {
                for ((what, ink), (_, ground)) in contract::inks_on_their_grounds(&palette) {
                    for amount in [MIX_FAINT, MIX_INAPPLICABLE, MIX_DISABLED_TEXT] {
                        let faint = palette.faint(ink, ground, amount);
                        assert_eq!(faint, mix(ink, ground, amount), "{}: {what}", theme.label());
                    }
                }
            }
        }
        assert_eq!(breaches_of(contract::faint_breaches), Vec::<String>::new());
    }

    /// A translucent ground can match any ink between its colours over black and over white.
    #[test]
    fn the_least_contrast_on_glass_takes_any_desktop() {
        let grey = Color32::from_gray(0x80);
        assert_eq!(least_contrast(grey, Color32::from_white_alpha(0x80)), 1.0);
        assert_eq!(least_contrast(Color32::BLACK, Color32::WHITE), contrast_ratio(Color32::BLACK, Color32::WHITE));
        let glass = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, GLASS_ALPHA);
        let worst = contrast_ratio(Color32::BLACK, over(glass, Color32::BLACK));
        assert_eq!(least_contrast(Color32::BLACK, glass), worst);
    }

    /// WCAG AA for every fill and its text, at rest, hovered and pressed as buttons show them
    /// (the accent through its hover colour and [`press_from`], the others moved towards the
    /// shade); AAA (7:1) under high contrast. No theme and no fill is let off.
    #[test]
    fn text_on_solid_fills_is_readable_in_every_theme() {
        assert_eq!(breaches_of(contract::solid_breaches), Vec::<String>::new());
    }

    /// High contrast: the accent and the focus ring 3:1 against every ground (a focus ring, a
    /// chosen tab's bar), the ring's inner line on a primary button, text and the accent on a
    /// chosen row 7:1, the bolder widths.
    #[test]
    fn high_contrast_meets_aaa_and_its_borders_stand_out() {
        for palette in [HIGH_CONTRAST_LIGHT, HIGH_CONTRAST_DARK] {
            assert!(palette.is_high_contrast() && !palette.is_glass());
            assert_eq!(palette.line_width(), LINE_WIDTH_HIGH);
            assert_eq!(palette.focus_width(), FOCUS_WIDTH_HIGH);
        }
        assert_eq!(breaches_of(contract::high_contrast_breaches), Vec::<String>::new());
    }

    /// Glass: the page, surface and muted grounds are translucent, everything that needs a
    /// steady ground (a canvas, a log, fills and inks) is the solid theme's.
    #[test]
    fn glass_grounds_are_translucent_and_the_rest_solid() {
        for (glass, solid) in [(GLASS_LIGHT, LIGHT), (GLASS_DARK, DARK)] {
            for ground in [glass.page, glass.surface, glass.muted] {
                assert_eq!(ground.a(), GLASS_ALPHA);
            }
            assert_eq!(opaque(glass.surface), solid.surface);
            assert_eq!((glass.canvas, glass.log, glass.log_ink), (solid.canvas, solid.log, solid.log_ink));
            assert_eq!((glass.accent, glass.text), (solid.accent, solid.text));
            assert!(glass.canvas.is_opaque() && glass.log.is_opaque());
            assert_eq!((glass.line_width(), glass.focus_width()), (LINE_WIDTH, FOCUS_WIDTH));
        }
    }

    /// Each look's palette knows its light or dark and its look; high contrast drops glass;
    /// the tints and shadows follow light or dark, not the colours.
    #[test]
    fn every_palette_knows_its_theme() {
        let high_glass = Look { material: Material::Glass, contrast: Contrast::High };
        assert_eq!(high_glass.effective(), Look::HIGH_CONTRAST);
        for look in Look::ALL.into_iter().chain([high_glass]) {
            for dark in [false, true] {
                let palette = look.palette(dark);
                assert_eq!(palette.is_dark(), dark);
                assert_eq!(palette.look, look.effective());
                assert_eq!(palette.shade(), if dark { Color32::WHITE } else { Color32::BLACK });
                assert_eq!(
                    palette.veil(0x14),
                    if dark { Color32::from_white_alpha(0x14) } else { Color32::from_black_alpha(0x14) }
                );
                assert_eq!(palette.window_shadow(), window_shadow(dark));
                assert_eq!(palette.popup_shadow(), popup_shadow(dark));
                assert_eq!(palette.card_shadow(), card_shadow(dark));
            }
        }
        assert_eq!(Look::STANDARD.palette(false), LIGHT);
        assert_eq!(Look::STANDARD.palette(true), DARK);
        assert_eq!(Look::default(), Look::STANDARD);
        assert_eq!((LIGHT.line_width(), LIGHT.focus_width()), (LINE_WIDTH, FOCUS_WIDTH));
    }

    /// Text on the overlay backdrop stays readable over a white picture.
    #[test]
    fn the_overlay_backdrop_carries_white_text_over_white() {
        const { assert!(OVERLAY_SIZE >= 12.0) };
        let blended = over(OVERLAY_BACKDROP, Color32::WHITE);
        let ratio = contrast_ratio(blended, OVERLAY_TEXT);
        assert!(ratio >= 4.5, "overlay backdrop over white: {ratio:.2}");
    }

    #[test]
    fn colours_mix_by_amount() {
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
        assert_eq!(mix(Color32::BLACK, Color32::from_rgb(200, 100, 50), 0.5), Color32::from_rgb(100, 50, 25));
    }

    /// Every look installs both of egui's styles from its palettes, keeps itself in the
    /// context for `Palette::of`, and leaves light or dark to egui's theme; `install` is the
    /// standard look again.
    #[test]
    fn every_look_is_installed_in_both_themes() {
        let ctx = egui::Context::default();
        for look in Look::ALL {
            install_look(&ctx, look);
            assert_eq!(Look::of_ctx(&ctx), look);
            for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
                ctx.set_theme(theme);
                let palette = look.palette(dark);
                let style = ctx.style_of(theme);
                assert_eq!(style.visuals.panel_fill, palette.page);
                assert_eq!(style.visuals.window_fill, opaque(palette.surface), "windows stay opaque");
                assert!(style.visuals.extreme_bg_color.is_opaque(), "inputs stay opaque");
                assert_eq!(style.visuals.dark_mode, dark);
                assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, palette.line_width());
                // The look rings what has the keyboard: egui's borders are never a second ring.
                assert_ne!(style.visuals.widgets.active.bg_stroke, palette.focus_ring());
                assert_ne!(style.visuals.selection.stroke, palette.focus_ring());
                assert_eq!(style.visuals.window_shadow, palette.window_shadow());
                assert_eq!(Palette::of_ctx(&ctx), palette);
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| assert_eq!(Palette::of(ui), palette));
                output.textures_delta.clear();
            }
        }
        install(&ctx);
        assert_eq!(Look::of_ctx(&ctx), Look::STANDARD);
        assert_eq!(Palette::of_ctx(&ctx), DARK);
    }

    /// Whatever has the keyboard gets one ring at the end of the pass in every look, a part
    /// that shows focus by a fill alone too.
    #[test]
    fn the_look_rings_what_has_the_keyboard() {
        for look in Look::ALL {
            let ctx = egui::Context::default();
            install_look(&ctx, look);
            let run = |ctx: &egui::Context| {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let response = ui.allocate_response(egui::vec2(80.0, 24.0), egui::Sense::click());
                    ui.ctx().memory_mut(|memory| memory.request_focus(response.id));
                });
                output.textures_delta.clear();
                output.shapes
            };
            run(&ctx);
            let shapes = run(&ctx);
            let ring = Palette::of_ctx(&ctx).focus_ring();
            let rings =
                shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.stroke == ring));
            assert_eq!(rings.count(), 1, "{look:?}");
        }
    }

    /// A swatch of the ring is painted where asked, in the theme of the painter's context:
    /// the ring's stroke, and under high contrast a second line inside it.
    #[test]
    fn a_painted_focus_ring_takes_the_painter_s_theme() {
        for theme in Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(60.0, 24.0));
            let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                assert_eq!(paint_focus_ring(ui.painter(), rect), rect);
            });
            let palette = Palette::of_ctx(&ctx);
            let strokes: Vec<Stroke> = crate::testing::shapes(&output.shapes)
                .into_iter()
                .filter_map(|shape| match shape {
                    egui::Shape::Rect(drawn) if rect.contains_rect(drawn.rect) => Some(drawn.stroke),
                    _ => None,
                })
                .collect();
            assert_eq!(strokes.first(), Some(&palette.focus_ring()), "{}", theme.name());
            assert_eq!(strokes.len(), if palette.is_high_contrast() { 2 } else { 1 }, "{}", theme.name());
        }
    }

    /// The installed styles carry the palettes and the scales.
    #[test]
    fn both_themes_are_installed_with_the_scales() {
        let ctx = egui::Context::default();
        install(&ctx);
        for (theme, palette) in [(egui::Theme::Light, LIGHT), (egui::Theme::Dark, DARK)] {
            ctx.set_theme(theme);
            let style = ctx.style_of(theme);
            assert_eq!(style.visuals.panel_fill, palette.page);
            assert_eq!(style.visuals.dark_mode, palette.is_dark());
            assert_eq!(style.spacing.interact_size.y, CONTROL_HEIGHT);
            assert_eq!(style.text_styles[&TextStyle::Body].size, BODY_SIZE);
            assert_eq!(Palette::of_ctx(&ctx), palette);
        }
    }

    /// The palette follows the `Ui`'s theme.
    #[test]
    fn the_palette_follows_the_ui_s_theme() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.visuals_mut().dark_mode = false;
            assert_eq!(Palette::of(ui), LIGHT);
            ui.visuals_mut().dark_mode = true;
            assert_eq!(Palette::of(ui), DARK);
        });
        output.textures_delta.clear();
    }

    /// The scales stay ordered, and every spacing step is on the 2-point grid.
    #[test]
    fn the_scales_are_ordered_and_on_the_grid() {
        let spaces = [SPACE_XXS, SPACE_XS, SPACE_S, SPACE_M, SPACE_L, SPACE_XL, SPACE_XXL];
        assert!(spaces.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(spaces.iter().all(|space| space % 2.0 == 0.0));
        let sizes = [LABEL_SIZE, SMALL_SIZE, BODY_SIZE, SECTION_SIZE, HEADLINE_SIZE, TITLE_SIZE];
        assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]));
        const { assert!(RADIUS_SMALL < RADIUS && RADIUS < CARD_RADIUS) };
        const { assert!(ROW_HEIGHT < CONTROL_HEIGHT && CONTROL_HEIGHT < TITLE_BAR_HEIGHT) };
    }
}
