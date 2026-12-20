//! What a chart is asked to show: its [`Kind`], the columns mapped to its channels (x, y and
//! seaborn's three semantics, hue, size and style) and its options, built up with [`Chart`]
//! and drawn with [`Chart::show`]. A chart that cannot be drawn says why in its place
//! ([`ChartError`]), it never panics.

use std::fmt;
use std::hash::{Hash, Hasher};

use crate::frame::{ColumnKind, Frame, FrameError};
use crate::stats::StatError;
use crate::stats::ecdf::EcdfStat;
use crate::stats::estimate::ErrorBar;
use crate::stats::hist::{Bins, HistStat};
use trellis_colormap::{Colormap, Shading};

/// The kinds of chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Points at x and y.
    Scatter,
    /// Lines through x and y; where an x has several values, their estimate and its band.
    Line,
    /// The counts of x's values in bins.
    Hist,
    /// The kernel density of x.
    Kde,
    /// The empirical cumulative distribution of x.
    Ecdf,
    /// The estimate of y in each category of x, with its error bar.
    Bar,
    /// How many rows each category of x has.
    Count,
    /// The box summary of y in each category of x.
    Box,
    /// The density of y in each category of x, mirrored, with its inner box.
    Violin,
    /// A value in each pair of categories of x and y, as colour.
    Heatmap,
    /// Points at x and y with their least-squares line and its band.
    Reg,
}

impl Kind {
    /// Every kind, in the order the gallery shows them.
    pub const ALL: [Kind; 11] = [
        Kind::Scatter,
        Kind::Line,
        Kind::Hist,
        Kind::Kde,
        Kind::Ecdf,
        Kind::Bar,
        Kind::Count,
        Kind::Box,
        Kind::Violin,
        Kind::Heatmap,
        Kind::Reg,
    ];

    /// What each channel must be, or that the kind does not take it.
    pub(crate) fn takes(self, mapping: Mapping) -> Need {
        use Mapping::*;
        use Need::*;
        match (self, mapping) {
            (Kind::Heatmap, Hue) => Refused,
            (_, Hue) => Optional(ColumnKind::Categorical),
            (Kind::Scatter, Size) => OptionalAny,
            (Kind::Scatter | Kind::Line, Style) => Optional(ColumnKind::Categorical),
            (_, Size | Style) => Refused,
            (Kind::Heatmap, X | Y) => Required(ColumnKind::Categorical),
            (Kind::Heatmap, Value) => Required(ColumnKind::Numeric),
            (_, Value) => Refused,
            (Kind::Bar | Kind::Box | Kind::Violin | Kind::Count, X) => Required(ColumnKind::Categorical),
            (Kind::Bar | Kind::Box | Kind::Violin, Y) => Required(ColumnKind::Numeric),
            (Kind::Hist | Kind::Kde | Kind::Ecdf | Kind::Count, Y) => Refused,
            (_, X | Y) => Required(ColumnKind::Numeric),
        }
    }

    /// The translation key of its name.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Scatter => "trellis-chart-scatter",
            Kind::Line => "trellis-chart-line",
            Kind::Hist => "trellis-chart-hist",
            Kind::Kde => "trellis-chart-kde",
            Kind::Ecdf => "trellis-chart-ecdf",
            Kind::Bar => "trellis-chart-bar",
            Kind::Count => "trellis-chart-count",
            Kind::Box => "trellis-chart-box",
            Kind::Violin => "trellis-chart-violin",
            Kind::Heatmap => "trellis-chart-heatmap",
            Kind::Reg => "trellis-chart-reg",
        }
    }
}

/// A chart's channels: what a column can be mapped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mapping {
    /// The horizontal position.
    X,
    /// The vertical position.
    Y,
    /// Which series: its colour.
    Hue,
    /// A point's size.
    Size,
    /// A series' marker and dash.
    Style,
    /// A heatmap cell's value.
    Value,
}

impl Mapping {
    /// Every channel.
    pub const ALL: [Mapping; 6] = [Mapping::X, Mapping::Y, Mapping::Hue, Mapping::Size, Mapping::Style, Mapping::Value];

    /// Its name as the builder calls it.
    pub fn name(self) -> &'static str {
        match self {
            Mapping::X => "x",
            Mapping::Y => "y",
            Mapping::Hue => "hue",
            Mapping::Size => "size",
            Mapping::Style => "style",
            Mapping::Value => "value",
        }
    }
}

