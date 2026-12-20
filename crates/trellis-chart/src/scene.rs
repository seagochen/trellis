//! What a chart draws, in the data's own units and free of any theme: its axes, its series
//! (the legend's entries), its marks, where the pointer finds a value, and the rows its table
//! view lists. Built once from the frame and the spec ([`crate::kinds`]) and kept while
//! neither changes; colours are looked up from the series' slots when it is painted.

use crate::spec::Kind;
use crate::stats::boxplot::BoxStats;

/// A point in the data's units: x, y (a category's position is its index).
pub(crate) type At = [f64; 2];

/// What a chart draws.
#[derive(Clone, Debug)]
pub(crate) struct Scene {
    pub kind: Kind,
    pub x: Axis,
    pub y: Axis,
    /// The axes' titles: the columns' names, or what the heights say.
    pub x_title: String,
    pub y_title: String,
    /// The series by hue, in order; one unnamed entry when hue is not mapped.
    pub hues: Vec<Entry>,
    /// The levels of the style column, when mapped.
    pub styles: Vec<Entry>,
    /// The size mapping's key, when mapped.
    pub sizes: Option<SizeKey>,
    pub marks: Vec<Mark>,
    pub hover: Hover,
    pub table: Table,
    /// A heatmap's colour scale.
    pub scale: Option<ColourScale>,
    /// How a legend entry keys its series.
    pub key: Key,
    /// The columns mapped to hue and style: the legend's headings.
    pub hue_column: Option<String>,
    pub style_column: Option<String>,
    /// A following chart's view: the newest span of x and the extent of y over it.
    pub follow: Option<((f64, f64), (f64, f64))>,
    /// Which computation of the chart this is, set by [`crate::pace`]: another whenever the
    /// data, the spec or the statistics' completeness changes. The table view's version.
    pub version: u64,
}

impl Scene {
    /// The scene with finite numbers only: its marks pruned ([`Mark::finite`]), a crosshair's
    /// tracks too. The one rule that keeps statistics gone wrong (a density over values a ulp
    /// apart, a mean past the largest `f64`) off the screen: every scene built passes it
    /// ([`crate::kinds`]), so the painter and the crosshair only see finite numbers.
    pub fn finite(mut self) -> Scene {
        self.marks = std::mem::take(&mut self.marks).into_iter().filter_map(Mark::finite).collect();
        if let Hover::Crosshair(tracks) = &mut self.hover {
            for track in tracks {
                track.points.retain(|at| all_finite(at));
            }
        }
        self
    }

    /// The hue legend's heading.
    pub fn hue_title(&self) -> Option<String> {
        self.hue_column.clone()
    }

    /// The style legend's heading.
    pub fn style_title(&self) -> Option<String> {
        self.style_column.clone()
    }

    /// Whether the series are named (hue is mapped): a legend then lists them.
    pub fn has_hue_legend(&self) -> bool {
        self.hues.len() > 1 || self.hues.first().is_some_and(|entry| !entry.label.is_empty())
    }
}

/// An axis: numbers between the data's least and greatest (a baseline at zero included where
/// marks grow from it), or categories in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Axis {
    Continuous { low: f64, high: f64 },
    Categorical(Vec<String>),
}

impl Axis {
    /// Whether the axis zooms and pans.
    pub fn is_continuous(&self) -> bool {
        matches!(self, Axis::Continuous { .. })
    }
}

/// A legend entry: a level's name and the hue slot it takes (`None`: "Other", in grey).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub label: String,
    pub slot: Option<usize>,
}

impl Entry {
    /// The index of its marker and dash: its slot's, "Other" after the eight.
    pub fn style_index(&self) -> usize {
        self.slot.unwrap_or(crate::semantic::MAX_LEVELS - 1)
    }
}

/// The size mapping's key: a few values and the diameters they take.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SizeKey {
    pub title: String,
    pub steps: Vec<(String, f32)>,
}

/// Which series a mark, a value or a row belongs to: a hue entry and, when style is mapped, a
/// style entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Tag {
    pub hue: usize,
    pub style: Option<usize>,
}

impl Tag {
    /// The series of hue entry `hue`, no style.
    pub fn hue(hue: usize) -> Tag {
        Tag { hue, style: None }
    }
}

/// How a bar spans x: between two edges (a histogram's bins, touching), or in a slot of a
/// category's band (centre and the slot's width; drawn no thicker than the look allows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Span {
    Edges(f64, f64),
    Slot { centre: f64, width: f64 },
}

impl Span {
    /// Whether its numbers are finite.
    fn is_finite(&self) -> bool {
        match *self {
            Span::Edges(left, right) => all_finite(&[left, right]),
            Span::Slot { centre, width } => all_finite(&[centre, width]),
        }
    }
}

/// Whether every one of `values` is finite.
fn all_finite(values: &[f64]) -> bool {
    values.iter().all(|value| value.is_finite())
}

/// A mark, in the data's units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    /// A point; `size` its diameter in points.
    Point { tag: Tag, at: At, size: f32 },
    /// A line through points, in order; `steps` draws it as stairs (an ECDF).
    Path { tag: Tag, points: Vec<At>, steps: bool },
    /// A wash between two edges over the same x (a band, a histogram's area).
    Area { tag: Tag, x: Vec<f64>, low: Vec<f64>, high: Vec<f64> },
    /// A bar from `base` to `tip`, its tip end rounded.
    Bar { tag: Tag, span: Span, base: f64, tip: f64 },
    /// An error bar along y at x, of its bar's series.
    ErrorBar { tag: Tag, x: f64, low: f64, high: f64 },
    /// A box summary in a slot.
    Box { tag: Tag, centre: f64, width: f64, stats: BoxStats },
    /// A violin in a slot: its half-widths (0 to 1 of the slot's half) along y.
    Violin { tag: Tag, centre: f64, width: f64, support: Vec<f64>, half: Vec<f64>, inner: BoxStats },
    /// A heatmap cell at the categories' indices, its value placed 0 to 1 on the colour scale.
    Cell { x: usize, y: usize, place: f32, label: String },
}

