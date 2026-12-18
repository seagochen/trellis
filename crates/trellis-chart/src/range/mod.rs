//! A range picker: a display range set by eye over the values' histogram, for numeric images
//! shown through a colour map. The histogram ([`Histogram`]) is drawn log-scaled, so a few
//! hot pixels do not flatten the rest; the range is marked on it by two edges, the histogram
//! outside it faded; the colour map's bar runs under it from the low edge to the high edge,
//! its ends held past them; the range's two numbers are written under the bar.
//!
//! # Interaction
//!
//! - **Pointer**: dragging an edge moves that end (the window), dragging the band between the
//!   edges moves both (the level); from outside the range a drag takes the end on that side.
//!   A drag keeps the range inside the values (an edge stops at the end of the values and
//!   short of the other edge; a moved band stops there with its width kept). Hovering lights
//!   the part a drag would take and shows its cursor; a double click resets the range.
//! - **Keyboard** (once focused, by a click or Tab): Left and Right move the range (the
//!   level), with Shift they narrow and widen it about its middle (the window), each a
//!   hundredth of the values' span a press, a tenth with Ctrl (Cmd on macOS); Home resets.
//!   The arrows stay with the picker while it has focus; Tab moves on.
//!
//! The axis is the histogram's least to greatest value (a single value is given a unit around
//! it), kept still while a drag lasts. For AccessKit the picker is a slider named
//! "Display range" (or the label given), its value the range's two numbers, its description
//! the interaction above. Colours and sizes are the look's: the plot's opaque ground
//! (`ChartColors::plot`), muted text for the bars, the accent for the edges (the text's colour
//! while lit), the `CHART_RANGE_*` sizes.
//!
//! ```no_run
//! # fn draw(ui: &mut egui::Ui, values: &[f64], range: &mut (f64, f64)) {
//! use trellis_chart::scale::{Histogram, Range};
//! use trellis_chart::{Colormap, RangePicker};
//! let histogram = Histogram::of(values);
//! let reset = Range::default_percentile().resolve(values);
//! let picked = RangePicker::new(&histogram).colormap(Colormap::Viridis).reset_to(reset).show(ui, "depth", range);
//! if picked.committed {
//!     // Shade the picture again over `range`.
//! }
//! # }
//! ```

mod drag;
#[cfg(test)]
mod tests;

use egui::{Align2, Event, FontId, Key, Modifiers, Painter, Pos2, Rect, Response, Sense, Ui, pos2, vec2};
use trellis_egui::look::chart::{
    CHART_COLOR_BAR, CHART_GAP, CHART_LINE, CHART_RANGE_EDGE_ACTIVE, CHART_RANGE_FADE, CHART_RANGE_GRAB,
    CHART_RANGE_HANDLE, CHART_RANGE_HISTOGRAM, CHART_RANGE_MIN_WIDTH, data_colour,
};
use trellis_egui::look::{self, LABEL_SIZE, Palette, RADIUS_SMALL, SPACE_XS};

use self::drag::{Grab, Held, axis_of, dragged, grab_at, widened};
use crate::colormap::{Colormap, Shading};
use crate::scale::Histogram;
use crate::words::{number, word, word_with};

/// A key's step, of the axis' span; with Ctrl (Cmd) the larger one.
const KEY_STEP: f64 = 0.01;
const KEY_STEP_LARGE: f64 = 0.1;
/// The colour bar's steps between the edges.
const BAR_STEPS: usize = 64;

/// A range picker over a histogram; [`show`](RangePicker::show) it with the range it sets.
#[derive(Clone, Debug)]
#[must_use = "a range picker does nothing until shown"]
pub struct RangePicker<'a> {
    histogram: &'a Histogram,
    colormap: Colormap,
    reverse: bool,
    reset: Option<(f64, f64)>,
    label: Option<String>,
}

/// What a range picker did this frame.
#[derive(Clone, Debug)]
pub struct RangeResponse {
    /// The picker's response (focus, hover, its rectangle).
    pub response: Response,
    /// Whether the range is different from what it was at the start of the frame: while a
    /// drag lasts, every frame it moves.
    pub changed: bool,
    /// Whether a change is finished: a drag let go, a key pressed, a reset. A program that
    /// shades a large picture again may wait for this instead of following every
    /// [`changed`](RangeResponse::changed) frame.
    pub committed: bool,
    /// Whether the range was reset (a double click, or Home).
    pub reset: bool,
}