/// What a kind needs of a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// A column of this kind, always.
    Required(ColumnKind),
    /// A column of this kind, if mapped.
    Optional(ColumnKind),
    /// A column of either kind, if mapped.
    OptionalAny,
    /// Never.
    Refused,
}

/// Why a chart cannot be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartError {
    /// A mapped column is missing or of the wrong kind.
    Frame(FrameError),
    /// The chart needs this channel mapped.
    Missing(Mapping),
    /// The chart does not take this channel.
    Unsupported(Mapping),
    /// No row has values to draw (empty, or all missing).
    NoData,
    /// What the chart computes could not be computed for any series.
    Stat(StatError),
}

impl fmt::Display for ChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChartError::Frame(error) => error.fmt(f),
            ChartError::Missing(mapping) => write!(f, "the {} mapping is required", mapping.name()),
            ChartError::Unsupported(mapping) => write!(f, "this chart takes no {} mapping", mapping.name()),
            ChartError::NoData => write!(f, "no values to draw"),
            ChartError::Stat(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ChartError {}

impl From<FrameError> for ChartError {
    fn from(error: FrameError) -> ChartError {
        ChartError::Frame(error)
    }
}

impl From<StatError> for ChartError {
    fn from(error: StatError) -> ChartError {
        ChartError::Stat(error)
    }
}

/// How a chart computes and shows what it draws; each kind reads the options it uses. Every
/// option has a [`Chart`] method of the same name; [`Chart::options`] sets them all at once,
/// from [`Options::default`] with fields changed:
///
/// ```
/// let mut options = trellis_chart::Options::default();
/// options.annotate = true;
/// options.centre = Some(0.0);
/// # let _ = options;
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Options {
    /// A histogram's bins.
    pub bins: Bins,
    /// What a histogram's heights say.
    pub hist_stat: HistStat,
    /// What an ECDF's heights say.
    pub ecdf_stat: EcdfStat,
    /// Whether an ECDF counts the values above each point instead.
    pub complementary: bool,
    /// The error bar of a line's band and a bar's estimate.
    pub errorbar: ErrorBar,
    /// A density curve's or a violin's bandwidth as a multiple of Scott's (positive).
    pub bw_adjust: f64,
    /// Whether a heatmap writes each cell's value in it (where it fits).
    pub annotate: bool,
    /// A heatmap's midpoint: its colours diverge from it, instead of running low to high.
    pub centre: Option<f64>,
    /// A regression band's coverage, in percent (strictly between 0 and 100).
    pub level: f64,
    /// The colour map a heatmap takes instead of the look's ramps; `None`: the look's.
    pub colormap: Option<Colormap>,
    /// Whether a heatmap's colour map runs from its high end to its low end (grayscale when no
    /// map is chosen).
    pub reverse_colormap: bool,
    /// The span of x a following chart shows, the newest data's; `None`: not following (nor
    /// when the span is not finite and positive).
    pub follow_x: Option<f64>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            bins: Bins::Auto,
            hist_stat: HistStat::Count,
            ecdf_stat: EcdfStat::Proportion,
            complementary: false,
            errorbar: ErrorBar::CI95,
            bw_adjust: 1.0,
            annotate: false,
            centre: None,
            level: 95.0,
            colormap: None,
            reverse_colormap: false,
            follow_x: None,
        }
    }
}

impl Hash for Options {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self.bins {
            Bins::Auto => 0u8.hash(state),
            Bins::Count(count) => (1u8, count).hash(state),
            Bins::Width(width) => (2u8, width.to_bits()).hash(state),
        }
        (self.hist_stat, self.ecdf_stat, self.complementary, self.annotate).hash(state);
        match self.errorbar {
            ErrorBar::None => 0u8.hash(state),
            ErrorBar::Ci { level, n_boot, seed } => (1u8, level.to_bits(), n_boot, seed).hash(state),
            ErrorBar::Sd { scale } => (2u8, scale.to_bits()).hash(state),
        }
        (self.bw_adjust.to_bits(), self.centre.map(f64::to_bits), self.level.to_bits()).hash(state);
        (self.colormap, self.reverse_colormap, self.follow_x.map(f64::to_bits)).hash(state);
    }
}

