//! A chart's axes: the room their labels take round the plot, the plot's ground, recessive
//! gridlines and baselines, tick marks and labels (C1's nice ticks; categories cut to their
//! band's width), the axes' titles and a heatmap's colour bar. Text is in the secondary text
//! colour, never a series colour.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use trellis_egui::look::chart::{
    CHART_COLOUR_BAR, CHART_COLOUR_BAR_STEPS, CHART_GRID_WIDTH, CHART_LABEL_SHARE, CHART_TICK, CHART_TICK_SPACING_X,
    CHART_TICK_SPACING_Y,
};
use trellis_egui::look::{Ink, LABEL_SIZE, SMALL_SIZE, SPACE_M, SPACE_S, SPACE_XS};
use trellis_egui::text::elided_galley;

use crate::paint::{Inks, gradient};
use crate::scene::{Axis, ColourScale, Scene};
use crate::ticks::{TickFormat, Ticks, ticks_within};
use crate::view::{AxisView, ChartState, Range, Scale, Transform};

/// A chart's axes laid out in its rectangle.
pub(crate) struct Axes {
    pub transform: Transform,
    x: AxisView,
    y: AxisView,
    /// The colour bar, when there is one.
    bar: Option<ColourBar>,
    /// The whole chart's rectangle, the axes' labels and titles in it.
    outer: Rect,
}

fn tick_font() -> FontId {
    FontId::proportional(LABEL_SIZE)
}

fn title_font() -> FontId {
    FontId::proportional(SMALL_SIZE)
}

/// A heatmap's colour bar laid out: its rectangle, its scale, and its ticks (worked out once,
/// for the room their labels take and for painting them).
struct ColourBar {
    rect: Rect,
    scale: ColourScale,
    ticks: Ticks,
}

/// How many ticks fit `length` points at `spacing` each.
fn target(length: f32, spacing: f32) -> usize {
    (length / spacing).round().max(2.0) as usize
}

/// How far from a baseline a gridline still counts as on it: the baseline is drawn over it.
const ON_BASELINE: f32 = 0.5;

/// Whether a gridline `distance` points inside its axis's baseline would be drawn beside it:
/// closer than a tick's length but not on it, so the plot would show two lines where there is
/// one axis (a following window's first tick lies just inside its left edge).
fn beside_baseline(distance: f32) -> bool {
    distance > ON_BASELINE && distance < CHART_TICK
}

/// The labels of `ticks`, as written.
fn tick_labels(ticks: &Ticks) -> impl Iterator<Item = String> + '_ {
    let format = TickFormat::for_ticks(ticks, true);
    ticks.values.iter().map(move |value| format.format(*value))
}

/// The labels of an axis's ticks, as written.
fn labels(view: &AxisView, axis: &Axis) -> Vec<(f64, String)> {
    match (&view.ticks, axis) {
        (Some(ticks), _) => ticks.values.iter().copied().zip(tick_labels(ticks)).collect(),
        (None, Axis::Categorical(levels)) => {
            levels.iter().enumerate().map(|(i, level)| (i as f64, level.clone())).collect()
        }
        (None, Axis::Continuous { .. }) => Vec::new(),
    }
}

/// What the axes show: the window zoomed or panned to; else, following, the newest span of x
/// and y fitted to it (nice ticks round its extent); else all the data. The x window, the y
/// axis and its window.
fn windows(scene: &Scene, state: &ChartState) -> (Option<Range>, Axis, Option<Range>) {
    match (state.window, scene.follow, &scene.y) {
        (Some((x, y)), _, _) => (Some(x), scene.y.clone(), Some(y)),
        (None, Some((x, (low, high))), Axis::Continuous { .. }) => (Some(x), Axis::Continuous { low, high }, None),
        (None, follow, _) => (follow.map(|(x, _)| x), scene.y.clone(), None),
    }
}

/// The widest of `texts` in `font`.
fn widest(ui: &Ui, texts: impl Iterator<Item = String>, font: &FontId) -> f32 {
    texts.map(|text| ui.painter().layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER).size().x).fold(0.0, f32::max)
}