impl<'a> RangePicker<'a> {
    /// A picker over `histogram` (its bins drawn, its least to greatest value the axis), in
    /// grayscale, reset to the histogram's whole span.
    pub fn new(histogram: &'a Histogram) -> RangePicker<'a> {
        RangePicker { histogram, colormap: Colormap::Grayscale, reverse: false, reset: None, label: None }
    }

    /// The colour map its bar shows.
    pub fn colormap(mut self, colormap: Colormap) -> RangePicker<'a> {
        self.colormap = colormap;
        self
    }

    /// The bar's map run from its high end to its low end.
    pub fn reverse(mut self, reverse: bool) -> RangePicker<'a> {
        self.reverse = reverse;
        self
    }

    /// The map and direction of `shading` (its under, over and invalid colours do not show).
    pub fn shading(self, shading: &Shading) -> RangePicker<'a> {
        self.colormap(shading.colormap).reverse(shading.reverse)
    }

    /// The range a double click or Home sets (by default the histogram's whole span), such as
    /// [`Range::default_percentile`](crate::scale::Range::default_percentile) resolved over the
    /// values, which outliers do not stretch.
    pub fn reset_to(mut self, range: (f64, f64)) -> RangePicker<'a> {
        self.reset = Some(range);
        self
    }

    /// Its name for assistive technology (by default "Display range").
    pub fn label(mut self, label: impl Into<String>) -> RangePicker<'a> {
        self.label = Some(label.into());
        self
    }

    /// Draw the picker across `ui`'s width with `range`, which it changes as the pointer or the
    /// keys move it; a drag in progress is kept under `id_salt` (unique among the pickers of
    /// `ui`). With no value in the histogram it says so and changes nothing.
    pub fn show(self, ui: &mut Ui, id_salt: impl egui::AsIdSalt, range: &mut (f64, f64)) -> RangeResponse {
        let id = ui.make_persistent_id(id_salt);
        let palette = Palette::of(ui);
        let font = FontId::proportional(LABEL_SIZE);
        let label_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let height = CHART_RANGE_HISTOGRAM + CHART_GAP + CHART_COLOR_BAR + SPACE_XS + label_height;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(CHART_RANGE_MIN_WIDTH), height), Sense::hover());
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let before = *range;
        let name = self.label.clone().unwrap_or_else(|| word("trellis-chart-range"));
        if self.histogram.is_empty() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                word("trellis-chart-range-empty"),
                font,
                palette.text_muted,
            );
            describe(ui, &response, &name, None);
            return RangeResponse { response, changed: false, committed: false, reset: false };
        }
        let data = (self.histogram.min, self.histogram.max);
        let mut held: Option<Held> = ui.data(|data| data.get_temp(id));
        let axis = held.map_or_else(|| axis_of(data), |held| held.axis);
        let geometry = Geometry::new(rect, axis);
        let reset = self.reset.unwrap_or(data);
        let mut done = Done::default();
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        pointer(ui, &response, &geometry, range, &mut held, reset, &mut done);
        if response.has_focus() && held.is_none() {
            keys(ui, &response, axis, range, reset, &mut done);
        }
        ui.data_mut(|data| match held {
            Some(held) => {
                data.insert_temp(id, held);
            }
            None => data.remove::<Held>(id),
        });
        let edges = geometry.edges(*range);
        let active = match held {
            Some(held) => Some(held.grab),
            None => response.hover_pos().map(|pointer| grab_at(pointer.x, edges, CHART_RANGE_GRAB)),
        };
        if let Some(grab) = active.filter(|_| ui.is_enabled()) {
            ui.ctx().set_cursor_icon(grab.cursor(held.is_some()));
        }
        let painter = ui.painter_at(rect);
        let ramp = Ramp { colormap: self.colormap, reverse: self.reverse };
        paint(&painter, &geometry, self.histogram, (edges, active), ramp, &palette);
        paint_numbers(&painter, rect, *range, font, &palette);
        if response.has_focus() && !palette.is_high_contrast() {
            look::paint_focus_ring(&painter, rect, &palette);
        }
        describe(ui, &response, &name, Some(*range));
        let response = match response.hover_pos().filter(|_| held.is_none()) {
            Some(pointer) => {
                let tip = format!("{}\n{}", number(geometry.value_of(pointer.x)), word("trellis-chart-range-hint"));
                response.on_hover_text(tip)
            }
            None => response,
        };
        RangeResponse { response, changed: *range != before, committed: done.committed, reset: done.reset }
    }
}

/// What a frame's input finished.
#[derive(Clone, Copy, Debug, Default)]
struct Done {
    committed: bool,
    reset: bool,
}

/// The colour map the bar shows.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    colormap: Colormap,
    reverse: bool,
}

