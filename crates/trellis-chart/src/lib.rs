//! Statistical charts in the Trellis look, after seaborn's statistics and its declarative
//! mapping, written anew in Rust and drawn with egui's painter:
//!
//! ```no_run
//! # fn draw(ui: &mut egui::Ui, frame: &trellis_chart::Frame) {
//! use trellis_chart as chart;
//! chart::scatter(frame).x("bill length").y("bill depth").hue("species").show(ui, "bills");
//! chart::hist(frame).x("body mass").hue("species").title("Body mass").show(ui, "mass");
//! # }
//! ```
//!
//! - [`frame`]: columnar data, numbers (`NaN` for missing) and categories by column name;
//! - [`stats`]: histogram bins, kernel densities, empirical distributions, means with
//!   bootstrap or standard-deviation error bars, box and violin summaries, linear fits with
//!   their confidence band, each checked against numpy, scipy and seaborn;
//! - [`ticks`]: nice axis ticks, their numbers' format, categorical ticks;
//! - [`Chart`]: eleven kinds of chart ([`Kind`]) built from a frame, x and y and seaborn's
//!   hue, size and style semantics, each with a legend, hover tooltips, zoom and pan on its
//!   numeric axes, a table view of what it draws, and an AccessKit name and description;
//! - live data: rows pushed into a rolling [`Frame`] ([`Frame::push_row`],
//!   [`Frame::set_max_rows`]), a chart told of changes by a revision ([`Chart::revision`]),
//!   following the newest x ([`Chart::follow_x`]), its costly statistics kept to a slower
//!   pace while the data changes ([`STATS_INTERVAL`], [`STATS_SETTLE`]);
//! - numeric images: [`colormap`] (grayscale, viridis, inferno, turbo, jet, ironbow, hot, with
//!   under, over and invalid colours), [`scale`] (auto, percentile and manual display ranges,
//!   fixed-bin histograms), both pure functions of numbers, and the [`RangePicker`] that sets a
//!   range by eye over a histogram and the map's colour bar; a heatmap can take a colour map
//!   too ([`Chart::colormap`]).
//!
//! A chart has one y axis (there is no second-axis API: two scales on one plot invent
//! correlations). Its colours, marker shapes, dashes and sizes are the look's
//! ([`ChartColors`], from `trellis_egui::look::Palette::chart`, and the `CHART_*` sizes of
//! `trellis_egui::look::chart`): this crate never makes a colour or a size of its own.

mod axes;
pub mod colormap;
pub mod frame;
mod hover;
mod kinds;
mod legend;
mod pace;
mod paint;
mod range;
pub mod scale;
mod scene;
mod semantic;
mod show;
pub mod spec;
pub mod stats;
mod table;
pub mod ticks;
mod view;
mod words;

#[cfg(test)]
mod tests;

pub use colormap::{Colormap, Shading};
pub use frame::{Categorical, Column, ColumnKind, Frame, FrameError, Value};
pub use pace::{STATS_INTERVAL, STATS_SETTLE};
pub use range::{RangePicker, RangeResponse};
pub use spec::{
    Chart, ChartError, Kind, Mapping, Options, bar, boxplot, count, ecdf, heatmap, hist, kde, line, reg, scatter,
    violin,
};
pub use stats::StatError;
pub use ticks::{CategoryTick, TickFormat, Ticks, category_ticks, nice_ticks, ticks_for};
pub use trellis_egui::look::chart::{ChartColors, DASHES, MARKERS, MarkerShape};
