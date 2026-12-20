//! Colour maps and display ranges of Trellis charts, for numeric images (depth maps, thermal
//! frames, float rasters) and heatmaps: the values set a range, and a number placed 0..=1 on
//! it becomes a colour. Pure functions of numbers returning `[u8; 3]` (RGB) or `[u8; 4]`
//! (RGBA, not premultiplied), with no dependency at all: a program without a user interface
//! (an imaging library, a renderer, a command-line tool) chooses a range and colours a value
//! on it with the same rules and the same maps as a Trellis chart and its colour bar do.
//!
//! [`Range`] chooses the range from the values (their least and greatest, two percentiles of
//! them, or two numbers given) and [`ValueHistogram`] counts them, to see where they lie
//! before choosing; [`place`] says where a value falls on a range; [`Colormap`] names the
//! maps; [`Shading`] adds what a picture needs around one: reversed or not, and the colours of
//! values under the range, over it and invalid.
//!
//! # Which map
//!
//! - **[`Colormap::Grayscale`], [`Colormap::Viridis`], [`Colormap::Inferno`]**: perceptually
//!   uniform, lightness rising with the value, legible to colour-blind readers and in print.
//!   Use one of these by default for ordered data; viridis is the usual choice, inferno when
//!   the high end should glow, grayscale to read a raster as a photograph.
//! - **[`Colormap::Turbo`], [`Colormap::Jet`]**: rainbows. Many hues tell small steps apart in
//!   depth maps and other numeric images where reading a value's exact level matters more
//!   than its order at a glance, but their lightness does not rise steadily (jet has false
//!   edges at cyan and yellow, turbo fewer), they fail colour-blind readers, and they print
//!   badly. Offer them only as a choice in numeric-image tools, always with a colour bar,
//!   never as a chart's default; prefer turbo to jet.
//! - **[`Colormap::Ironbow`], [`Colormap::Hot`]**: the thermal-camera conventions (black
//!   through violet and red to white; black through red and yellow to white), for readers
//!   used to them.
//!
//! A chart's own sequential and diverging ramps stay the look's (the egui module's
//! `ChartColours`): a chart's heatmap takes one of these maps only when asked.
//!
//! # Sources
//!
//! Each map is a table of 256 colours read as matplotlib reads its maps: the colour at `t` is
//! entry `floor(t × 256)` (the last for `t = 1`), so the colours at 0, 0.5 and 1 are
//! matplotlib's to the unit. `tools/generate_tables.py` regenerates the tables with
//! matplotlib 3.11.2 from:
//!
//! - viridis and inferno: Nathaniel J. Smith, Stéfan van der Walt and Eric Firing's maps
//!   for matplotlib, released under CC0 (public domain dedication);
//! - turbo: Anton Mikhailov's map, Copyright 2019 Google LLC, under the Apache License,
//!   Version 2.0, as matplotlib ships it;
//! - jet and hot: matplotlib's piecewise-linear segment data, sampled at 256 points,
//!   Copyright (c) 2012- Matplotlib Development Team, under the matplotlib License;
//! - grayscale: the identity ramp; ironbow: seven stops (black, blue-violet, violet, red,
//!   orange, yellow, white) interpolated linearly.
//!
//! The full licence texts and a summary of the changes made to the matplotlib data are in the
//! crate's `THIRD_PARTY_NOTICES.md`.

mod place;
mod range;
mod tables;

pub use place::{Place, place, position, share_of};
pub use range::{DEFAULT_PERCENTILE, HISTOGRAM_BINS, Range, ValueHistogram};

/// The colour maps there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Colormap {
    /// Black to white.
    #[default]
    Grayscale,
    /// Dark violet through blue and green to yellow; perceptually uniform.
    Viridis,
    /// Black through purple and red to pale yellow; perceptually uniform.
    Inferno,
    /// A rainbow from dark blue through green and yellow to dark red, smoother than jet.
    Turbo,
    /// The classic rainbow from dark blue through cyan and yellow to dark red.
    Jet,
    /// The thermal-camera map: black through blue-violet, red and orange to white.
    Ironbow,
    /// Black through red and yellow to white.
    Hot,
}

impl Colormap {
    /// Every map, in the order a picker lists them.
    pub const ALL: [Colormap; 7] = [
        Colormap::Grayscale,
        Colormap::Viridis,
        Colormap::Inferno,
        Colormap::Turbo,
        Colormap::Jet,
        Colormap::Ironbow,
        Colormap::Hot,
    ];