/// Where the picker's parts are: the histogram's rectangle and the axis along it.
#[derive(Clone, Copy, Debug)]
struct Geometry {
    whole: Rect,
    bars: Rect,
    axis: (f64, f64),
}

impl Geometry {
    fn new(whole: Rect, axis: (f64, f64)) -> Geometry {
        let bars = Rect::from_min_size(whole.min, vec2(whole.width(), CHART_RANGE_HISTOGRAM));
        Geometry { whole, bars, axis }
    }

    /// The x of `value` (past the rectangle for a value past the axis).
    fn x_of(&self, value: f64) -> f32 {
        let span = self.axis.1 - self.axis.0;
        self.bars.left() + (((value - self.axis.0) / span) as f32) * self.bars.width()
    }

    /// The value at `x`.
    fn value_of(&self, x: f32) -> f64 {
        self.axis.0 + f64::from((x - self.bars.left()) / self.bars.width()) * (self.axis.1 - self.axis.0)
    }

    /// The edges of `range` on the screen, an edge past the values drawn (and taken) at the
    /// end of the axis.
    fn edges(&self, (low, high): (f64, f64)) -> (f32, f32) {
        let on_axis = |value: f64| self.x_of(value).max(self.bars.left()).min(self.bars.right());
        (on_axis(low), on_axis(high))
    }

    /// The colour bar's rectangle, under the histogram.
    fn bar(&self) -> Rect {
        let top = self.bars.bottom() + CHART_GAP;
        Rect::from_x_y_ranges(self.whole.x_range(), top..=top + CHART_COLOR_BAR)
    }
}

/// The pointer's part: a double click resets, a drag takes the part under where it began and
/// moves it, a drag let go commits.
fn pointer(
    ui: &Ui,
    response: &Response,
    geometry: &Geometry,
    range: &mut (f64, f64),
    held: &mut Option<Held>,
    reset: (f64, f64),
    done: &mut Done,
) {
    if response.double_clicked() {
        *held = None;
        *range = reset;
        *done = Done { committed: true, reset: true };
        return;
    }
    if response.drag_started()
        && let Some(at) = ui.input(|input| input.pointer.press_origin()).or(response.interact_pointer_pos())
    {
        // Where the button went down: not where the pointer is once the drag is told apart.
        let grab = grab_at(at.x, geometry.edges(*range), CHART_RANGE_GRAB);
        *held = Some(Held { start: *range, grab, moved: 0.0, axis: geometry.axis });
    }
    if let Some(drag) = held.as_mut() {
        if response.dragged() {
            drag.moved += geometry.value_of(geometry.bars.left() + response.drag_delta().x) - geometry.axis.0;
        }
        *range = drag.range();
    }
    if response.drag_stopped() && held.take().is_some() {
        done.committed = true;
    }
}

/// The keys' part, while focused: Left and Right move the range, with Shift narrow and widen
/// it, with Ctrl (Cmd) in larger steps; Home resets. The keys are taken from the frame's input,
/// and the arrows kept from moving the focus.
fn keys(ui: &Ui, response: &Response, axis: (f64, f64), range: &mut (f64, f64), reset: (f64, f64), done: &mut Done) {
    let keep = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, keep));
    let pressed: Vec<(Key, Modifiers)> = ui.input_mut(|input| {
        let mut pressed = Vec::new();
        input.events.retain(|event| match event {
            Event::Key {
                key: key @ (Key::ArrowLeft | Key::ArrowRight | Key::Home), pressed: true, modifiers, ..
            } => {
                pressed.push((*key, *modifiers));
                false
            }
            _ => true,
        });
        pressed
    });
    for (key, modifiers) in pressed {
        let step = (axis.1 - axis.0) * if modifiers.command { KEY_STEP_LARGE } else { KEY_STEP };
        *range = match (key, modifiers.shift) {
            (Key::Home, _) => {
                done.reset = true;
                reset
            }
            (Key::ArrowLeft, false) => dragged(*range, Grab::Both, -step, axis),
            (Key::ArrowRight, false) => dragged(*range, Grab::Both, step, axis),
            (Key::ArrowLeft, true) => widened(*range, -step, axis),
            _ => widened(*range, step, axis),
        };
        done.committed = true;
    }
}

