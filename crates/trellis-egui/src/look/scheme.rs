//! A program's colour scheme: the colours it draws its own interface with (a brand's, a lane
//! of its chart that is always the same hue), each declared once with what it is used for
//! and a value in every theme, and the palette's slots it changes (the accent made the
//! brand's). The scheme is text the program embeds (`include_str!`), read and checked when it
//! starts ([`Scheme::parse`]):
//!
//! ```toml
//! version = 1
//!
//! [colour.brand]
//! use = "text"
//! about = "The product's name on the welcome page"
//! light = "#6D28D9"
//! dark = "#C4B5FD"
//!
//! [slot.accent]
//! light = "#6D28D9"
//! dark = "#6D28D9"
//! ```
//!
//! - `version = 1` comes first.
//! - `[colour.<name>]` declares a colour: its `use` (`text`, `fill`, `border` or `data`), an
//!   optional `about`, and its value as `"#RRGGBB"` (opaque) in `light` and `dark`. The
//!   glass and high-contrast values (`glass-light`, `glass-dark`, `contrast-light`,
//!   `contrast-dark`) may be left out: each is then derived from the light or dark value,
//!   moved towards the theme's text (a fill: its surface) in
//!   [`SCHEME_STEPS`](super::SCHEME_STEPS) steps until it keeps its use's contrast. The last
//!   step is the text or surface itself, so a derived value always keeps it, however much of
//!   the colour that takes away.
//! - `[slot.<name>]` changes one of the palette's slots, named as [`Palette`]'s field with
//!   hyphens (`accent-ink`, `on-accent`): any slot, the grounds and the status colours
//!   included. `light` and `dark` are given, the other themes may be left out. Where a
//!   family's lead is given and a member is not, the member is derived from it: the accent's
//!   ink, hover, soft and solid fills from the accent; a status colour's soft (and solid)
//!   fill from it, by fixed rules in each theme. A glass or high-contrast theme's left-out
//!   values start from the light or dark one and move together towards that theme's
//!   built-in values in [`SCHEME_STEPS`](super::SCHEME_STEPS) steps, the members derived
//!   again at each, until the whole palette keeps the contract (at the last, the theme's
//!   built-in slots, which keep it); a glass theme makes its page, surface and muted grounds
//!   translucent ([`GLASS_ALPHA`](super::GLASS_ALPHA)). A chart's plot is its own slot,
//!   `plot`, opaque in every theme: changing the surface leaves charts as they are, and a
//!   plot changed is held to the chart's contract (the series' hues, the "Other" grey, the
//!   axes and the grid on it).
//!
//! Every theme's palette, once changed, is held to the whole contract the built-in palettes
//! keep ([`palette_breaches`](super::contract::palette_breaches)), and every declared colour
//! to its use's ([`colour_breaches`](super::contract::colour_breaches)): text at
//! [`Palette::ink_floor`] on every ground, a border at
//! [`EDGE_CONTRAST`](super::EDGE_CONTRAST), data at the same against the grounds and a
//! chart's plot, a fill under text at [`TEXT_CONTRAST`](super::TEXT_CONTRAST) and quieter
//! text at the ink floor; glass over any desktop. A scheme that breaks any of it, or is
//! written wrong, is not made: [`Scheme::parse`] returns every error, each naming its colour
//! or slot and its theme.
//!
//! # In a program
//!
//! The program names each colour it draws with once, as a typed handle ([`TextColour`],
//! [`FillColour`], [`BorderColour`], [`DataHue`]), and asks the scheme at start, and in its
//! tests, whether every one is declared for its use ([`Scheme::require`]):
//!
//! ```
//! use trellis_egui::look::{self, Handle, Ink, Scheme, TextColour};
//!
//! const COLOURS: &str = "version = 1\n[colour.brand]\nuse = \"text\"\nlight = \"#6D28D9\"\ndark = \"#C4B5FD\"\n";
//! const BRAND: TextColour = TextColour::named("brand");
//!
//! # fn start(ctx: &egui::Context) -> Result<(), look::SchemeErrors> {
//! let scheme = Scheme::parse(COLOURS)?; // usually include_str!("colours.toml")
//! scheme.require(&[Handle::from(BRAND)])?;
//! scheme.install(ctx);
//! // Where it draws: trellis_egui::icons::paint(painter, rect, icon, Ink::Custom(BRAND)).
//! # let _ = Ink::Custom(BRAND);
//! # Ok(())
//! # }
//! ```
//!
//! [`Scheme::install`] keeps the scheme in the egui `Context` (one scheme a context) and writes
//! its palettes into egui's styles; [`Palette::of`] then gives the changed palette, so every
//! part of Trellis draws with it. A handle is looked up when drawn, in the theme drawn, so a
//! change of theme changes every custom colour at the next frame. A handle the scheme does
//! not declare for its use, or any handle before a scheme is installed, draws in its use's
//! neutral slot (text: `text`; fill: `surface`; border: `border-strong`; data: `text-muted`)
//! and never panics; [`Scheme::require`] is how a program learns of it.
//! [`Theme::palette`] and [`Look::palette`](super::Look::palette) stay the built-in palettes.

