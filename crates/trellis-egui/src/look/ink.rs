//! What a drawing function's colour is, by what it is drawn as: an ink (text, an icon, a chip's
//! hue), a fill under text, an edge. Each names a palette slot, a tone, a colour the scheme
//! declares ([`TextColour`], [`FillColour`], [`BorderColour`]) or data ([`ClassColour`],
//! entering the painter through [`data_colour`]); none takes a `Color32`, so a drawing function
//! cannot be handed a colour the look did not make. Each is resolved when drawn, in the theme
//! drawn: a change of theme or of scheme changes it at the next frame.
//!
//! egui's own `Painter` and `RichText::color` still take any colour: there the rule rests on
//! `clippy.toml` (no colour made from numbers), the source conventions (no named colour) and
//! review. A program that hands a colour to them takes it from here ([`Ink::resolve`]).

use egui::{Color32, Ui};

use super::contract::step_until;
use super::scheme::{BorderColour, FillColour, TextColour, Usage, custom};
use super::{Look, Palette, SCHEME_STEPS, Theme, Tone, least_contrast, opaque};

/// A colour the program's data gives (RGBA, not premultiplied), as egui paints it: one a
/// colour map computes, or a class's colour (an annotation's shapes, a canvas label, a
/// [`Chip`](crate::controls::Chip)). The one door from data's numbers into the painter: a
/// part that shows data in the data's colours makes no colour of its own, and no control's
/// look comes through here.
#[expect(clippy::disallowed_methods, reason = "the one door from the data's colours into the painter")]
pub fn data_colour([r, g, b, a]: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A colour the program's data gives, as the data says it (a class's colour, an
/// annotation's shapes', a canvas label's, a [`Chip`](crate::controls::Chip)'s): red, green,
/// blue and alpha, not premultiplied. It is data, not a look: chosen by whoever defines the
/// classes, it travels with the labels the way a colour map's colours travel with a heat map.
/// So it is the type a colour from outside the look comes in as; the look decides how it is
/// drawn (an outline's width, how translucent a fill is, how an ink is moved to read), and it
/// reaches the painter through [`data_colour`].
///
/// It is made only from the data's numbers ([`ClassColour::rgb`], [`ClassColour::rgba`]), not
/// from a colour egui already holds, so a colour the program made up cannot pass for data:
///
/// ```compile_fail,E0277
/// let _ = trellis_egui::look::ClassColour::from(egui::Color32::RED);
/// ```
///
/// ```compile_fail,E0277
/// let _ = trellis_egui::look::Ink::Data(egui::Color32::RED.into());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassColour([u8; 4]);

impl ClassColour {
    /// An opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        ClassColour([r, g, b, 255])
    }

    /// A colour with its alpha, not premultiplied.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        ClassColour([r, g, b, a])
    }

    /// Its red, green, blue and alpha.
    pub const fn to_array(self) -> [u8; 4] {
        self.0
    }

    /// The opaque colour written `#rrggbb`: `#` and six ASCII hexadecimal digits, either case.
    /// Anything else (no `#`, a sign, spaces, `#rgb`, `#rrggbbaa`) is `None`.
    ///
    /// ```
    /// use trellis_egui::look::ClassColour;
    /// assert_eq!(ClassColour::from_hex_rgb("#22AAff"), Some(ClassColour::rgb(0x22, 0xaa, 0xff)));
    /// assert_eq!(ClassColour::from_hex_rgb("22aaff"), None);
    /// ```
    pub fn from_hex_rgb(text: &str) -> Option<Self> {
        let digits = text
            .strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let channel = |at: usize| digits.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok());
        Some(ClassColour::rgb(channel(0)?, channel(2)?, channel(4)?))
    }

    /// Its red, green and blue written `#rrggbb`, lowercase. The alpha is left out, so a
    /// translucent colour comes back opaque from [`ClassColour::from_hex_rgb`]; keep the alpha
    /// with [`ClassColour::to_array`].
    pub fn to_hex_rgb(self) -> String {
        let [r, g, b, _] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The colour egui paints with: the look's one door from data's numbers into the painter.
    pub fn colour(self) -> Color32 {
        data_colour(self.0)
    }

    /// A colour the look itself resolved as data (a scheme's data colour): its numbers.
    pub(crate) fn from_resolved(colour: Color32) -> Self {
        ClassColour(colour.to_srgba_unmultiplied())
    }
}