    /// The map's name, lower case (`"grayscale"`, `"viridis"`, …): for settings files.
    pub const fn name(self) -> &'static str {
        match self {
            Colormap::Grayscale => "grayscale",
            Colormap::Viridis => "viridis",
            Colormap::Inferno => "inferno",
            Colormap::Turbo => "turbo",
            Colormap::Jet => "jet",
            Colormap::Ironbow => "ironbow",
            Colormap::Hot => "hot",
        }
    }

    /// The map named `name` ([`Colormap::name`]'s spelling).
    pub fn from_name(name: &str) -> Option<Colormap> {
        Colormap::ALL.into_iter().find(|map| map.name() == name)
    }

    /// The map's 256 colours, low to high.
    pub const fn table(self) -> &'static [[u8; 3]; 256] {
        match self {
            Colormap::Grayscale => &tables::GRAYSCALE,
            Colormap::Viridis => &tables::VIRIDIS,
            Colormap::Inferno => &tables::INFERNO,
            Colormap::Turbo => &tables::TURBO,
            Colormap::Jet => &tables::JET,
            Colormap::Ironbow => &tables::IRONBOW,
            Colormap::Hot => &tables::HOT,
        }
    }

    /// The colour at `t` (kept to 0..=1; `NaN` is 0): entry `floor(t × 256)` of the table.
    pub fn sample(self, t: f64) -> [u8; 3] {
        let table = self.table();
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let index = ((t * 256.0) as usize).min(table.len() - 1);
        table[index]
    }

    /// `steps` colours evenly from the low end to the high end (from high to low when
    /// `reverse`): a colour bar's.
    pub fn colour_bar(self, steps: usize, reverse: bool) -> Vec<[u8; 3]> {
        let last = steps.saturating_sub(1).max(1) as f64;
        (0..steps)
            .map(|step| {
                let t = step as f64 / last;
                self.sample(if reverse { 1.0 - t } else { t })
            })
            .collect()
    }
}

/// The colour of an invalid value by default: magenta, which no map uses.
pub const INVALID_COLOUR: [u8; 4] = [255, 0, 255, 255];

/// How values are shaded: a map, run forwards or reversed, and the colours of values under the
/// range, over it and invalid. RGBA, not premultiplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shading {
    /// The colour map.
    pub colormap: Colormap,
    /// The map run from its high end to its low end.
    pub reverse: bool,
    /// The colour of a value below the range (`None`: the map's low end, as shown).
    pub under: Option<[u8; 4]>,
    /// The colour of a value above the range (`None`: the map's high end, as shown).
    pub over: Option<[u8; 4]>,
    /// The colour of an invalid value (`NaN`).
    pub invalid: [u8; 4],
}

impl Default for Shading {
    /// Grayscale, forwards, the map's ends past the range, [`INVALID_COLOUR`] for `NaN`.
    fn default() -> Shading {
        Shading::new(Colormap::Grayscale)
    }
}

impl From<Colormap> for Shading {
    /// [`Shading::new`]: the map forwards, its ends past the range, [`INVALID_COLOUR`] for
    /// `NaN`.
    fn from(colormap: Colormap) -> Shading {
        Shading::new(colormap)
    }
}

impl Shading {
    /// `colormap` forwards, its ends past the range, [`INVALID_COLOUR`] for `NaN`.
    pub const fn new(colormap: Colormap) -> Shading {
        Shading { colormap, reverse: false, under: None, over: None, invalid: INVALID_COLOUR }
    }

    /// The same, the map reversed or not.
    pub const fn reversed(mut self, reverse: bool) -> Shading {
        self.reverse = reverse;
        self
    }

    /// The same, values below the range in `under`, above it in `over` (`None`: the map's
    /// ends).
    pub const fn past(mut self, under: Option<[u8; 4]>, over: Option<[u8; 4]>) -> Shading {
        self.under = under;
        self.over = over;
        self
    }

    /// The same, invalid values in `invalid`.
    pub const fn with_invalid(mut self, invalid: [u8; 4]) -> Shading {
        self.invalid = invalid;
        self
    }

