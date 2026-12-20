//! The colours, marker shapes and line dashes of charts, one set per theme: the only place a
//! chart's colour is written. [`Palette::chart`] gives a theme's [`ChartColours`].
//!
//! Every colour does one job (the data-viz method's colour formula):
//!
//! - **categorical**: which series, eight hues in a fixed order, given in sequence and never
//!   cycled (past eight series, the eighth onwards fold into one "Other", or into facets; no
//!   hue is reused);
//! - **sequential**: how much, one hue (blue) from low to high value; the low end recedes
//!   toward the plot's ground, so it runs light→dark in light themes and dark→light in dark
//!   ones;
//! - **diverging**: which side of a midpoint, blue below and red above with a neutral grey in
//!   the middle, four equal steps per arm.
//!
//! Status colours (success, warning, danger) never stand for a series, nor a series colour for
//! a status. Glass themes share their solid theme's chart colours: the plot area is always
//! opaque. High-contrast themes ask for markers and dashes on every series as well
//! ([`ChartColours::redundant`]), so identity never rests on hue alone.
//!
//! # Validation
//!
//! The categorical hues are the method's reference palette (blue, orange, aqua, yellow,
//! magenta, green, violet, red), snapped per theme by its rule: hold each hue, move its OKLCH
//! lightness the least that clears every gate on the plot's ground. Checked with the method's
//! `validate_palette.js` (OKLab ΔE ×100; CVD by Machado et al. 2009 at severity 1.0):
//!
//! | Theme (plot ground) | Command | Result |
//! |---|---|---|
//! | `LIGHT`, `GLASS_LIGHT` (`#ffffff`) | `--mode light --surface "#ffffff"` | all PASS: worst adjacent CVD ΔE 11.2, normal 18.5, every hue ≥ 3:1 |
//! | `DARK`, `GLASS_DARK` (`#19191c`) | `--mode dark --surface "#19191c"` | all PASS: worst adjacent CVD ΔE 10.1, normal 21.1, every hue ≥ 3:1 |
//! | `HIGH_CONTRAST_LIGHT` (`#ffffff`) | `--mode light --surface "#ffffff"` | all PASS: worst adjacent CVD ΔE 9.6, normal 17.1, every hue ≥ 4.5:1 |
//! | `HIGH_CONTRAST_DARK` (`#0d0d0f`) | `--mode dark --surface "#0d0d0f"` | all PASS: worst adjacent CVD ΔE 10.1, normal 21.1, every hue ≥ 5.2:1 |
//!
//! With `--pairs all` (scatter, where any two marks meet) the first three slots pass in every
//! theme; past three series such a chart leans on its legend, its markers (high contrast) or
//! facets. The diverging arms pass `--ordinal` (monotone lightness, steps ≥ 0.06, single hue,
//! the step next to the midpoint ≥ 2:1 on the ground). The sequential ramp passes `--ordinal`'s
//! monotone, step and hue checks; its low end sits below 2:1 by design (near zero recedes
//! toward the ground), so a heatmap carries its values in a colour bar and its table view.
//! The tests below keep the invariants: hues against the ground, neighbours apart, ramps
//! monotone.

use egui::Color32;

use super::{Contrast, Look, Material, Palette, RADIUS_SMALL, opaque};