impl Axes {
    /// The axes of `scene` in `rect`, through `state`'s window when zoomed.
    pub fn layout(ui: &Ui, rect: Rect, scene: &Scene, state: &ChartState) -> Axes {
        let line = ui.ctx().fonts_mut(|fonts| fonts.row_height(&tick_font()));
        let title = ui.ctx().fonts_mut(|fonts| fonts.row_height(&title_font()));
        let bottom = CHART_TICK + SPACE_XS + line + SPACE_XS + title;
        let (x_window, y_axis, y_window) = windows(scene, state);
        let y = AxisView::of(&y_axis, y_window, target(rect.height() - bottom, CHART_TICK_SPACING_Y));
        let y_texts = labels(&y, &scene.y).into_iter().map(|(_, text)| text);
        let y_width = widest(ui, y_texts, &tick_font()).min(rect.width() * CHART_LABEL_SHARE);
        let left = title + SPACE_XS + y_width + CHART_TICK + SPACE_XS;
        let plot_height = rect.height() - SPACE_XS - bottom;
        let bar_ticks = scene
            .scale
            .map(|scale| (scale, ticks_within(scale.low, scale.high, target(plot_height, CHART_TICK_SPACING_Y))));
        let bar_room = bar_ticks.as_ref().map_or(0.0, |(_, ticks)| {
            SPACE_M + CHART_COLOUR_BAR + CHART_TICK + SPACE_XS + widest(ui, tick_labels(ticks), &tick_font())
        });
        let plot = Rect::from_min_max(
            Pos2::new(rect.left() + left, rect.top() + SPACE_XS),
            Pos2::new(rect.right() - SPACE_S - bar_room, rect.bottom() - bottom),
        );
        let plot = if plot.is_positive() { plot } else { Rect::from_min_size(rect.min, Vec2::splat(1.0)) };
        let x = AxisView::of(&scene.x, x_window, target(plot.width(), CHART_TICK_SPACING_X));
        // A categorical y axis puts its first level at the top.
        let (y_from, y_to) = match scene.y {
            Axis::Categorical(_) => (plot.top(), plot.bottom()),
            Axis::Continuous { .. } => (plot.bottom(), plot.top()),
        };
        let transform = Transform {
            x: Scale { low: x.range.0, high: x.range.1, from: plot.left(), to: plot.right() },
            y: Scale { low: y.range.0, high: y.range.1, from: y_from, to: y_to },
            plot,
        };
        let bar = bar_ticks.map(|(scale, ticks)| ColourBar {
            rect: Rect::from_min_size(
                Pos2::new(plot.right() + SPACE_M, plot.top()),
                Vec2::new(CHART_COLOUR_BAR, plot.height()),
            ),
            scale,
            ticks,
        });
        Axes { transform, x, y, bar, outer: rect }
    }