/// The colour of text, an icon or a chip's hue.
///
/// A drawing function takes one of these, not a colour, so none of these compiles (each
/// fails on the colour's type alone):
///
/// ```compile_fail,E0308
/// # fn draw(painter: &egui::Painter, rect: egui::Rect) {
/// use trellis_egui::icons::{self, Icon};
/// icons::paint(painter, rect, Icon::Search, egui::Color32::RED);
/// # }
/// ```
///
/// ```compile_fail,E0308
/// # fn draw(painter: &egui::Painter, rect: egui::Rect) {
/// use trellis_egui::text::{self, Shorten};
/// text::paint(painter, rect, "name", 13.0, egui::Color32::RED, Shorten::Abbreviate);
/// # }
/// ```
///
/// ```compile_fail,E0308
/// # fn draw(ui: &mut egui::Ui) {
/// trellis_egui::controls::Chip::new("tag", egui::Color32::RED).show(ui);
/// # }
/// ```
///
/// ```compile_fail,E0308
/// # fn draw(ui: &egui::Ui) {
/// let colour = egui::Color32::RED;
/// let _ = trellis_egui::layout::outlined_frame(ui, colour, colour);
/// # }
/// ```
///
/// ```compile_fail,E0277
/// let _ = trellis_egui::look::Ink::from(egui::Color32::RED);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// Text: [`Palette::text`].
    Text,
    /// Quieter text: [`Palette::text_muted`].
    Muted,
    /// The accent as ink: [`Palette::accent_ink`] (a link, a chosen row's name), not the
    /// accent's fill.
    Accent,
    /// A tone's ink ([`Tone::ink`]).
    Tone(Tone),
    /// A mark that cannot be used now, as a disabled tool button draws its icon.
    Disabled,
    /// A colour of the program's own, declared for text in the scheme installed; the text's
    /// colour when it is not.
    Custom(TextColour),
    /// A colour of the program's data. As ink (text, an icon) it is moved towards the text's
    /// colour until it reads on every ground at [`Palette::ink_floor`]; as a chip's hue it is
    /// taken as it is (the chip makes its own readable ink from it).
    Data(ClassColour),
}

/// The colour of a ground under text: a frame's, a tag's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// [`Palette::surface`].
    Surface,
    /// [`Palette::muted`].
    Muted,
    /// A tone's soft fill ([`Tone::fill`]).
    Tone(Tone),
    /// A tone's solid fill ([`Tone::solid`]), as under a badge.
    Solid(Tone),
    /// A colour of the program's own, declared as a fill in the scheme installed; the
    /// surface when it is not.
    Custom(FillColour),
}

/// The colour of an edge round a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// A divider or card's edge: [`Palette::border`].
    Divider,
    /// A control's edge: [`Palette::border_strong`].
    Control,
    /// The accent as ink: [`Palette::accent_ink`].
    Accent,
    /// A tone's ink ([`Tone::ink`]).
    Tone(Tone),
    /// A colour of the program's own, declared as a border in the scheme installed; a
    /// control's edge when it is not.
    Custom(BorderColour),
}

/// The theme `ctx` draws in before there is a `Ui`: its look, in egui's light or dark.
fn theme_of_ctx(ctx: &egui::Context) -> Theme {
    Theme { look: Look::of_ctx(ctx).effective(), dark: ctx.theme() == egui::Theme::Dark }
}

impl Ink {
    /// Its colour in the theme `ui` is drawn in.
    pub fn resolve(self, ui: &Ui) -> Color32 {
        self.in_palette(&Palette::of(ui), ui.ctx(), || Theme::of(ui))
    }

    /// Its colour in the theme `ctx` is in: for what is drawn with only a painter. Where a
    /// `Ui` changes its own light or dark, the painter's colour follows the context's.
    pub fn resolve_ctx(self, ctx: &egui::Context) -> Color32 {
        self.in_palette(&Palette::of_ctx(ctx), ctx, || theme_of_ctx(ctx))
    }