/// A chart's lines (series, regression fits, outlines): 2 points.
pub const CHART_LINE: f32 = 2.0;
/// The thinner rules of a chart: error bars, whiskers, a violin's inner box.
pub const CHART_RULE: f32 = 1.5;
/// Gridlines and axes: a solid hairline.
pub const CHART_GRID: f32 = 1.0;
/// The least diameter of a point's marker (r ≥ 4).
pub const CHART_MARKER: f32 = 8.0;
/// The greatest diameter a size mapping gives a marker.
pub const CHART_MARKER_MAX: f32 = 22.0;
/// The surface gap between touching fills and the surface ring round markers.
pub const CHART_GAP: f32 = 2.0;
/// A bar's greatest thickness: a band's leftover stays air.
pub const CHART_BAR_MAX: f32 = 24.0;
/// The radius of a bar's data end (its baseline end stays square).
pub const CHART_BAR_RADIUS: u8 = RADIUS_SMALL;
/// The greatest width of a box or a violin.
pub const CHART_BOX_MAX: f32 = 56.0;
/// The share of a category's band its bars, boxes or violins take together (seaborn's 0.8).
pub const CHART_BAND_FILL: f32 = 0.8;
/// The opacity a series hue takes as an area's wash (a confidence band, a box's body).
pub const CHART_WASH: f32 = 0.10;
/// The least size of a mark's hover target, larger than the mark.
pub const CHART_HIT: f32 = 24.0;
/// A chart's height unless asked otherwise: the plot and its axes' labels.
pub const CHART_HEIGHT: f32 = 280.0;
/// The room a tick label takes along the x axis, which sets how many ticks fit.
pub const CHART_TICK_SPACING_X: f32 = 80.0;
/// The room a tick label takes along the y axis.
pub const CHART_TICK_SPACING_Y: f32 = 48.0;
/// A tick mark's length.
pub const CHART_TICK: f32 = 4.0;
/// The width of a heatmap's colour bar.
pub const CHART_COLOUR_BAR: f32 = 12.0;
/// The width of a legend's or tooltip's key (a short stroke, a swatch).
pub const CHART_KEY: f32 = 16.0;
/// How many steps a heatmap's colour bar is drawn in.
pub const CHART_COLOUR_BAR_STEPS: usize = 48;
/// The most of a chart's width a categorical y axis's labels take.
pub const CHART_LABEL_SHARE: f32 = 0.25;
/// How strong the veil ([`Palette::veil`]) over a legend entry under the pointer is, of 255.
pub const CHART_LEGEND_VEIL: u8 = 0x10;
/// The least width of a histogram's bar, however many bins share the width.
pub const CHART_BIN_MIN_WIDTH: f32 = 1.0;

/// The height of a range picker's histogram (its colour bar under it is [`CHART_COLOUR_BAR`]
/// tall).
pub const CHART_RANGE_HISTOGRAM: f32 = 56.0;
/// The least width of a range picker.
pub const CHART_RANGE_MIN_WIDTH: f32 = 64.0;
/// How near (points) the pointer must be to a range picker's edge to take it.
pub const CHART_RANGE_GRAB: f32 = 8.0;
/// The tab on top of a range picker's edge, to grab it by: width and height.
pub const CHART_RANGE_HANDLE: [f32; 2] = [8.0, 10.0];
/// The width of a range picker's edge while hovered, dragged or moved by keys (else
/// [`CHART_LINE`]).
pub const CHART_RANGE_EDGE_ACTIVE: f32 = 3.0;
/// How far a range picker's histogram fades into its ground outside the range.
pub const CHART_RANGE_FADE: f32 = 0.6;
/// How many steps a range picker's colour bar is drawn in between its edges.
pub const CHART_RANGE_BAR_STEPS: usize = 64;

/// A colour the program's data gives (RGBA, not premultiplied), as egui paints it: one a
/// colour map computes, or a class's colour (an annotation's shapes, a canvas label, a
/// [`chip`](crate::controls::chip())). The one door from data's numbers into the painter: a
/// part that shows data in the data's colours makes no colour of its own, and no control's
/// look comes through here.
#[expect(clippy::disallowed_methods, reason = "the one door from the data's colours into the painter")]
pub fn data_colour([r, g, b, a]: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A colour the program's data gives, as the data says it (a class's colour, an
/// annotation's shapes', a canvas label's, a [`chip`](crate::controls::chip())'s): red, green,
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
/// let _ = trellis_egui::look::chart::ClassColour::from(egui::Color32::RED);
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

    /// The colour egui paints with: the look's one door from data's numbers into the painter.
    pub fn colour(self) -> Color32 {
        data_colour(self.0)
    }

    /// A colour the look itself resolved as data (a scheme's data colour): its numbers.
    pub(crate) fn from_resolved(colour: Color32) -> Self {
        ClassColour(colour.to_srgba_unmultiplied())
    }
}

/// The colours a theme draws charts with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartColours {
    /// The plot area's ground: opaque in every theme, glass included.
    pub plot: Color32,
    /// The series hues, in the order series take them.
    pub categorical: [Color32; 8],
    /// A magnitude from its lowest value to its highest.
    pub sequential: [Color32; 7],
    /// From the far low end through the neutral midpoint (index 4) to the far high end.
    pub diverging: [Color32; 9],
    /// Whether every series also takes its [`marker`](ChartColours::marker) and
    /// [`dash`](ChartColours::dash), whatever the chart maps to style: high contrast.
    pub redundant: bool,
    /// Gridlines: a hairline one step off the plot's ground, recessive.
    pub grid: Color32,
    /// The axes' baselines and tick marks: a step firmer than the grid.
    pub axis: Color32,
    /// The de-emphasis grey of "Other", the one series the eighth level onwards fold into when
    /// there are more than eight: never a ninth hue.
    pub other: Color32,
}

impl ChartColours {
    /// The number of series hues; a series past it has none ([`ChartColours::series`]).
    pub const SERIES: usize = 8;