use std::fmt;
use std::sync::Arc;

use egui::Color32;

use super::contract::Breach;
use super::{ClassColour, Look, Palette, Theme};

mod derive;
mod parse;
mod slots;
#[cfg(test)]
pub(super) mod tests;

/// What a declared colour is drawn as, which sets the contrast it keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Usage {
    /// Text and icons on the grounds: [`Palette::ink_floor`] on each.
    Text,
    /// A ground under text: text at [`TEXT_CONTRAST`](super::TEXT_CONTRAST) and quieter text
    /// at the ink floor on it.
    Fill,
    /// A control's edge: [`EDGE_CONTRAST`](super::EDGE_CONTRAST) against the grounds.
    Border,
    /// A data hue fixed by the program (a chart's lane that is always the same colour):
    /// [`EDGE_CONTRAST`](super::EDGE_CONTRAST) against the grounds and the plot.
    Data,
}

impl Usage {
    /// Every use, in a fixed order.
    pub const ALL: [Usage; 4] = [Usage::Text, Usage::Fill, Usage::Border, Usage::Data];

    /// Its name in a scheme: `text`, `fill`, `border` or `data`.
    pub const fn name(self) -> &'static str {
        match self {
            Usage::Text => "text",
            Usage::Fill => "fill",
            Usage::Border => "border",
            Usage::Data => "data",
        }
    }

    /// The use named `name` in a scheme.
    pub fn named(name: &str) -> Option<Usage> {
        Usage::ALL.into_iter().find(|usage| usage.name() == name)
    }
}

/// What is wrong with a scheme. Lines count from 1; a colour is named as written (`brand`), a
/// slot as `slot.<name>`, a theme by [`Theme::name`].
#[derive(Clone, Debug, PartialEq)]
pub enum SchemeError {
    /// A line that is not the subset of TOML a scheme is written in.
    Syntax {
        /// The line.
        line: usize,
        /// What was expected.
        what: &'static str,
    },
    /// No `version = 1` before the first table.
    NoVersion,
    /// A version other than 1.
    Version {
        /// The line.
        line: usize,
        /// The version written.
        found: String,
    },
    /// A header other than `[colour.<name>]` or `[slot.<name>]`.
    UnknownTable {
        /// The line.
        line: usize,
        /// What the header says.
        table: String,
    },
    /// A key a table (or the top, `table` empty) does not take.
    UnknownKey {
        /// The line.
        line: usize,
        /// The table.
        table: String,
        /// The key.
        key: String,
    },
    /// A table given twice, or a key twice in one table (`key`).
    Duplicate {
        /// The line of the second.
        line: usize,
        /// The colour or slot.
        colour: String,
        /// The key, for a key given twice.
        key: Option<String>,
    },
    /// A colour's name that is not lowercase letters, digits and hyphens, starting with a
    /// letter, at most 48 long.
    BadName {
        /// The line.
        line: usize,
        /// The name.
        colour: String,
    },
    /// A slot the palette does not have.
    UnknownSlot {
        /// The line.
        line: usize,
        /// The slot named.
        slot: String,
    },
    /// A `use` other than `text`, `fill`, `border` or `data`.
    UnknownUse {
        /// The line.
        line: usize,
        /// The colour.
        colour: String,
        /// The use written.
        found: String,
    },
    /// A colour without its `use`.
    MissingUse {
        /// The colour.
        colour: String,
    },
    /// A value that is not `"#RRGGBB"`.
    BadValue {
        /// The line.
        line: usize,
        /// The colour or slot.
        colour: String,
        /// The theme the value is for.
        theme: Option<Theme>,
        /// The value written.
        value: String,
    },
    /// A light or dark value left out: those two are always given.
    Missing {
        /// The colour or slot.
        colour: String,
        /// The theme.
        theme: Theme,
    },
    /// A handle the program draws with that the scheme does not declare
    /// ([`Scheme::require`]).
    Undeclared {
        /// The colour's name.
        colour: &'static str,
        /// The use the handle asks for.
        usage: Usage,
    },
    /// A handle whose colour the scheme declares for another use ([`Scheme::require`]).
    WrongUse {
        /// The colour's name.
        colour: &'static str,
        /// Its use in the scheme.
        declared: Usage,
        /// The use the handle asks for.
        wanted: Usage,
    },
    /// A value (given, or the palette it makes) that falls short of the contract in a theme.
    Contrast {
        /// The colour or slot.
        colour: String,
        /// The theme.
        theme: Theme,
        /// The pair that falls short, its rule, the contrast found and the one asked.
        breach: Breach,
    },
}