impl Options {
    /// How a heatmap shades its cells: the chosen map, reversed or not (grayscale reversed when
    /// only reversed); `None`: the look's ramps.
    pub(crate) fn shading(&self) -> Option<Shading> {
        match (self.colormap, self.reverse_colormap) {
            (Some(colormap), reverse) => Some(Shading::new(colormap).reversed(reverse)),
            (None, true) => Some(Shading::default().reversed(true)),
            (None, false) => None,
        }
    }

    /// The span of x a following chart shows, when it follows.
    pub(crate) fn follow_span(&self) -> Option<f64> {
        self.follow_x.filter(|span| span.is_finite() && *span > 0.0)
    }

    /// The options a chart of `kind` reads checked against their ranges: a fit's band coverage
    /// strictly between 0 and 100, a density's or a violin's bandwidth adjustment finite and
    /// positive. The one table of which kind reads which checked option.
    pub(crate) fn check(&self, kind: Kind) -> Result<(), StatError> {
        let level = self.level > 0.0 && self.level < 100.0;
        let bw_adjust = self.bw_adjust.is_finite() && self.bw_adjust > 0.0;
        match kind {
            Kind::Reg if !level => Err(StatError::InvalidParameter("level")),
            Kind::Kde | Kind::Violin if !bw_adjust => Err(StatError::InvalidParameter("bw_adjust")),
            _ => Ok(()),
        }
    }
}

/// A chart's kind, the columns mapped to its channels and its options: all a chart's picture
/// is computed from, the frame's columns aside.
#[derive(Clone, Debug, PartialEq, Hash)]
pub(crate) struct Spec {
    pub kind: Kind,
    pub mapped: [Option<String>; 6],
    pub options: Options,
}

impl Spec {
    /// Whether what it computes is costly enough to compute at a slower pace while its data
    /// keeps changing: a bootstrap interval (lines and bars), kernel densities (densities and
    /// violins).
    pub fn is_costly(&self) -> bool {
        match self.kind {
            Kind::Kde | Kind::Violin => true,
            Kind::Line | Kind::Bar => matches!(self.options.errorbar, ErrorBar::Ci { .. }),
            _ => false,
        }
    }

    /// The column mapped to `mapping`.
    pub fn column(&self, mapping: Mapping) -> Option<&str> {
        self.mapped[mapping as usize].as_deref()
    }

    /// Every mapping checked against the kind and the frame: required ones given, refused ones
    /// not, each column there and of the kind needed; then the options the kind reads
    /// ([`Options::check`]).
    pub fn check(&self, frame: &Frame) -> Result<(), ChartError> {
        for mapping in Mapping::ALL {
            let column = self.column(mapping);
            let kind = match (self.kind.takes(mapping), column) {
                (Need::Required(_), None) => return Err(ChartError::Missing(mapping)),
                (Need::Refused, Some(_)) => return Err(ChartError::Unsupported(mapping)),
                (Need::Required(kind) | Need::Optional(kind), Some(_)) => Some(kind),
                _ => None,
            };
            if let Some(name) = column {
                let found = frame.column(name)?.kind();
                if let Some(expected) = kind.filter(|expected| *expected != found) {
                    return Err(FrameError::WrongKind { column: name.to_owned(), expected }.into());
                }
            }
        }
        Ok(self.options.check(self.kind)?)
    }
}