    /// The hue of the series at `index`, or `None` past the eighth: hues are never cycled.
    pub fn series(&self, index: usize) -> Option<Color32> {
        self.categorical.get(index).copied()
    }

    /// The marker of the series at `index`, in a fixed order (cycling past eight: shapes back
    /// up the hue, they are not the identity alone).
    pub fn marker(index: usize) -> MarkerShape {
        MARKERS[index % MARKERS.len()]
    }

    /// The dash pattern of the series at `index` (see [`DASHES`]).
    pub fn dash(index: usize) -> &'static [f32] {
        DASHES[index % DASHES.len()]
    }
}

/// The shape of a point's marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerShape {
    /// A filled circle.
    Circle,
    /// A filled square.
    Square,
    /// A filled diamond (a square turned 45°).
    Diamond,
    /// A filled triangle pointing up.
    TriangleUp,
    /// A filled triangle pointing down.
    TriangleDown,
    /// A filled, thick ×.
    Cross,
    /// A filled, thick +.
    Plus,
    /// A filled hexagon.
    Hexagon,
}

/// The markers series take in order: the filled, compact shapes first, those most unlike a
/// circle next.
pub const MARKERS: [MarkerShape; 8] = [
    MarkerShape::Circle,
    MarkerShape::Square,
    MarkerShape::TriangleUp,
    MarkerShape::Diamond,
    MarkerShape::Cross,
    MarkerShape::TriangleDown,
    MarkerShape::Plus,
    MarkerShape::Hexagon,
];

/// The dash patterns lines take in order, as on and off lengths in points (empty: solid).
pub const DASHES: [&[f32]; 8] = [
    &[],
    &[6.0, 4.0],
    &[2.0, 3.0],
    &[10.0, 3.0, 2.0, 3.0],
    &[12.0, 4.0],
    &[6.0, 3.0, 2.0, 3.0, 2.0, 3.0],
    &[3.0, 6.0],
    &[10.0, 3.0, 2.0, 3.0, 2.0, 3.0],
];

#[expect(clippy::disallowed_methods, reason = "the look's colours, written once here")]
const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// The light themes' series hues: at least 3:1 on white.
const CATEGORICAL_LIGHT: [Color32; 8] = [
    hex(0x257DE0),
    hex(0xF06E2B),
    hex(0x06A786),
    hex(0xC88800),
    hex(0xDE709D),
    hex(0x008A17),
    hex(0x6A4CE2),
    hex(0xEC4647),
];

/// The dark themes' series hues, also high contrast's dark: at least 4.5:1 on both grounds.
const CATEGORICAL_DARK: [Color32; 8] = [
    hex(0x338CED),
    hex(0xE76624),
    hex(0x00A888),
    hex(0xD28E05),
    hex(0xE24D8B),
    hex(0x0AAC23),
    hex(0x9887EF),
    hex(0xEB6263),
];

/// High contrast's light series hues: at least 4.5:1 on white.
const CATEGORICAL_HIGH_LIGHT: [Color32; 8] = [
    hex(0x1C76D9),
    hex(0xC95100),
    hex(0x00866B),
    hex(0xA06C02),
    hex(0xBC5280),
    hex(0x008A17),
    hex(0x6A4CE2),
    hex(0xDD363B),
];

/// The blue ramp's steps 100, 200, … 700, light to dark.
const BLUE: [Color32; 7] =
    [hex(0xCCE3FD), hex(0x9DC8F7), hex(0x6AABF1), hex(0x338CED), hex(0x2370CD), hex(0x1757AC), hex(0x0E3D7E)];

const SEQUENTIAL_LIGHT: [Color32; 7] = BLUE;
const SEQUENTIAL_DARK: [Color32; 7] = [BLUE[6], BLUE[5], BLUE[4], BLUE[3], BLUE[2], BLUE[1], BLUE[0]];

/// Light: far ends dark (blue 700/red 700), the steps toward the light grey midpoint lighter.
/// The red arm takes the blue steps' OKLCH lightness at the hue of a critical red.
const DIVERGING_LIGHT: [Color32; 9] = [
    hex(0x0E3D7E),
    hex(0x1B64BE),
    hex(0x338CED),
    hex(0x84B9F3),
    hex(0xEFEFEF),
    hex(0xEE9B94),
    hex(0xDE5954),
    hex(0xAF3534),
    hex(0x721C1C),
];