impl fmt::Display for SchemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemeError::Syntax { line, what } => write!(f, "line {line}: expected {what}"),
            SchemeError::NoVersion => write!(f, "no `version = 1` before the first table"),
            SchemeError::Version { line, found } => write!(f, "line {line}: version {found}, only 1 is read"),
            SchemeError::UnknownTable { line, table } => write!(f, "line {line}: unknown table [{table}]"),
            SchemeError::UnknownKey { line, table, key } => write!(f, "line {line}: {table}: unknown key `{key}`"),
            SchemeError::Duplicate { line, colour, key: Some(key) } => {
                write!(f, "line {line}: {colour}: `{key}` given twice")
            }
            SchemeError::Duplicate { line, colour, key: None } => write!(f, "line {line}: {colour} declared twice"),
            SchemeError::BadName { line, colour } => write!(f, "line {line}: `{colour}` is not a colour's name"),
            SchemeError::UnknownSlot { line, slot } => write!(f, "line {line}: the palette has no slot `{slot}`"),
            SchemeError::UnknownUse { line, colour, found } => {
                write!(f, "line {line}: {colour}: use `{found}`, not text, fill, border or data")
            }
            SchemeError::MissingUse { colour } => write!(f, "{colour}: no `use`"),
            SchemeError::BadValue { line, colour, theme, value } => {
                let theme = theme.map_or("", Theme::name);
                write!(f, "line {line}: {colour} {theme}: \"{value}\" is not \"#RRGGBB\"")
            }
            SchemeError::Missing { colour, theme } => write!(f, "{colour}: no {} value", theme.name()),
            SchemeError::Contrast { colour, theme, breach } => write!(f, "{colour} in {}: {breach}", theme.name()),
            SchemeError::Undeclared { colour, usage } => {
                write!(f, "{colour}: drawn as {} but not declared", usage.name())
            }
            SchemeError::WrongUse { colour, declared, wanted } => {
                write!(f, "{colour}: drawn as {} but declared as {}", wanted.name(), declared.name())
            }
        }
    }
}

/// Every error a scheme has, in the order found: a scheme is usually wrong in more than one
/// place at once.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemeErrors(pub Vec<SchemeError>);

impl fmt::Display for SchemeErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for error in &self.0 {
            if !first {
                writeln!(f)?;
            }
            first = false;
            write!(f, "{error}")?;
        }
        Ok(())
    }
}

impl std::error::Error for SchemeErrors {}

/// A colour a scheme declares: its name, use and note, and its value in every theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Colour {
    /// Its name.
    name: String,
    /// What it is drawn as.
    usage: Usage,
    /// The scheme's note on it.
    about: Option<String>,
    /// Its value in each theme of [`Theme::ALL`].
    values: [Color32; 6],
    /// Whether each value was given, not derived.
    given: [bool; 6],
}

impl Colour {
    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it is drawn as.
    pub fn usage(&self) -> Usage {
        self.usage
    }

    /// The scheme's note on it, if any.
    pub fn about(&self) -> Option<&str> {
        self.about.as_deref()
    }

