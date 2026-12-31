//! The one look every program built on Trellis has: the colours of the light and dark themes
//! ([`Palette`]), the spacing, radius, height and type scales, the line widths, and egui's
//! styles made from them ([`Look::install`]). Nothing else makes a colour or a
//! size: the parts of this crate and the programs read them here, so a change of look is a
//! change of this module alone. Its files each keep one part: the palettes and the themes
//! they make up (`palette`, `theme`), the arithmetic of colours (`colour`), the scales and
//! sizes (`tokens`, and a domain's own in [`chart`], [`annotate`], [`markdown`] and
//! [`shell`]), egui's styles (`style`), what a drawing function's colour is (`ink`), the
//! contrast [`contract`], a program's colour [`scheme`] and how a disabled control is drawn
//! (`disabled`: [`DisabledStyle`]). Controls take no colour; a drawing
//! function (text, an icon, a border, a label, a chip) takes an [`Ink`], [`Fill`] or
//! [`Edge`]: a palette slot, a data colour (a [`ClassColour`], one the program gives at run
//! time entering through [`data_colour`]) or a colour of the program's own [`Scheme`], which
//! [`Scheme::install`] keeps in the context and which is checked against the same
//! [`contract`] as the built-ins.
//!
//! A theme is light or dark × a [`Material`] × a [`Contrast`]. egui's own light and dark
//! themes carry the first (so following the system's theme keeps working); the other two make
//! up a [`Look`], which [`Look::install`] keeps in the context and writes into both of egui's
//! styles. [`Palette::of`] reads both, so a part asks for its colours the same way in every
//! theme. High contrast ignores glass: its colours need an opaque ground. [`Look::with_system`]
//! merges the user's choice with the system's settings and whether the window has a system
//! material behind it (glass falls back to solid without one). A [`Theme`] is a look in light
//! or dark: [`Theme::ALL`] lists the six that differ once in effect, each named.
//!
//! The tokens are named by one rule. The type follows the suffix: an `_ALPHA` is a `u8` of 255
//! (for `Color32::from_*_alpha` or [`Palette::veil`]), an `_OPACITY` an `f32` from 0 to 1 (for
//! `gamma_multiply` or egui's `disabled_alpha`), a `MIX_*` an `f32` amount from 0 to 1
//! ([`mix`]), a `_STEPS` a `u8`, a `_CONTRAST` an `f32` ratio, and a `_WIDTH` a line's or a
//! part's width. A variant under high contrast ends in `_HIGH`, one for the dark themes in
//! `_DARK`. The middle of a scale has no suffix: [`RADIUS`] between [`RADIUS_SMALL`] and
//! [`CARD_RADIUS`], [`ICON_SIZE`] between [`ICON_SMALL`] and [`ICON_LARGE`]; the spacing scale
//! alone names every step ([`SPACE_XXS`] to [`SPACE_XXL`]).
#![expect(clippy::disallowed_methods, reason = "the look: where every colour is made from numbers, once")]

/// What [`Look::with_system`] takes, re-exported so a program with only the egui feature can
/// name it: the one item this crate re-exports from another Trellis crate.
pub use trellis_winframe::SystemLook;

pub mod annotate;
pub mod chart;
mod colour;
pub mod contract;
mod density;
mod disabled;
mod focus;
mod ink;
pub mod markdown;
mod palette;
pub mod scheme;
pub mod shell;
mod style;
mod theme;
mod tokens;
pub use annotate::AnnotateColours;
pub use chart::{ChartColours, MarkerShape};
pub use colour::{contrast_ratio, icon_depth, ink_on, least_contrast, mix, opaque, over, press_from};
pub use density::Density;
pub use disabled::DisabledStyle;
pub use focus::{focus_ring_for, paint_focus_ring};
pub use ink::{ClassColour, Edge, Fill, Ink, data_colour};
pub use palette::{
    Contrast, DARK, GLASS_DARK, GLASS_LIGHT, HIGH_CONTRAST_DARK, HIGH_CONTRAST_LIGHT, LIGHT, Look, Material, Palette,
    Tone,
};
pub use scheme::{BorderColour, DataHue, FillColour, Handle, Scheme, SchemeError, SchemeErrors, TextColour, Usage};
pub use style::apply;
pub use theme::Theme;
pub use tokens::*;

#[cfg(test)]
mod tests;
