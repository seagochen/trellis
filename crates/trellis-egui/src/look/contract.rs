//! The contrast contract every palette keeps: the built-in six, and one a colour scheme has
//! changed. Each rule lists the pairs it holds (an ink on a ground it sits on, a fill and the
//! text it carries) and the least contrast each keeps; a pair that falls short is a
//! [`Breach`]. The look's own tests hold the built-in palettes to [`palette_breaches`], and a
//! colour scheme is held to the same function, so there is one contract, written once.
//!
//! Inks and edges are measured with [`least_contrast`], so on a glass ground they keep their
//! contrast over any desktop; a fill and the text it carries, which are opaque, with
//! [`contrast_ratio`].

use std::fmt;

use egui::Color32;

use super::chart::ChartColours;
use super::scheme::Usage;

use super::{
    DIVIDER_CONTRAST, EDGE_CONTRAST, INK_CONTRAST, MIX_DISABLED_TEXT, MIX_FAINT, MIX_HOVER, MIX_INAPPLICABLE,
    MIX_PRESS, Palette, TEXT_CONTRAST, Tone, contrast_ratio, ink_on, least_contrast, mix, over, press_from,
};

/// Which rule of the contract a [`Breach`] falls short of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    /// Body text on every ground: [`TEXT_CONTRAST`].
    Text,
    /// An ink drawn as text (a tone's, the accent's, quieter text) on every ground it sits
    /// on: [`Palette::ink_floor`].
    Ink,
    /// A control's edge against the grounds beside it: [`EDGE_CONTRAST`].
    Edge,
    /// A divider or a card's edge: [`DIVIDER_CONTRAST`], [`EDGE_CONTRAST`] under high
    /// contrast.
    Divider,
    /// A solid fill at rest, hovered and pressed, and the text it carries:
    /// [`Palette::ink_floor`]; a log's text on its paper: [`TEXT_CONTRAST`].
    Solid,
    /// High contrast's own: the accent and the focus ring against every ground, the ring's
    /// inner line on a primary button, the accent and text on a chosen row, a disabled
    /// control's colours on every ground.
    HighContrast,
    /// High contrast: text that cannot be used now, faded, still at [`INK_CONTRAST`].
    Faint,
    /// A scheme's fill under text: text at [`TEXT_CONTRAST`], quieter text at
    /// [`Palette::ink_floor`].
    Fill,
    /// A scheme's data hue against the grounds and a chart's plot: [`EDGE_CONTRAST`].
    Data,
    /// A chart's plot and what is drawn on it: the series' hues and the "Other" grey at
    /// [`EDGE_CONTRAST`] ([`INK_CONTRAST`] under high contrast for the hues), the axes at
    /// [`EDGE_CONTRAST`], the grid at [`DIVIDER_CONTRAST`].
    Chart,
    /// The status text drawn on a canvas, in [`ink_on`] its colour: [`TEXT_CONTRAST`] over any
    /// desktop, so a canvas that lets the desktop through falls short. Nothing asks a canvas
    /// to stand apart from the page: it is dark grey in both themes by design, so that the
    /// picture on it, not the page, sets the brightness, and in the dark themes it is as dark
    /// as the page.
    Canvas,
    /// A help icon on the grounds it sits on, hovered ([`Palette::info_ink`]) and at rest
    /// ([`Palette::info_resting`]): [`EDGE_CONTRAST`], [`TEXT_CONTRAST`] under high contrast.
    Info,
}

impl Rule {
    /// What the rule holds, in English, for an error message.
    pub const fn describe(self) -> &'static str {
        match self {
            Rule::Text => "text on its grounds",
            Rule::Ink => "ink on the grounds it sits on",
            Rule::Edge => "a control's edge against its grounds",
            Rule::Divider => "a divider against its grounds",
            Rule::Solid => "text on a solid fill",
            Rule::HighContrast => "high contrast's marks",
            Rule::Faint => "faint text under high contrast",
            Rule::Fill => "text on a fill",
            Rule::Data => "a data hue against its grounds",
            Rule::Chart => "a chart's marks on its plot",
            Rule::Canvas => "text on a canvas",
            Rule::Info => "a help icon on its grounds",
        }
    }
}