    /// Its value in `theme`.
    pub fn value(&self, theme: Theme) -> Color32 {
        self.values.get(theme_index(theme)).copied().unwrap_or(Color32::PLACEHOLDER)
    }

    /// Whether its value in `theme` was given in the scheme, not derived.
    pub fn is_given(&self, theme: Theme) -> bool {
        self.given.get(theme_index(theme)).copied().unwrap_or(false)
    }
}

/// A colour scheme read and checked ([`Scheme::parse`]): the program's colours in every
/// theme, and the palettes with the slots it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    /// The colours declared, in the scheme's order.
    colours: Vec<Colour>,
    /// The slots changed, given or derived, in the palette's order.
    slots: Vec<&'static str>,
    /// The palette of each theme of [`Theme::ALL`], with the slots changed.
    palettes: [Palette; 6],
}

impl Scheme {
    /// Read `source` (a scheme's text, usually `include_str!`), derive the values left out
    /// and check every theme: the scheme, or every error found. Never panics.
    pub fn parse(source: &str) -> Result<Scheme, SchemeErrors> {
        let (tables, mut errors) = parse::read(source);
        let (scheme, found) = derive::build(&tables);
        errors.extend(found);
        if errors.is_empty() { Ok(scheme) } else { Err(SchemeErrors(errors)) }
    }

    /// The palette of `theme` with the slots this scheme changes. The built-in palette
    /// ([`Theme::palette`]) stays as it is.
    pub fn palette(&self, theme: Theme) -> Palette {
        self.palettes.get(theme_index(theme)).copied().unwrap_or_else(|| theme.palette())
    }

    /// The colour declared as `name`, if any.
    pub fn colour(&self, name: &str) -> Option<&Colour> {
        self.colours.iter().find(|colour| colour.name == name)
    }

    /// Every colour declared, in the scheme's order.
    pub fn colours(&self) -> &[Colour] {
        &self.colours
    }

    /// The palette's slots this scheme changes, given or derived, named as a scheme writes
    /// them, in the palette's order.
    pub fn slots(&self) -> &[&'static str] {
        &self.slots
    }

    /// Whether every one of `handles` is declared, for the use its type says: `Ok`, or an
    /// error for each that is not ([`SchemeError::Undeclared`], [`SchemeError::WrongUse`]).
    /// A program calls it at start and in its tests, so a misspelt name is found there, not
    /// as a neutral colour on screen.
    pub fn require(&self, handles: &[Handle]) -> Result<(), SchemeErrors> {
        let errors: Vec<SchemeError> = handles
            .iter()
            .filter_map(|handle| {
                let (colour, wanted) = handle.parts();
                match self.colour(colour) {
                    None => Some(SchemeError::Undeclared { colour, usage: wanted }),
                    Some(declared) if declared.usage != wanted => {
                        Some(SchemeError::WrongUse { colour, declared: declared.usage, wanted })
                    }
                    Some(_) => None,
                }
            })
            .collect();
        if errors.is_empty() { Ok(()) } else { Err(SchemeErrors(errors)) }
    }

    /// The value in `theme` of the colour `name`, when it is declared for `usage`.
    fn value_for(&self, name: &str, usage: Usage, theme: Theme) -> Option<Color32> {
        self.colour(name).filter(|colour| colour.usage == usage).map(|colour| colour.value(theme))
    }

    /// The scheme installed in the context `ui` is drawn in ([`Scheme::install`]), if any.
    pub fn of(ui: &egui::Ui) -> Option<Arc<Scheme>> {
        Scheme::of_ctx(ui.ctx())
    }

    /// The scheme installed in `ctx` ([`Scheme::install`]), if any.
    pub fn of_ctx(ctx: &egui::Context) -> Option<Arc<Scheme>> {
        ctx.data(|data| data.get_temp::<Arc<Scheme>>(scheme_id()))
    }

    /// Keep this scheme in `ctx` (in place of any before it) and write its palettes into both
    /// of egui's styles in the look installed: from now on [`Palette::of`] gives its palettes
    /// and the handles draw in its colours. Called before or after [`Look::install`], the
    /// result is the same.
    pub fn install(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(scheme_id(), Arc::new(self)));
        Look::of_ctx(ctx).install(ctx);
    }

    /// Take the scheme out of `ctx`: the built-in palettes again, every handle in its neutral
    /// slot.
    pub fn uninstall(ctx: &egui::Context) {
        ctx.data_mut(|data| data.remove::<Arc<Scheme>>(scheme_id()));
        Look::of_ctx(ctx).install(ctx);
    }
}