/// Dark: the midpoint a dark grey near the ground, the far ends light.
const DIVERGING_DARK: [Color32; 9] = [
    hex(0x9DC8F7),
    hex(0x6AABF1),
    hex(0x338CED),
    hex(0x1757AC),
    hex(0x383838),
    hex(0x9D2B2B),
    hex(0xDE5954),
    hex(0xEA877F),
    hex(0xF4B0A9),
];

impl Palette {
    /// This theme's chart colours: glass shares its solid theme's (the plot is opaque), high
    /// contrast has hues of its own and asks for markers and dashes. The plot is
    /// [`Palette::plot`] and its furniture the edges and quieter text of this palette, so a
    /// colour scheme that changes them changes the chart too; one that changes the surface
    /// does not.
    pub fn chart(&self) -> ChartColours {
        let high = self.look.contrast == Contrast::High;
        let categorical = match (self.dark, high) {
            (false, false) => CATEGORICAL_LIGHT,
            (false, true) => CATEGORICAL_HIGH_LIGHT,
            (true, _) => CATEGORICAL_DARK,
        };
        let (sequential, diverging) =
            if self.dark { (SEQUENTIAL_DARK, DIVERGING_DARK) } else { (SEQUENTIAL_LIGHT, DIVERGING_LIGHT) };
        let solid = self.solid();
        ChartColours {
            plot: opaque(self.plot),
            categorical,
            sequential,
            diverging,
            redundant: high,
            grid: solid.border,
            axis: solid.border_strong,
            other: solid.text_muted,
        }
    }