impl Mark {
    /// The mark with finite numbers only, or none: a line's, an area's or a violin's points
    /// with a `NaN` or an infinity are left out (the rest still drawn, none left: no mark),
    /// any other mark with one is left out whole. A cell keeps a `NaN` value: it is drawn in
    /// the invalid colour.
    fn finite(self) -> Option<Mark> {
        let kept = match self {
            Mark::Path { tag, points, steps } => {
                Mark::Path { tag, points: points.into_iter().filter(|at| all_finite(at)).collect(), steps }
            }
            Mark::Area { tag, x, low, high } => {
                let rows = x.into_iter().zip(low).zip(high).filter(|((x, low), high)| all_finite(&[*x, *low, *high]));
                let ((x, low), high) = rows.unzip();
                Mark::Area { tag, x, low, high }
            }
            Mark::Violin { tag, centre, width, support, half, inner } => {
                let rows = support.into_iter().zip(half).filter(|(at, half)| all_finite(&[*at, *half]));
                let (support, half) = rows.unzip();
                Mark::Violin { tag, centre, width, support, half, inner }
            }
            mark => mark,
        };
        kept.is_finite().then_some(kept)
    }

    /// Whether every number it is drawn from is finite (a line, an area or a violin already
    /// pruned: whether any point is left).
    fn is_finite(&self) -> bool {
        match self {
            Mark::Point { at, size, .. } => all_finite(at) && size.is_finite(),
            Mark::Path { points, .. } => !points.is_empty(),
            Mark::Area { x, .. } => !x.is_empty(),
            Mark::Bar { span, base, tip, .. } => span.is_finite() && all_finite(&[*base, *tip]),
            Mark::ErrorBar { x, low, high, .. } => all_finite(&[*x, *low, *high]),
            Mark::Box { centre, width, stats, .. } => all_finite(&[*centre, *width]) && stats.is_finite(),
            Mark::Violin { centre, width, support, inner, .. } => {
                all_finite(&[*centre, *width]) && !support.is_empty() && inner.is_finite()
            }
            Mark::Cell { .. } => true,
        }
    }

    /// The series it belongs to; `None` for marks of every series (cells).
    pub fn tag(&self) -> Option<Tag> {
        match self {
            Mark::Point { tag, .. }
            | Mark::Path { tag, .. }
            | Mark::Area { tag, .. }
            | Mark::Bar { tag, .. }
            | Mark::ErrorBar { tag, .. }
            | Mark::Box { tag, .. }
            | Mark::Violin { tag, .. } => Some(*tag),
            Mark::Cell { .. } => None,
        }
    }
}

/// Where the pointer finds values: on marks one by one (points, bars, boxes, cells), or along
/// x with a crosshair over lines.
#[derive(Clone, Debug, Default)]
pub(crate) enum Hover {
    #[default]
    None,
    Items(Vec<Hit>),
    Crosshair(Vec<Track>),
}

/// A mark's hover target and what its tooltip says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    /// The series it belongs to (hidden with it); `None` for every series'.
    pub tag: Option<Tag>,
    pub area: HitArea,
    pub tip: Tip,
}

/// Where a hover target is, in the data's units; it is grown on screen to the look's least
/// target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HitArea {
    /// Around a point; the mark's diameter in points.
    Point(At, f32),
    /// A bar's or box's span from `low` to `high`.
    Span { span: Span, low: f64, high: f64 },
    /// A heatmap cell.
    Cell(usize, usize),
}

/// A tooltip: a title and rows of value and label, the value leading.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tip {
    pub title: String,
    pub rows: Vec<TipRow>,
}

/// A tooltip row: its series' key (if any), the value, what it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TipRow {
    pub key: Option<Tag>,
    pub value: String,
    pub label: String,
}

impl TipRow {
    /// A row without a key.
    pub fn plain(value: String, label: impl Into<String>) -> TipRow {
        TipRow { key: None, value, label: label.into() }
    }
}

/// A line the crosshair reads: its series and its points, ascending in x.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Track {
    pub tag: Tag,
    pub points: Vec<At>,
}

/// The rows a chart's table view lists: titles, and each row's series (hidden with it).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Table {
    pub titles: Vec<String>,
    pub rows: Vec<(Option<Tag>, Vec<String>)>,
}

/// A heatmap's colour scale: the values at its ends, whether it diverges from a midpoint, and
/// the colour map it takes instead of the look's ramps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColourScale {
    pub low: f64,
    pub high: f64,
    pub diverging: bool,
    pub map: Option<trellis_colormap::Shading>,
}

/// How a legend entry keys its series, mirroring the mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    /// A swatch: bars, areas. Under high contrast it carries the series' marker, as its bars
    /// do.
    Swatch,
    /// A swatch for marks drawn round their edge: a layered histogram's steps, boxes, violins.
    /// Under high contrast it is edged in the series' dash, as its marks are.
    Outline,
    /// A short stroke: lines.
    Stroke,
    /// A marker: points.
    Marker,
}