/// Where the context keeps the [`Scheme`] installed.
pub(super) fn scheme_id() -> egui::Id {
    egui::Id::new("trellis-colour-scheme")
}

/// A colour of the program's own drawn as text or an icon ([`Usage::Text`]), by its name in
/// the scheme: what [`Ink::Custom`](super::Ink::Custom) takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextColour(&'static str);

/// A colour of the program's own under text ([`Usage::Fill`]), by its name in the scheme:
/// what [`Fill::Custom`](super::Fill::Custom) takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FillColour(&'static str);

/// A colour of the program's own as a control's edge ([`Usage::Border`]), by its name in the
/// scheme: what [`Edge::Custom`](super::Edge::Custom) takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BorderColour(&'static str);

/// A data hue the program fixes ([`Usage::Data`]), by its name in the scheme: a chart's lane
/// that is always the same colour. [`DataHue::colour`] gives it as data
/// ([`ClassColour`]), for a chart, a chip or [`Ink::Data`](super::Ink::Data).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DataHue(&'static str);

impl TextColour {
    /// The colour named `name` in the scheme.
    pub const fn named(name: &'static str) -> Self {
        TextColour(name)
    }

    /// Its name in the scheme.
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl FillColour {
    /// The colour named `name` in the scheme.
    pub const fn named(name: &'static str) -> Self {
        FillColour(name)
    }

    /// Its name in the scheme.
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl BorderColour {
    /// The colour named `name` in the scheme.
    pub const fn named(name: &'static str) -> Self {
        BorderColour(name)
    }

    /// Its name in the scheme.
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl DataHue {
    /// The colour named `name` in the scheme.
    pub const fn named(name: &'static str) -> Self {
        DataHue(name)
    }

    /// Its name in the scheme.
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// Its value in the theme `ui` is drawn in, as data; the quieter text's colour when the
    /// scheme installed does not declare it as data, or none is installed.
    pub fn colour(self, ui: &egui::Ui) -> ClassColour {
        let palette = Palette::of(ui);
        ClassColour::from_resolved(custom(ui.ctx(), Theme::of(ui), self.0, Usage::Data).unwrap_or(palette.text_muted))
    }
}

/// Any handle, for [`Scheme::require`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    /// A text colour.
    Text(TextColour),
    /// A fill colour.
    Fill(FillColour),
    /// A border colour.
    Border(BorderColour),
    /// A data hue.
    Data(DataHue),
}

impl Handle {
    /// Its colour's name and the use it asks for.
    fn parts(self) -> (&'static str, Usage) {
        match self {
            Handle::Text(handle) => (handle.0, Usage::Text),
            Handle::Fill(handle) => (handle.0, Usage::Fill),
            Handle::Border(handle) => (handle.0, Usage::Border),
            Handle::Data(handle) => (handle.0, Usage::Data),
        }
    }
}

impl From<TextColour> for Handle {
    fn from(handle: TextColour) -> Self {
        Handle::Text(handle)
    }
}

impl From<FillColour> for Handle {
    fn from(handle: FillColour) -> Self {
        Handle::Fill(handle)
    }
}

impl From<BorderColour> for Handle {
    fn from(handle: BorderColour) -> Self {
        Handle::Border(handle)
    }
}

impl From<DataHue> for Handle {
    fn from(handle: DataHue) -> Self {
        Handle::Data(handle)
    }
}

/// The value in `theme` of the colour `name` declared for `usage` in the scheme installed in
/// `ctx`; `None` when none is installed or it does not declare that.
pub(super) fn custom(ctx: &egui::Context, theme: Theme, name: &str, usage: Usage) -> Option<Color32> {
    Scheme::of_ctx(ctx).and_then(|scheme| scheme.value_for(name, usage, theme))
}

/// `theme`'s place in [`Theme::ALL`], by the theme as drawn.
fn theme_index(theme: Theme) -> usize {
    Theme::ALL.iter().position(|other| other.name() == theme.name()).unwrap_or(0)
}

/// Every name a palette's slot has in a scheme, in the palette's order.
pub fn slot_names() -> impl Iterator<Item = &'static str> {
    slots::names()
}