/// A pair of a palette that falls short of the contract: `ink` on `ground` at `ratio`, where
/// `least` is asked. The names are the palette's slots as a colour scheme writes them
/// (`text-muted`, `accent-soft`), with the state a fill is shown in when it is not at rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Breach {
    /// The rule it falls short of.
    pub rule: Rule,
    /// The ink's (or edge's, or text's) slot.
    pub ink: String,
    /// The ground's (or fill's) slot.
    pub ground: String,
    /// The ink's colour.
    pub ink_colour: Color32,
    /// The ground's colour.
    pub ground_colour: Color32,
    /// The contrast found.
    pub ratio: f32,
    /// The contrast asked.
    pub least: f32,
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} on {}: {:.2}:1, at least {}:1",
            self.rule.describe(),
            self.ink,
            self.ground,
            self.ratio,
            self.least
        )
    }
}

/// A named colour of a palette: its slot as a scheme writes it, and the colour.
type Named = (&'static str, Color32);

/// The page, surface and muted grounds of `palette`: what text and lines sit on.
pub fn grounds(palette: &Palette) -> [Named; 3] {
    [("page", palette.page), ("surface", palette.surface), ("muted", palette.muted)]
}

/// Every tone, in a fixed order.
const TONES: [Tone; 5] = [Tone::Danger, Tone::Warning, Tone::Success, Tone::Info, Tone::Muted];

/// A tone's ink and soft fill, named as the palette's slots.
fn tone_slots(tone: Tone, palette: &Palette) -> (Named, Named) {
    let (ink, fill) = match tone {
        Tone::Danger => ("danger", "danger-soft"),
        Tone::Warning => ("warning", "warning-soft"),
        Tone::Success => ("success", "success-soft"),
        Tone::Info => ("accent-ink", "accent-soft"),
        Tone::Muted => ("text-muted", "muted"),
    };
    ((ink, tone.ink(palette)), (fill, tone.fill(palette)))
}

/// Each ink drawn as text, on every ground it is drawn on: a tone's ink (danger, warning,
/// success, the accent's for info, the quieter text for muted) on the page, the surface, the
/// muted ground and its own soft fill (a banner, a chosen tab or row); the quieter text on a
/// chosen row too.
pub fn inks_on_their_grounds(palette: &Palette) -> Vec<(Named, Named)> {
    let mut pairs = Vec::new();
    for tone in TONES {
        let (ink, fill) = tone_slots(tone, palette);
        for ground in grounds(palette).into_iter().chain([fill]) {
            pairs.push((ink, ground));
        }
    }
    pairs.push((("text-muted", palette.text_muted), ("accent-soft", palette.accent_soft)));
    pairs
}

/// The pairs of `pairs` whose contrast, by `measure`, falls short of `least`, as breaches of
/// `rule`.
fn short(
    rule: Rule,
    pairs: impl IntoIterator<Item = (Named, Named)>,
    least: f32,
    measure: fn(Color32, Color32) -> f32,
) -> Vec<Breach> {
    pairs
        .into_iter()
        .filter_map(|((ink, ink_colour), (ground, ground_colour))| {
            let ratio = measure(ink_colour, ground_colour);
            (ratio < least).then(|| Breach {
                rule,
                ink: ink.to_string(),
                ground: ground.to_string(),
                ink_colour,
                ground_colour,
                ratio,
                least,
            })
        })
        .collect()
}

/// Body text on every ground and on a chosen row: [`TEXT_CONTRAST`] in every theme, glass
/// over any desktop.
pub(crate) fn text_breaches(palette: &Palette) -> Vec<Breach> {
    let text = ("text", palette.text);
    let on = grounds(palette).into_iter().chain([("accent-soft", palette.accent_soft)]);
    short(Rule::Text, on.map(|ground| (text, ground)), TEXT_CONTRAST, least_contrast)
}

/// Every ink on the grounds it sits on ([`inks_on_their_grounds`]): [`Palette::ink_floor`],
/// glass over any desktop.
pub(crate) fn ink_breaches(palette: &Palette) -> Vec<Breach> {
    short(Rule::Ink, inks_on_their_grounds(palette), palette.ink_floor(), least_contrast)
}

/// A control's edge (`border-strong`) at [`EDGE_CONTRAST`] against every ground, and a
/// divider (`border`) at [`DIVIDER_CONTRAST`] ([`EDGE_CONTRAST`] under high contrast), glass
/// over any desktop.
pub(crate) fn edge_breaches(palette: &Palette) -> Vec<Breach> {
    let strong = grounds(palette).map(|ground| (("border-strong", palette.border_strong), ground));
    let divider = grounds(palette).map(|ground| (("border", palette.border), ground));
    let mut breaches = short(Rule::Edge, strong, EDGE_CONTRAST, least_contrast);
    let least = palette.by_contrast(DIVIDER_CONTRAST, EDGE_CONTRAST);
    breaches.extend(short(Rule::Divider, divider, least, least_contrast));
    breaches
}

/// A fill at rest, hovered and pressed as a badge shows it: moved [`MIX_HOVER`] and
/// [`MIX_PRESS`] towards [`Palette::shade`].
fn shaded(palette: &Palette, (name, fill): Named) -> [(String, Color32); 3] {
    [
        (name.to_string(), fill),
        (format!("{name} hovered"), mix(fill, palette.shade(), MIX_HOVER)),
        (format!("{name} pressed"), mix(fill, palette.shade(), MIX_PRESS)),
    ]
}

/// Every solid fill and its text, at rest, hovered and pressed as buttons show them (the
/// accent through its hover colour and [`press_from`], the others moved towards the shade):
/// [`Palette::ink_floor`]; a log's text on its paper: [`TEXT_CONTRAST`].
pub(crate) fn solid_breaches(palette: &Palette) -> Vec<Breach> {
    let accent = [
        ("accent".to_string(), palette.accent),
        ("accent-hover".to_string(), palette.accent_hover),
        ("accent-hover pressed".to_string(), press_from(palette.accent_hover, palette.on_accent)),
    ];
    let fills = [
        (accent, ("on-accent", palette.on_accent)),
        (shaded(palette, ("accent-solid", palette.accent_solid)), ("on-accent-solid", palette.on_accent_solid)),
        (shaded(palette, ("success-solid", palette.success_solid)), ("on-success", palette.on_success)),
        (shaded(palette, ("warning-solid", palette.warning_solid)), ("on-warning", palette.on_warning)),
        (shaded(palette, ("danger", palette.danger)), ("on-danger", palette.on_danger)),
        (
            shaded(palette, ("overlay-neutral", palette.overlay_neutral)),
            ("on-overlay-neutral", palette.on_overlay_neutral),
        ),
    ];
    let mut breaches = Vec::new();
    for (states, (text, text_colour)) in fills {
        for (state, shown) in states {
            let ratio = contrast_ratio(shown, text_colour);
            if ratio < palette.ink_floor() {
                breaches.push(Breach {
                    rule: Rule::Solid,
                    ink: text.to_string(),
                    ground: state,
                    ink_colour: text_colour,
                    ground_colour: shown,
                    ratio,
                    least: palette.ink_floor(),
                });
            }
        }
    }
    let log = [(("log-ink", palette.log_ink), ("log", palette.log))];
    breaches.extend(short(Rule::Solid, log, TEXT_CONTRAST, contrast_ratio));
    breaches
}

/// Under high contrast (none elsewhere): the accent, the focus ring and a disabled control's
/// edge at [`EDGE_CONTRAST`] against every ground (a focus ring, a chosen tab's bar), the
/// ring's inner line (the page) on a primary button; the accent and text on a chosen row, and
/// a disabled control's words and icon on every ground and on its own background, at
/// [`TEXT_CONTRAST`] ([`Palette::disabled_style`]).
pub(crate) fn high_contrast_breaches(palette: &Palette) -> Vec<Breach> {
    if !palette.is_high_contrast() {
        return Vec::new();
    }
    let ring = ("text (focus ring)", palette.focus_ring().color);
    let disabled = palette.disabled_style();
    let mut marks: Vec<(Named, Named)> = Vec::new();
    let mut words: Vec<(Named, Named)> = Vec::new();
    for ground in grounds(palette) {
        marks.extend([(("accent", palette.accent), ground), (ring, ground)]);
        if let Some(style) = disabled {
            marks.push((("disabled border", style.border), ground));
            words.extend([(("disabled text", style.text), ground), (("disabled icon", style.icon), ground)]);
        }
    }
    if let Some(style) = disabled {
        words.push((("disabled text", style.text), ("disabled background", style.background)));
    }
    marks.push((("page", palette.page), ("accent", palette.accent)));
    let mut breaches = short(Rule::HighContrast, marks, EDGE_CONTRAST, contrast_ratio);
    let chosen = [
        (("accent", palette.accent), ("accent-soft", palette.accent_soft)),
        (("text", palette.text), ("muted", palette.muted)),
    ];
    breaches.extend(short(Rule::HighContrast, chosen, TEXT_CONTRAST, contrast_ratio));
    breaches.extend(short(Rule::HighContrast, words, TEXT_CONTRAST, least_contrast));
    breaches
}

/// Under high contrast (none elsewhere), text that cannot be used now still reads at
/// [`INK_CONTRAST`] on its ground as shown: every ink on its grounds and text on every ground,
/// faded by [`Palette::faint`] where Trellis fades it, and by egui's disabled fade
/// ([`Palette::disabled_alpha`]) in a disabled `Ui`.
pub(crate) fn faint_breaches(palette: &Palette) -> Vec<Breach> {
    if !palette.is_high_contrast() {
        return Vec::new();
    }
    let mut pairs = inks_on_their_grounds(palette);
    pairs.extend(grounds(palette).map(|ground| (("text", palette.text), ground)));
    let mut faded = Vec::new();
    for ((ink, colour), ground) in pairs {
        for amount in [MIX_FAINT, MIX_INAPPLICABLE, MIX_DISABLED_TEXT] {
            faded.push(((ink, palette.faint(colour, ground.1, amount)), ground));
        }
        faded.push(((ink, over(colour.gamma_multiply(palette.disabled_alpha()), ground.1)), ground));
    }
    short(Rule::Faint, faded, INK_CONTRAST, least_contrast)
}

/// A chart's marks on its plot ([`Palette::chart`]): each series' hue and the "Other" grey at
/// [`EDGE_CONTRAST`] (the hues at [`INK_CONTRAST`] under high contrast), the axes at
/// [`EDGE_CONTRAST`], the grid at [`DIVIDER_CONTRAST`]. The plot is opaque.
pub(crate) fn chart_breaches(palette: &Palette) -> Vec<Breach> {
    let chart = palette.chart();
    let plot = ("plot", chart.plot);
    let hues = SERIES.into_iter().zip(chart.categorical);
    let least = palette.by_contrast(EDGE_CONTRAST, INK_CONTRAST);
    let mut breaches = short(Rule::Chart, hues.map(|hue| (hue, plot)), least, contrast_ratio);
    let marks = [(("text-muted (other)", chart.other), plot), (("border-strong (axis)", chart.axis), plot)];
    breaches.extend(short(Rule::Chart, marks, EDGE_CONTRAST, contrast_ratio));
    breaches.extend(short(Rule::Chart, [(("border (grid)", chart.grid), plot)], DIVIDER_CONTRAST, contrast_ratio));
    breaches
}

/// The names of a chart's series hues, in order.
const SERIES: [&str; ChartColours::SERIES] =
    ["series 1", "series 2", "series 3", "series 4", "series 5", "series 6", "series 7", "series 8"];

/// The status text a canvas shows before its picture (in [`ink_on`] the canvas) at
/// [`TEXT_CONTRAST`], over any desktop.
pub(crate) fn canvas_breaches(palette: &Palette) -> Vec<Breach> {
    let canvas = ("canvas", palette.canvas);
    short(Rule::Canvas, [(("text (status)", ink_on(palette.canvas)), canvas)], TEXT_CONTRAST, least_contrast)
}

/// A help icon hovered and at rest on every ground: [`EDGE_CONTRAST`] ([`TEXT_CONTRAST`] under
/// high contrast), glass over any desktop.
pub(crate) fn info_breaches(palette: &Palette) -> Vec<Breach> {
    let inks = [("info-ink", palette.info_ink), ("info-ink (at rest)", palette.info_resting())];
    let pairs = inks.into_iter().flat_map(|ink| grounds(palette).map(|ground| (ink, ground)));
    short(Rule::Info, pairs, palette.by_contrast(EDGE_CONTRAST, TEXT_CONTRAST), least_contrast)
}

/// Every pair of `palette` that falls short of the contract, by every rule: empty for a
/// palette that keeps it. The built-in palettes keep it; a colour scheme's palettes must.
pub fn palette_breaches(palette: &Palette) -> Vec<Breach> {
    [
        text_breaches, ink_breaches, edge_breaches, solid_breaches, high_contrast_breaches, faint_breaches,
        chart_breaches, canvas_breaches, info_breaches,
    ]
    .into_iter()
    .flat_map(|rule| rule(palette))
    .collect()
}

/// Every pair a colour of a scheme, `name`d, of `usage` and in `colour` falls short of in
/// `palette`: text at [`Palette::ink_floor`] on every ground, a border at [`EDGE_CONTRAST`]
/// against every ground, data at [`EDGE_CONTRAST`] against every ground and the chart's plot
/// (glass over any desktop); a fill opaque, under text at [`TEXT_CONTRAST`] and quieter text
/// at the ink floor.
pub fn colour_breaches(usage: Usage, name: &str, colour: Color32, palette: &Palette) -> Vec<Breach> {
    let own = ("", colour);
    let on_grounds = |rule: Rule, extra: Option<Named>, least: f32| {
        let pairs = grounds(palette).into_iter().chain(extra).map(|ground| (own, ground));
        short(rule, pairs, least, least_contrast)
    };
    let mut breaches = match usage {
        Usage::Text => on_grounds(Rule::Ink, None, palette.ink_floor()),
        Usage::Border => on_grounds(Rule::Edge, None, EDGE_CONTRAST),
        Usage::Data => on_grounds(Rule::Data, Some(("plot", palette.chart().plot)), EDGE_CONTRAST),
        Usage::Fill => {
            let mut breaches = short(Rule::Fill, [(("text", palette.text), own)], TEXT_CONTRAST, contrast_ratio);
            let muted = [(("text-muted", palette.text_muted), own)];
            breaches.extend(short(Rule::Fill, muted, palette.ink_floor(), contrast_ratio));
            breaches
        }
    };
    for breach in &mut breaches {
        for slot in [&mut breach.ink, &mut breach.ground] {
            if slot.is_empty() {
                *slot = name.to_string();
            }
        }
    }
    breaches
}

/// The first of `from` moved towards `toward` in `steps` equal steps (`from` itself first,
/// `toward` last) that is `ok`; `None` when none is. The one way the look moves a colour until
/// it reads: a tag's ink ([`Palette::tag_ink`]), a scheme's derived colours.
pub fn step_until(from: Color32, toward: Color32, steps: u8, ok: impl Fn(Color32) -> bool) -> Option<Color32> {
    (0..=steps).map(|step| mix(from, toward, f32::from(step) / f32::from(steps.max(1)))).find(|colour| ok(*colour))
}