/// A chart being described: a kind over a frame, with columns mapped to its channels. Start one
/// with [`scatter`], [`line`](fn@line), [`hist`], [`kde`], [`ecdf`], [`bar`], [`count`], [`boxplot`],
/// [`violin`], [`heatmap`] or [`reg`], map columns, then [`show`](Chart::show) it:
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, frame: &trellis_chart::Frame) {
/// trellis_chart::scatter(frame).x("bill length").y("bill depth").hue("species").show(ui, "bills");
/// # }
/// ```
///
/// Series colours follow the hue column's levels in their order, so a level keeps its colour
/// when others are filtered out: give the column a fixed order
/// ([`Categorical::with_order`](crate::Categorical::with_order)) and a level absent from the rows
/// still holds its place. Past eight levels the eighth onwards fold into one "Other" series in
/// a grey: hues are never cycled or made up.
///
/// # Live data
///
/// A chart recomputes what it draws when its data changes, and tells by hashing the mapped
/// columns every frame; a program that changes its data many times a second, or has many
/// rows, passes a [`revision`](Chart::revision) instead (a number it changes with the data),
/// and the chart reads no data while the number stays. [`follow_x`](Chart::follow_x) shows only
/// the newest span of x, moving as rows come ([`Frame::push_row`], [`Frame::set_max_rows`]); a
/// zoom or a pan stops following and shows a "Back to live" button.
///
/// While the data keeps changing, the costly statistics (a line's or a bar's bootstrap
/// interval, densities, violins) are computed at most every [`STATS_INTERVAL`] seconds: in
/// between, lines and bars move with the new data and keep the intervals last computed (where
/// their x or slot is the same), and densities and violins keep their last shapes; once the
/// data has stood still [`STATS_SETTLE`] seconds the chart computes everything again, the same
/// as it would for data that never changed. All on the UI thread, at egui's time
/// (`InputState::time`), with a repaint asked for when the final result is due.
///
/// [`STATS_INTERVAL`]: crate::STATS_INTERVAL
/// [`STATS_SETTLE`]: crate::STATS_SETTLE
/// [`Frame::push_row`]: crate::Frame::push_row
/// [`Frame::set_max_rows`]: crate::Frame::set_max_rows
#[derive(Clone, Debug)]
pub struct Chart<'a> {
    pub(crate) frame: &'a Frame,
    pub(crate) spec: Spec,
    pub(crate) title: Option<String>,
    pub(crate) height: Option<f32>,
    pub(crate) revision: Option<u64>,
}

impl<'a> Chart<'a> {
    /// A chart of `kind` over `frame`, nothing mapped yet.
    pub fn new(kind: Kind, frame: &'a Frame) -> Chart<'a> {
        let spec = Spec { kind, mapped: Default::default(), options: Options::default() };
        Chart { frame, spec, title: None, height: None, revision: None }
    }

    /// Map the column `column` to `mapping`.
    pub fn map(mut self, mapping: Mapping, column: impl Into<String>) -> Chart<'a> {
        self.spec.mapped[mapping as usize] = Some(column.into());
        self
    }