    /// Its colour in `palette`, the palette of `theme` (asked only for a scheme's colour) in
    /// `ctx`.
    fn in_palette(self, palette: &Palette, ctx: &egui::Context, theme: impl Fn() -> Theme) -> Color32 {
        match self {
            Ink::Text => palette.text,
            Ink::Muted => palette.text_muted,
            Ink::Accent => palette.accent_ink,
            Ink::Tone(tone) => tone.ink(palette),
            Ink::Disabled => palette.disabled_ink(),
            Ink::Custom(handle) => custom(ctx, theme(), handle.name(), Usage::Text).unwrap_or(palette.text),
            Ink::Data(colour) => readable(colour.colour(), palette),
        }
    }

    /// Its colour as a hue in the theme `ui` is drawn in: data as it is, the rest as
    /// [`Ink::resolve`]. For a mark that makes its own readable ink from it or is not text: a
    /// chip's tint, an annotation's outline and fill.
    pub fn hue(self, ui: &Ui) -> Color32 {
        match self {
            Ink::Data(colour) => colour.colour(),
            ink => ink.resolve(ui),
        }
    }

    /// [`Ink::hue`] in the theme `ctx` is in: for what is painted with only a painter.
    pub fn hue_ctx(self, ctx: &egui::Context) -> Color32 {
        match self {
            Ink::Data(colour) => colour.colour(),
            ink => ink.resolve_ctx(ctx),
        }
    }
}

/// `colour` (data's) as ink in `palette`: opaque, moved towards the text's colour in
/// [`SCHEME_STEPS`] steps until it reads on every ground at [`Palette::ink_floor`] (glass over
/// any desktop); the text's colour, which always does, at the last.
fn readable(colour: Color32, palette: &Palette) -> Color32 {
    let grounds = [palette.page, palette.surface, palette.muted];
    let reads = |ink: Color32| grounds.iter().all(|ground| least_contrast(ink, *ground) >= palette.ink_floor());
    step_until(opaque(colour), palette.text, SCHEME_STEPS, reads).unwrap_or(palette.text)
}

impl Fill {
    /// Its colour in the theme `ui` is drawn in.
    pub fn resolve(self, ui: &Ui) -> Color32 {
        self.in_palette(&Palette::of(ui), ui.ctx(), || Theme::of(ui))
    }

    /// Its colour in the theme `ctx` is in.
    pub fn resolve_ctx(self, ctx: &egui::Context) -> Color32 {
        self.in_palette(&Palette::of_ctx(ctx), ctx, || theme_of_ctx(ctx))
    }

    /// Its colour in `palette`, the palette of `theme` (asked only for a scheme's colour) in
    /// `ctx`.
    fn in_palette(self, palette: &Palette, ctx: &egui::Context, theme: impl Fn() -> Theme) -> Color32 {
        match self {
            Fill::Surface => palette.surface,
            Fill::Muted => palette.muted,
            Fill::Tone(tone) => tone.fill(palette),
            Fill::Solid(tone) => tone.solid(palette).0,
            Fill::Custom(handle) => custom(ctx, theme(), handle.name(), Usage::Fill).unwrap_or(palette.surface),
        }
    }
}

impl Edge {
    /// Its colour in the theme `ui` is drawn in.
    pub fn resolve(self, ui: &Ui) -> Color32 {
        self.in_palette(&Palette::of(ui), ui.ctx(), || Theme::of(ui))
    }

    /// Its colour in the theme `ctx` is in.
    pub fn resolve_ctx(self, ctx: &egui::Context) -> Color32 {
        self.in_palette(&Palette::of_ctx(ctx), ctx, || theme_of_ctx(ctx))
    }

    /// Its colour in `palette`, the palette of `theme` (asked only for a scheme's colour) in
    /// `ctx`.
    fn in_palette(self, palette: &Palette, ctx: &egui::Context, theme: impl Fn() -> Theme) -> Color32 {
        match self {
            Edge::Divider => palette.border,
            Edge::Control => palette.border_strong,
            Edge::Accent => palette.accent_ink,
            Edge::Tone(tone) => tone.ink(palette),
            Edge::Custom(handle) => custom(ctx, theme(), handle.name(), Usage::Border).unwrap_or(palette.border_strong),
        }
    }
}

#[cfg(test)]
mod tests;