    /// The plot's ground and grid, under the marks; no gridline beside a baseline
    /// (see `beside_baseline`).
    pub fn paint_ground(&self, painter: &Painter, scene: &Scene, ink: &Inks) {
        let plot = self.transform.plot;
        painter.rect_filled(plot, 0, ink.colours.plot);
        let grid = Stroke::new(CHART_GRID_WIDTH, ink.colours.grid);
        if scene.y.is_continuous() {
            for (value, _) in labels(&self.y, &scene.y) {
                let y = self.transform.y.place(value);
                if !beside_baseline(plot.bottom() - y) {
                    painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], grid);
                }
            }
        }
        if scene.x.is_continuous() {
            for (value, _) in labels(&self.x, &scene.x) {
                let x = self.transform.x.place(value);
                if !beside_baseline(x - plot.left()) {
                    painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], grid);
                }
            }
        }
    }

    /// The baselines, ticks, labels, titles and colour bar, over the marks.
    pub fn paint_frame(&self, ui: &Ui, painter: &Painter, scene: &Scene, ink: &Inks) {
        let plot = self.transform.plot;
        let axis = Stroke::new(CHART_GRID_WIDTH, ink.colours.axis);
        painter.line_segment([plot.left_bottom(), plot.right_bottom()], axis);
        painter.line_segment([plot.left_top(), plot.left_bottom()], axis);
        self.x_labels(ui, painter, scene, ink, axis);
        self.y_labels(painter, scene, ink, axis);
        let title = title_font();
        let x_title = elided_galley(painter, &scene.x_title, plot.width(), title.clone(), Ink::Muted);
        let below = Pos2::new(plot.center().x - x_title.size().x / 2.0, self.outer.bottom() - x_title.size().y);
        painter.galley(below, x_title, ink.text_muted);
        let galley = elided_galley(painter, &scene.y_title, plot.height(), title, Ink::Muted);
        let at = Pos2::new(self.outer.left(), plot.center().y + galley.size().x / 2.0);
        painter.add(egui::epaint::TextShape::new(at, galley, ink.text_muted).with_angle(-std::f32::consts::FRAC_PI_2));
        if let Some(bar) = &self.bar {
            bar.paint(painter, ink, axis);
        }
    }

    fn x_labels(&self, ui: &Ui, painter: &Painter, scene: &Scene, ink: &Inks, axis: Stroke) {
        let plot = self.transform.plot;
        let band = match &scene.x {
            Axis::Categorical(_) => self.transform.x.points_per_unit() - SPACE_XS,
            Axis::Continuous { .. } => f32::INFINITY,
        };
        for (value, text) in labels(&self.x, &scene.x) {
            let x = self.transform.x.place(value);
            if !(plot.left() - 0.5..=plot.right() + 0.5).contains(&x) {
                continue;
            }
            painter.line_segment([Pos2::new(x, plot.bottom()), Pos2::new(x, plot.bottom() + CHART_TICK)], axis);
            let galley = elided_galley(ui.painter(), &text, band, tick_font(), Ink::Muted);
            // Kept inside the chart: the last label of a numeric axis would hang past its edge.
            let left = (x - galley.size().x / 2.0).min(self.outer.right() - galley.size().x).max(self.outer.left());
            let at = Pos2::new(left, plot.bottom() + CHART_TICK + SPACE_XS);
            painter.galley(at, galley, ink.text_muted);
        }
    }

    fn y_labels(&self, painter: &Painter, scene: &Scene, ink: &Inks, axis: Stroke) {
        let plot = self.transform.plot;
        let title = painter.ctx().fonts_mut(|fonts| fonts.row_height(&title_font()));
        let room = plot.left() - self.outer.left() - title - SPACE_XS - CHART_TICK - SPACE_XS;
        for (value, text) in labels(&self.y, &scene.y) {
            let y = self.transform.y.place(value);
            if !(plot.top() - 0.5..=plot.bottom() + 0.5).contains(&y) {
                continue;
            }
            painter.line_segment([Pos2::new(plot.left() - CHART_TICK, y), Pos2::new(plot.left(), y)], axis);
            let galley = elided_galley(painter, &text, room, tick_font(), Ink::Muted);
            let at = Pos2::new(plot.left() - CHART_TICK - SPACE_XS - galley.size().x, y - galley.size().y / 2.0);
            painter.galley(at, galley, ink.text_muted);
        }
    }
}

impl ColourBar {
    /// The bar: its scale from low (bottom) to high (top), with its ticks.
    fn paint(&self, painter: &Painter, ink: &Inks, axis: Stroke) {
        let rect = self.rect;
        // Each band takes the scale's colour at its middle.
        let colours: Vec<Color32> = (0..CHART_COLOUR_BAR_STEPS)
            .map(|index| ink.scale_colour((f32::from(index) + 0.5) / f32::from(CHART_COLOUR_BAR_STEPS), self.scale))
            .collect();
        gradient(painter, rect, egui::Direction::BottomUp, &colours);
        let along = Scale { low: self.scale.low, high: self.scale.high, from: rect.bottom(), to: rect.top() };
        let mut shapes = Vec::new();
        for (value, text) in self.ticks.values.iter().zip(tick_labels(&self.ticks)) {
            let y = along.place(*value);
            shapes
                .push(Shape::line_segment([Pos2::new(rect.right(), y), Pos2::new(rect.right() + CHART_TICK, y)], axis));
            let at = Pos2::new(rect.right() + CHART_TICK + SPACE_XS, y);
            painter.text(at, Align2::LEFT_CENTER, text, tick_font(), ink.text_muted);
        }
        painter.extend(shapes);
    }
}