    /// The column along x.
    pub fn x(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::X, column)
    }

    /// The column along y.
    pub fn y(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::Y, column)
    }

    /// The categorical column that splits the rows into series, each its colour.
    pub fn hue(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::Hue, column)
    }

    /// The column that sizes a scatter plot's points (numbers or categories).
    pub fn size(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::Size, column)
    }

    /// The categorical column that gives points their marker and lines their dash.
    pub fn style(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::Style, column)
    }

    /// The numeric column a heatmap's cells show (the mean where a pair has several rows).
    pub fn value(self, column: impl Into<String>) -> Chart<'a> {
        self.map(Mapping::Value, column)
    }

    /// The title over the chart; also its accessible name.
    pub fn title(mut self, title: impl Into<String>) -> Chart<'a> {
        self.title = Some(title.into());
        self
    }

    /// The height of the plot with its axes' labels ([`CHART_HEIGHT`] unless set): a negative
    /// height takes no room, a `NaN` or infinite one is the default.
    ///
    /// [`CHART_HEIGHT`]: trellis_egui::look::chart::CHART_HEIGHT
    pub fn height(mut self, height: f32) -> Chart<'a> {
        self.height = height.is_finite().then(|| height.max(0.0));
        self
    }

    /// Every option at once ([`Options`]).
    pub fn options(mut self, options: Options) -> Chart<'a> {
        self.spec.options = options;
        self
    }

    /// A histogram's bins.
    pub fn bins(mut self, bins: Bins) -> Chart<'a> {
        self.spec.options.bins = bins;
        self
    }

    /// What a histogram's heights say.
    pub fn hist_stat(mut self, hist_stat: HistStat) -> Chart<'a> {
        self.spec.options.hist_stat = hist_stat;
        self
    }

    /// What an ECDF's heights say.
    pub fn ecdf_stat(mut self, ecdf_stat: EcdfStat) -> Chart<'a> {
        self.spec.options.ecdf_stat = ecdf_stat;
        self
    }

    /// Whether an ECDF counts the values above each point instead.
    pub fn complementary(mut self, complementary: bool) -> Chart<'a> {
        self.spec.options.complementary = complementary;
        self
    }

    /// The error bar of a line chart's band and a bar chart's estimates.
    pub fn errorbar(mut self, errorbar: ErrorBar) -> Chart<'a> {
        self.spec.options.errorbar = errorbar;
        self
    }

    /// A density curve's or a violin's bandwidth as a multiple of Scott's (1 unless set;
    /// positive, else the chart says why it is not drawn).
    pub fn bw_adjust(mut self, bw_adjust: f64) -> Chart<'a> {
        self.spec.options.bw_adjust = bw_adjust;
        self
    }

    /// Write each heatmap cell's value in it, where it fits.
    pub fn annotate(mut self, annotate: bool) -> Chart<'a> {
        self.spec.options.annotate = annotate;
        self
    }

    /// Colour a heatmap from `centre` outwards (the diverging colours; seaborn's `center`), not
    /// low to high.
    pub fn centre(mut self, centre: f64) -> Chart<'a> {
        self.spec.options.centre = Some(centre);
        self
    }

    /// A regression band's coverage, in percent (95 unless set; strictly between 0 and 100,
    /// else the chart says why it is not drawn).
    pub fn level(mut self, level: f64) -> Chart<'a> {
        self.spec.options.level = level;
        self
    }

    /// Colour a heatmap's cells and colour bar with `colormap` instead of the look's sequential
    /// (or, with [`centre`](Chart::centre), diverging) ramp. The look's ramps follow the theme
    /// and suit ordered data; take a map for numeric images or to match another view of the
    /// same values (see [`trellis_colormap`] on which map suits what: rainbows such as turbo
    /// and jet are not for ordinary charts). Other kinds ignore it.
    pub fn colormap(mut self, colormap: Colormap) -> Chart<'a> {
        self.spec.options.colormap = Some(colormap);
        self
    }

    /// Run the heatmap's colour map ([`colormap`](Chart::colormap), grayscale when none was
    /// chosen) from its high end to its low end; `false` leaves the look's ramp when no map
    /// was chosen.
    pub fn reverse_colormap(mut self, reverse_colormap: bool) -> Chart<'a> {
        self.spec.options.reverse_colormap = reverse_colormap;
        self
    }

    /// The data's revision: a number the program changes whenever the frame's data does. While
    /// it (and the chart's spec) stays the same, the chart reuses what it computed without
    /// reading the data; without one it hashes the mapped columns every frame to tell.
    pub fn revision(mut self, revision: u64) -> Chart<'a> {
        self.revision = Some(revision);
        self
    }

    /// Show only the newest `span` of x (in x's units), up to the greatest x, moving as data
    /// comes; y fits the values in that span. A zoom or a pan stops following and shows a
    /// "Back to live" button over the plot, which (as does a double click) follows again. Only
    /// a numeric x follows; a span that is not finite and positive does nothing.
    pub fn follow_x(mut self, follow_x: f64) -> Chart<'a> {
        self.spec.options.follow_x = Some(follow_x);
        self
    }

    /// Whether the chart can be drawn: its mappings checked against its kind and the frame,
    /// and the options its kind reads against their ranges.
    pub fn check(&self) -> Result<(), ChartError> {
        self.spec.check(self.frame)
    }
}

/// A scatter plot: map x and y (numbers); hue, size and style optional.
pub fn scatter(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Scatter, frame)
}

/// A line chart: map x and y (numbers); hue and style optional. Where an x has several values
/// the line goes through their mean, with a band for its error bar.
pub fn line(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Line, frame)
}

/// A histogram: map x (numbers); hue optional (each series outlined over a wash, sharing bins).
pub fn hist(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Hist, frame)
}

/// A kernel density curve: map x (numbers); hue optional (each curve scaled by its share).
pub fn kde(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Kde, frame)
}

/// An empirical cumulative distribution: map x (numbers); hue optional.
pub fn ecdf(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Ecdf, frame)
}

/// A bar chart of estimates with error bars: map x (categories) and y (numbers); hue optional.
pub fn bar(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Bar, frame)
}

/// A count chart: map x (categories); hue optional.
pub fn count(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Count, frame)
}

/// A box plot: map x (categories) and y (numbers); hue optional.
pub fn boxplot(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Box, frame)
}

/// A violin plot: map x (categories) and y (numbers); hue optional.
pub fn violin(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Violin, frame)
}

/// A heatmap: map x and y (categories) and value (numbers).
pub fn heatmap(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Heatmap, frame)
}

/// A regression plot: map x and y (numbers); hue optional (a line per series).
pub fn reg(frame: &Frame) -> Chart<'_> {
    Chart::new(Kind::Reg, frame)
}