    /// The palette the plot's furniture is drawn with: this one, or in glass its solid theme's
    /// edges and quieter text (glass sets its own for a translucent ground). A slot a colour
    /// scheme changed in glass (its value not the built-in glass one) is kept, opaque, so the
    /// chart follows the scheme as the rest of the window does.
    fn solid(&self) -> Palette {
        if !self.is_glass() {
            return *self;
        }
        let built_in = self.look.palette(self.dark);
        let solid = Look { material: Material::Solid, ..self.look }.palette(self.dark);
        let kept = |own: Color32, glass: Color32, solid: Color32| if own == glass { solid } else { opaque(own) };
        Palette {
            border: kept(self.border, built_in.border, solid.border),
            border_strong: kept(self.border_strong, built_in.border_strong, solid.border_strong),
            text_muted: kept(self.text_muted, built_in.text_muted, solid.text_muted),
            ..solid
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{
        DARK, GLASS_DARK, GLASS_LIGHT, HIGH_CONTRAST_DARK, HIGH_CONTRAST_LIGHT, LIGHT, Theme, contrast_ratio,
        linear_rgb,
    };
    use super::ClassColour;
    use super::*;

    /// `colour` as linear light.
    pub(in crate::look) fn linear(colour: Color32) -> [f64; 3] {
        linear_rgb(colour).map(f64::from)
    }

    fn oklab([r, g, b]: [f64; 3]) -> [f64; 3] {
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        [
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        ]
    }

    /// Machado, Oliveira & Fernandes (2009), severity 1.0, on linear RGB.
    const PROTAN: [[f64; 3]; 3] =
        [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
    const DEUTAN: [[f64; 3]; 3] =
        [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]];

    fn simulate(m: &[[f64; 3]; 3], [r, g, b]: [f64; 3]) -> [f64; 3] {
        m.map(|row| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0))
    }

    /// Euclidean distance in OKLab ×100.
    pub(in crate::look) fn delta_e(a: [f64; 3], b: [f64; 3]) -> f64 {
        let (a, b) = (oklab(a), oklab(b));
        100.0 * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn lightness(colour: Color32) -> f64 {
        oklab(linear(colour))[0]
    }

    #[test]
    fn series_hues_stand_out_from_the_plot() {
        for palette in Theme::ALL.map(Theme::palette) {
            let chart = palette.chart();
            assert!(chart.plot.is_opaque());
            let least = if palette.is_high_contrast() { 4.5 } else { 3.0 };
            for hue in chart.categorical {
                let ratio = contrast_ratio(hue, chart.plot);
                assert!(ratio >= least - 0.01, "{hue:?} on {:?}: {ratio:.2}", chart.plot);
            }
        }
    }

    /// The "Other" grey is a mark on the plot (3:1 or more); gridlines and axes stand off the
    /// ground, the axes firmer than the grid.
    #[test]
    fn furniture_and_other_stand_off_the_plot() {
        for palette in Theme::ALL.map(Theme::palette) {
            let chart = palette.chart();
            assert!(contrast_ratio(chart.other, chart.plot) >= 3.0, "{:?}", chart.other);
            let (grid, axis) = (contrast_ratio(chart.grid, chart.plot), contrast_ratio(chart.axis, chart.plot));
            assert!(grid > 1.1 && axis > grid, "grid {grid:.2} axis {axis:.2}");
            assert!(chart.grid.is_opaque() && chart.axis.is_opaque() && chart.other.is_opaque());
        }
    }

    #[test]
    fn neighbouring_series_stay_apart_in_every_vision() {
        for palette in Theme::ALL.map(Theme::palette) {
            let hues = palette.chart().categorical.map(linear);
            for pair in hues.windows(2) {
                let normal = delta_e(pair[0], pair[1]);
                assert!(normal >= 15.0, "normal vision: {normal:.1}");
                for matrix in [&PROTAN, &DEUTAN] {
                    let cvd = delta_e(simulate(matrix, pair[0]), simulate(matrix, pair[1]));
                    assert!(cvd >= 8.0, "colour-vision deficiency: {cvd:.1}");
                }
            }
        }
    }

    #[test]
    fn series_hues_sit_in_the_lightness_band_and_are_not_status_colours() {
        for palette in Theme::ALL.map(Theme::palette) {
            let (low, high) = if palette.dark { (0.48, 0.70) } else { (0.43, 0.78) };
            for hue in palette.chart().categorical {
                let l = lightness(hue);
                assert!((low..=high).contains(&l), "{hue:?}: L {l:.3}");
                for status in [palette.success, palette.warning, palette.danger, palette.accent, palette.accent_ink] {
                    assert_ne!(hue, status);
                }
            }
        }
    }

    #[test]
    fn ramps_run_one_way_with_a_grey_midpoint() {
        for palette in Theme::ALL.map(Theme::palette) {
            let chart = palette.chart();
            let toward_ground = |colours: &[Color32]| -> Vec<f64> {
                // Distance in lightness from the plot's ground, low value first.
                let ground = lightness(chart.plot);
                colours.iter().map(|c| (lightness(*c) - ground).abs()).collect()
            };
            let seq = toward_ground(&chart.sequential);
            assert!(seq.windows(2).all(|w| w[1] > w[0] + 0.06), "{seq:?}");
            let mid = chart.diverging[4];
            assert!(mid.r() == mid.g() && mid.g() == mid.b(), "a grey midpoint");
            let mid_l = lightness(mid);
            let low: Vec<f64> = chart.diverging[..5].iter().rev().map(|c| (lightness(*c) - mid_l).abs()).collect();
            let high: Vec<f64> = chart.diverging[4..].iter().map(|c| (lightness(*c) - mid_l).abs()).collect();
            for arm in [low, high] {
                assert!(arm.windows(2).all(|w| w[1] > w[0] + 0.02), "{arm:?}");
            }
        }
    }

    #[test]
    fn glass_shares_solid_and_high_contrast_asks_for_shapes() {
        assert_eq!(GLASS_LIGHT.chart(), LIGHT.chart());
        assert_eq!(GLASS_DARK.chart(), DARK.chart());
        assert!(HIGH_CONTRAST_LIGHT.chart().redundant && HIGH_CONTRAST_DARK.chart().redundant);
        assert!(!LIGHT.chart().redundant && !DARK.chart().redundant);
        assert_eq!(LIGHT.chart().series(0), Some(CATEGORICAL_LIGHT[0]));
        assert_eq!(LIGHT.chart().series(ChartColours::SERIES), None, "never cycled");
        let shapes: std::collections::HashSet<_> = MARKERS.iter().collect();
        assert_eq!(shapes.len(), MARKERS.len());
        assert_eq!(ChartColours::marker(9), MARKERS[1]);
        assert!(ChartColours::dash(0).is_empty() && ChartColours::dash(1).len().is_multiple_of(2));
        assert!(DASHES.iter().all(|dash| dash.len().is_multiple_of(2) && dash.iter().all(|len| *len > 0.0)));
    }

    #[test]
    fn a_class_colour_is_its_numbers_and_comes_from_egui_unchanged() {
        let colour = ClassColour::rgba(200, 40, 10, 128);
        assert_eq!(colour.to_array(), [200, 40, 10, 128]);
        let [r, g, b, a] = colour.colour().to_srgba_unmultiplied();
        assert!(r.abs_diff(200) <= 1 && (g, b, a) == (40, 10, 128), "premultiplied, within rounding");
        assert_eq!(ClassColour::rgb(200, 40, 10).colour().to_srgba_unmultiplied(), [200, 40, 10, 255]);
        assert_eq!(ClassColour::from_resolved(ClassColour::rgb(1, 2, 3).colour()), ClassColour::rgb(1, 2, 3));
    }
}