/// Paint the histogram (log-scaled bars on the plot's ground, faded outside the range), the
/// band and edges (the `active` part lit) and the colour bar under it.
fn paint(
    painter: &Painter,
    geometry: &Geometry,
    histogram: &Histogram,
    ((left, right), active): ((f32, f32), Option<Grab>),
    ramp: Ramp,
    palette: &Palette,
) {
    let colours = palette.chart();
    let bars = geometry.bars;
    painter.rect_filled(bars, RADIUS_SMALL, colours.plot);
    let peak = histogram.counts.iter().map(|count| (*count as f64).ln_1p()).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let width = (histogram.max - histogram.min) / histogram.counts.len() as f64;
    for (index, count) in histogram.counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        let (x0, x1) = if width > 0.0 {
            let x0 = geometry.x_of(histogram.min + width * index as f64);
            (x0, geometry.x_of(histogram.min + width * (index + 1) as f64).max(x0 + 1.0))
        } else {
            // One value: a bar a grab wide at it.
            let at = geometry.x_of(histogram.min);
            (at - CHART_RANGE_GRAB / 2.0, at + CHART_RANGE_GRAB / 2.0)
        };
        let height = ((*count as f64).ln_1p() / peak) as f32 * bars.height();
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, bars.bottom() - height), pos2(x1, bars.bottom())),
            0,
            palette.text_muted,
        );
    }
    let fade = colours.plot.gamma_multiply(CHART_RANGE_FADE);
    painter.rect_filled(Rect::from_min_max(bars.min, pos2(left, bars.bottom())), 0, fade);
    painter.rect_filled(Rect::from_min_max(pos2(right, bars.top()), bars.max), 0, fade);
    if active == Some(Grab::Both) {
        painter.rect_filled(
            Rect::from_min_max(pos2(left, bars.top()), pos2(right, bars.bottom())),
            0,
            palette.accent_soft,
        );
    }
    painter.rect_stroke(bars, RADIUS_SMALL, palette.line(colours.axis), egui::StrokeKind::Inside);
    for (x, grab) in [(left, Grab::Low), (right, Grab::High)] {
        let lit = active == Some(grab) || active == Some(Grab::Both);
        let (stroke, colour) = if lit { (CHART_RANGE_EDGE_ACTIVE, palette.text) } else { (CHART_LINE, palette.accent) };
        painter.line_segment([pos2(x, bars.top()), pos2(x, bars.bottom())], egui::Stroke::new(stroke, colour));
        let [w, h] = CHART_RANGE_HANDLE;
        painter.rect_filled(Rect::from_center_size(pos2(x, bars.top() + h / 2.0), vec2(w, h)), RADIUS_SMALL, colour);
    }
    paint_bar(painter, geometry.bar(), (left, right), ramp);
}

/// The colour bar: the map from the low edge to the high edge, its ends held past them.
fn paint_bar(painter: &Painter, bar: Rect, (left, right): (f32, f32), ramp: Ramp) {
    let colours = ramp.colormap.colorbar(BAR_STEPS, ramp.reverse);
    let (Some(first), Some(last)) = (colours.first(), colours.last()) else {
        return;
    };
    let strip = |x0: f32, x1: f32, rgb: [u8; 3]| {
        let [r, g, b] = rgb;
        let rect = Rect::from_x_y_ranges(x0..=x1, bar.y_range());
        painter.rect_filled(rect, 0, data_colour([r, g, b, 255]));
    };
    strip(bar.left(), left, *first);
    strip(right, bar.right(), *last);
    let step = (right - left) / BAR_STEPS as f32;
    for (index, rgb) in colours.iter().enumerate() {
        let x0 = left + step * index as f32;
        // Half a point of overlap, so no seam shows between steps.
        strip(x0, (x0 + step + 0.5).min(right), *rgb);
    }
}

/// The range's two numbers under the bar, at its two sides.
fn paint_numbers(painter: &Painter, rect: Rect, (low, high): (f64, f64), font: FontId, palette: &Palette) {
    let y = rect.bottom();
    painter.text(Pos2::new(rect.left(), y), Align2::LEFT_BOTTOM, number(low), font.clone(), palette.text_muted);
    painter.text(Pos2::new(rect.right(), y), Align2::RIGHT_BOTTOM, number(high), font, palette.text_muted);
}

/// Name the picker for AccessKit, a slider: `name`, the range's numbers as its value, the
/// interaction as its description.
fn describe(ui: &Ui, response: &Response, name: &str, range: Option<(f64, f64)>) {
    let enabled = ui.is_enabled() && range.is_some();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, enabled, name));
    let value = match range {
        Some((low, high)) => word_with("trellis-chart-range-value", &[("low", &number(low)), ("high", &number(high))]),
        None => word("trellis-chart-range-empty"),
    };
    let hint = word("trellis-chart-range-hint");
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_value(value);
        node.set_description(hint);
    });
}