    /// The map's colour at `t` (0..=1, kept there; `NaN` is 0, the range's low end), reversed
    /// if it is; opaque.
    pub fn mapped(&self, t: f64) -> [u8; 4] {
        // `NaN` is the low end before reversing, as `sample` takes it for an unreversed map.
        let t = if t.is_nan() { 0.0 } else { t };
        let [r, g, b] = self.colormap.sample(if self.reverse { 1.0 - t } else { t });
        [r, g, b, 255]
    }

    /// The colour of `value` shown over `range` ([`place`]): invalid, under,
    /// over, or the map's colour at its position.
    pub fn shade(&self, value: f64, range: (f64, f64)) -> [u8; 4] {
        match place(value, range) {
            Place::Invalid => self.invalid,
            Place::Under => self.under.unwrap_or_else(|| self.mapped(0.0)),
            Place::Over => self.over.unwrap_or_else(|| self.mapped(1.0)),
            Place::At(t) => self.mapped(t),
        }
    }

    /// `values` shaded over `range`, four bytes (RGBA) a value, appended to `rgba`: a picture's
    /// pixels, ready for a texture.
    pub fn shade_into(&self, values: &[f64], range: (f64, f64), rgba: &mut Vec<u8>) {
        rgba.reserve(values.len() * 4);
        for value in values {
            rgba.extend_from_slice(&self.shade(*value, range));
        }
    }

    /// `steps` colours from the range's low end to its high end, as shown (reversed if it is).
    pub fn colour_bar(&self, steps: usize) -> Vec<[u8; 3]> {
        self.colormap.colour_bar(steps, self.reverse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crate's notices and the repository's are one text: the crate ships on its own.
    #[test]
    fn third_party_notices_are_the_same_in_the_crate_and_the_repository() {
        let crate_notices = include_str!("../THIRD_PARTY_NOTICES.md");
        let repository_notices = include_str!("../../../THIRD_PARTY_NOTICES.md");
        assert_eq!(crate_notices, repository_notices);
        for needle in [
            "Copyright (c) 2012- Matplotlib Development Team; All Rights Reserved",
            "Copyright 2019 Google LLC",
            "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
            "License agreement for matplotlib versions 1.3.0 and later",
        ] {
            assert!(crate_notices.contains(needle), "{needle}");
        }
    }

    /// The colours at 0, 0.5 and 1 straight from matplotlib 3.11's own call
    /// (`round(cmap(t)[:3] * 255)`, the map resampled to 256 entries where it is segment data).
    const REFERENCE: [(Colormap, [[u8; 3]; 3]); 6] = [
        (Colormap::Viridis, [[68, 1, 84], [33, 145, 140], [253, 231, 37]]),
        (Colormap::Inferno, [[0, 0, 4], [188, 55, 84], [252, 255, 164]]),
        (Colormap::Turbo, [[48, 18, 59], [164, 252, 60], [122, 4, 3]]),
        (Colormap::Jet, [[0, 0, 128], [125, 255, 122], [128, 0, 0]]),
        (Colormap::Hot, [[11, 0, 0], [255, 92, 0], [255, 255, 255]]),
        (Colormap::Grayscale, [[0, 0, 0], [128, 128, 128], [255, 255, 255]]),
    ];

    #[test]
    fn maps_agree_with_their_reference_at_both_ends_and_the_middle() {
        for (map, [low, middle, high]) in REFERENCE {
            assert_eq!([map.sample(0.0), map.sample(0.5), map.sample(1.0)], [low, middle, high], "{map:?}");
        }
        // Ironbow has no reference library: its stops are its reference. Entry 128 of 256 lies
        // a little past the middle stop (220, 50, 60) towards the next (250, 140, 0).
        let ironbow = Colormap::Ironbow;
        assert_eq!(
            [ironbow.sample(0.0), ironbow.sample(0.5), ironbow.sample(1.0)],
            [[0, 0, 0], [220, 51, 59], [255, 255, 255]]
        );
    }

    #[test]
    fn samples_are_kept_to_the_map() {
        for map in Colormap::ALL {
            assert_eq!(map.sample(-3.0), map.sample(0.0));
            assert_eq!(map.sample(7.0), map.sample(1.0));
            assert_eq!(map.sample(f64::NAN), map.sample(0.0));
            assert_eq!(map.sample(0.0), map.table()[0]);
            assert_eq!(map.sample(1.0), map.table()[255]);
            assert_eq!(Colormap::from_name(map.name()), Some(map));
        }
        assert_eq!(Colormap::from_name("rainbow"), None);
    }

    /// The perceptually uniform maps' lightness rises from end to end.
    #[test]
    fn uniform_maps_grow_lighter() {
        let luma = |[r, g, b]: [u8; 3]| 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
        for map in [Colormap::Grayscale, Colormap::Viridis, Colormap::Inferno] {
            let table = map.table();
            assert!(table.windows(16).all(|pair| luma(pair[15]) > luma(pair[0])), "{map:?}");
        }
    }

    /// As the source's tests: grayscale reversed runs white to black; past a manual range the
    /// map's ends or the colours given; NaN the invalid colour.
    #[test]
    fn shading_reverses_and_colours_what_lies_past_the_range() {
        let grey = Shading::default();
        assert_eq!(grey.reversed(true).colour_bar(3), [[255, 255, 255], [128, 128, 128], [0, 0, 0]]);
        let range = (250.0, 750.0);
        let shaded = |shading: Shading| [0.0, 500.0, 1000.0].map(|value| shading.shade(value, range));
        let ends = shaded(grey);
        assert_eq!((ends[0], ends[2]), ([0, 0, 0, 255], [255, 255, 255, 255]));
        let marked = shaded(grey.past(Some([0, 0, 255, 255]), Some([255, 0, 0, 128])));
        assert_eq!(marked, [[0, 0, 255, 255], ends[1], [255, 0, 0, 128]]);
        let reversed = shaded(grey.reversed(true));
        assert_eq!((reversed[0], reversed[2]), ([255, 255, 255, 255], [0, 0, 0, 255]));
        assert_eq!(grey.shade(f64::NAN, range), INVALID_COLOUR);
        assert_eq!(grey.with_invalid([1, 2, 3, 255]).shade(f64::NAN, range), [1, 2, 3, 255]);
    }

    /// One repeated value: its infinities take the over and under colours, its other values
    /// the map's low end; unmarked, the infinities take the map's ends.
    #[test]
    fn infinities_past_an_empty_range_take_the_end_colours() {
        let (over, under) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let shading = Shading::default().past(Some(under), Some(over));
        let values = [5.0, f64::INFINITY, f64::NEG_INFINITY, 5.0];
        // The range of the finite values: the one repeated value.
        let range = (5.0, 5.0);
        let mut rgba = Vec::new();
        shading.shade_into(&values, range, &mut rgba);
        let low = shading.mapped(0.0);
        assert_eq!(rgba, [low, over, under, low].concat());
        let infinite = [f64::INFINITY, f64::NEG_INFINITY];
        // No finite value: the empty range at 0.
        let range = (0.0, 0.0);
        assert_eq!(infinite.map(|value| shading.shade(value, range)), [over, under]);
        let plain = Shading::default();
        assert_eq!(infinite.map(|value| plain.shade(value, range)), [plain.mapped(1.0), plain.mapped(0.0)]);
    }

    /// `NaN` is the range's low end whether the map runs forwards or reversed, as any value
    /// below the range is.
    #[test]
    fn mapped_nan_is_the_low_end_either_way() {
        for map in Colormap::ALL {
            for reverse in [false, true] {
                let shading = Shading::new(map).reversed(reverse);
                assert_eq!(shading.mapped(f64::NAN), shading.mapped(0.0), "{map:?} reversed {reverse}");
                assert_eq!(shading.mapped(-3.0), shading.mapped(0.0), "{map:?} reversed {reverse}");
            }
        }
    }

    /// A map alone is its shading forwards, with the default colours past the range.
    #[test]
    fn a_map_is_its_forward_shading() {
        for map in Colormap::ALL {
            assert_eq!(Shading::from(map), Shading::new(map));
        }
    }

    #[test]
    fn colour_bars_have_the_steps_asked_for() {
        assert!(Colormap::Viridis.colour_bar(0, false).is_empty());
        assert_eq!(Colormap::Viridis.colour_bar(1, false), [[68, 1, 84]]);
        let bar = Colormap::Turbo.colour_bar(5, false);
        assert_eq!((bar[0], bar[4]), (Colormap::Turbo.sample(0.0), Colormap::Turbo.sample(1.0)));
        let reversed = Colormap::Turbo.colour_bar(5, true);
        assert_eq!(reversed.iter().rev().copied().collect::<Vec<_>>(), bar);
    }
}
