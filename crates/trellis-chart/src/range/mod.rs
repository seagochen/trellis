//! A range picker: a display range set by eye over the values' histogram, for numeric images
//! shown through a colour map. The histogram ([`ValueHistogram`]) is drawn log-scaled, so a few
//! hot pixels do not flatten the rest; the range is marked on it by two edges, the histogram
//! outside it faded; the colour map's bar runs under it from the low edge to the high edge,
//! and past them in the picture's under and over colours ([`RangePicker::shading`]; the map's
//! ends unless set); the range's two numbers are written under the bar.
//!
//! # Interaction
//!
//! - **Pointer**: dragging an edge moves that end (the window), dragging the band between the
//!   edges moves both (the level); from outside the range a drag takes the end on that side.
//!   A drag keeps the range inside the values (an edge stops at the end of the values and
//!   short of the other edge; a moved band stops there with its width kept). Hovering lights
//!   the part a drag would take and shows its cursor; a double click resets the range.
//! - **Keyboard** (once focused, by a click or Tab, while no modal is over it and no popup is
//!   open: [`keys_reach`]): Left and Right move the range (the level), with Shift they narrow
//!   and widen it about its middle (the window), each a hundredth of the values' span a
//!   press, a tenth with Ctrl (Cmd on macOS); Home resets.
//!   The four arrows stay with the picker while it has focus (Up and Down do nothing, rather
//!   than move the focus as they would elsewhere); Tab moves on.
//!
//! Values as far apart as the finite numbers go (`-f64::MAX` to `f64::MAX`, whose width
//! overflows) still give a finite range at every drag and key. A range the program gives with
//! an end that is not finite is taken inside the axis where it is read (an end not a number at
//! the axis' end on its side, an infinite one at the end it points past); the program's range
//! is left as given, and no change said, until the pointer or a key acts on it.
//!
//! The axis is the histogram's least to greatest value (a single value is given a unit around
//! it), kept still while a drag lasts. For AccessKit the picker is a slider named
//! "Display range" (or the label given), its value the range's two numbers, its description
//! the interaction above. Colours and sizes are the look's: the plot's opaque ground
//! (`ChartColours::plot`), muted text for the bars, the accent for the edges (the text's colour
//! while lit), the `CHART_RANGE_*` sizes.
//!
//! Disabled with its `Ui` ([`layout::enabled`](trellis_egui::layout::enabled)), the picker
//! takes neither pointer nor keys and lights nothing; where the look has a
//! [`DisabledStyle`](trellis_egui::look::DisabledStyle) the histogram's edge is dashed and the
//! range's edges are in the disabled colour, the histogram and the colour bar read as ever.
//!
//! ```no_run
//! # fn draw(ui: &mut egui::Ui, values: &[f64], range: &mut (f64, f64)) {
//! use trellis_chart::RangePicker;
//! use trellis_colormap::{Colormap, Range, ValueHistogram};
//! let histogram = ValueHistogram::new(values);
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
use trellis_egui::input::keys_reach;
use trellis_egui::look::chart::{
    CHART_BIN_MIN_WIDTH, CHART_COLOUR_BAR, CHART_GAP, CHART_LINE_WIDTH, CHART_RANGE_BAR_STEPS,
    CHART_RANGE_EDGE_ACTIVE_WIDTH, CHART_RANGE_FADE_OPACITY, CHART_RANGE_GRAB, CHART_RANGE_HANDLE,
    CHART_RANGE_HISTOGRAM, CHART_RANGE_MIN_WIDTH,
};
use trellis_egui::look::data_colour;
use trellis_egui::look::{self, DisabledStyle, LABEL_SIZE, Palette, RADIUS_SMALL, SPACE_XS};

use self::drag::{Grab, Held, axis_of, dragged, finite_within, grab_at, widened};
use crate::paint::gradient;
use crate::stats::{part_of, value_at};
use crate::view::Scale;
use crate::words::{number, word, word_with};
use trellis_colormap::{Shading, ValueHistogram};

/// A key's step, of the axis' span; with Ctrl (Cmd) the larger one.
const KEY_STEP: f64 = 0.01;
const KEY_STEP_LARGE: f64 = 0.1;

/// A range picker over a histogram; [`show`](RangePicker::show) it with the range it sets.
#[derive(Clone, Debug)]
#[must_use = "a range picker does nothing until shown"]
pub struct RangePicker<'a> {
    histogram: &'a ValueHistogram,
    shading: Shading,
    reset: Option<(f64, f64)>,
    label: Option<String>,
}

/// What a range picker did this frame.
#[derive(Clone, Debug)]
pub struct RangeResponse {
    /// The picker's response (focus, hover, its rectangle); its `changed()` is
    /// [`changed`](RangeResponse::changed).
    pub response: Response,
    /// Whether the pointer or a key changed the range this frame: while a drag lasts, every
    /// frame it moves; a range given with an end not finite, the first time either acts on it.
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
    pub fn new(histogram: &'a ValueHistogram) -> RangePicker<'a> {
        RangePicker { histogram, shading: Shading::default(), reset: None, label: None }
    }

    /// The picture's colour map, as a `shading`: its map and direction along the bar, and its under and over
    /// colours past the bar's ends, as the picture shows the values there (its invalid colour
    /// has no place on the bar). A [`Colormap`](trellis_colormap::Colormap) alone is that map
    /// forwards; a reversed one is `Shading::new(map).reversed(true)`.
    pub fn colormap(mut self, shading: impl Into<Shading>) -> RangePicker<'a> {
        self.shading = shading.into();
        self
    }

    /// The range a double click or Home sets (by default the histogram's whole span), such as
    /// [`Range::default_percentile`](trellis_colormap::Range::default_percentile) resolved over the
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
    /// `ui`). With no value in the histogram it says so and changes nothing. An end of `range`
    /// that is not finite is drawn inside the axis and left as given until the pointer or a key acts.
    pub fn show(self, ui: &mut Ui, id_salt: impl egui::AsIdSalt, range: &mut (f64, f64)) -> RangeResponse {
        let id = ui.make_persistent_id(id_salt);
        let palette = Palette::of(ui);
        let font = FontId::proportional(LABEL_SIZE);
        let label_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let height = CHART_RANGE_HISTOGRAM + CHART_GAP + CHART_COLOUR_BAR + SPACE_XS + label_height;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(CHART_RANGE_MIN_WIDTH), height), Sense::hover());
        let response = ui.interact(rect, id, Sense::click_and_drag());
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
        // Normalised where it is read; written back only when the pointer or a key acts.
        let mut picked = finite_within(*range, axis);
        pointer(ui, &response, &geometry, &mut picked, &mut held, reset, &mut done);
        if response.has_focus() && keys_reach(ui.ctx(), response.layer_id) && held.is_none() {
            keys(ui, &response, axis, &mut picked, reset, &mut done);
        }
        let given = *range;
        if done.committed || held.is_some() {
            *range = picked;
        }
        let changed = !same_range(given, *range);
        let mut response = response;
        if changed {
            response.mark_changed();
        }
        ui.data_mut(|data| match held {
            Some(held) => {
                data.insert_temp(id, held);
            }
            None => data.remove::<Held>(id),
        });
        let edges = geometry.edges(picked);
        let active = match held {
            Some(held) => Some(held.grab),
            None => response.hover_pos().map(|pointer| grab_at(pointer.x, edges, CHART_RANGE_GRAB)),
        }
        .filter(|_| ui.is_enabled());
        if let Some(grab) = active {
            ui.ctx().set_cursor_icon(grab.cursor(held.is_some()));
        }
        let painter = ui.painter_at(rect);
        let look = Look { palette: &palette, disabled: DisabledStyle::of(ui) };
        paint(&painter, &geometry, self.histogram, (edges, active), &self.shading, &look);
        paint_numbers(&painter, rect, picked, font, &palette);
        look::focus_ring_for(ui, &response, rect);
        describe(ui, &response, &name, Some(picked));
        let response = match response.hover_pos().filter(|_| held.is_none()) {
            Some(pointer) => {
                let value = number(geometry.axis.value(pointer.x));
                response.on_hover_text(word_with("trellis-chart-range-tip", &[("value", &value)]))
            }
            None => response,
        };
        RangeResponse { response, changed, committed: done.committed, reset: done.reset }
    }
}

/// Whether two ranges are the same, two ends not a number the same.
fn same_range(a: (f64, f64), b: (f64, f64)) -> bool {
    let same = |x: f64, y: f64| x == y || (x.is_nan() && y.is_nan());
    same(a.0, b.0) && same(a.1, b.1)
}

/// What a frame's input finished.
#[derive(Clone, Copy, Debug, Default)]
struct Done {
    committed: bool,
    reset: bool,
}

/// Where the picker's parts are: the histogram's rectangle and the axis along it, mapped
/// across the rectangle as a plot's axis is ([`Scale`]: a value's x past the rectangle for a
/// value past the axis).
#[derive(Clone, Copy, Debug)]
struct Geometry {
    whole: Rect,
    bars: Rect,
    axis: Scale,
}

impl Geometry {
    fn new(whole: Rect, (low, high): (f64, f64)) -> Geometry {
        let bars = Rect::from_min_size(whole.min, vec2(whole.width(), CHART_RANGE_HISTOGRAM));
        Geometry { whole, bars, axis: Scale { low, high, from: bars.left(), to: bars.right() } }
    }

    /// The axis's ends.
    fn ends(&self) -> (f64, f64) {
        (self.axis.low, self.axis.high)
    }

    /// The edges of `range` on the screen, an edge past the values drawn (and taken) at the
    /// end of the axis.
    fn edges(&self, (low, high): (f64, f64)) -> (f32, f32) {
        let on_axis = |value: f64| self.axis.place(value).max(self.bars.left()).min(self.bars.right());
        (on_axis(low), on_axis(high))
    }

    /// The colour bar's rectangle, under the histogram.
    fn bar(&self) -> Rect {
        let top = self.bars.bottom() + CHART_GAP;
        Rect::from_x_y_ranges(self.whole.x_range(), top..=top + CHART_COLOUR_BAR)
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
        *held = Some(Held::new(*range, grab, geometry.ends()));
    }
    if let Some(drag) = held.as_mut() {
        if response.dragged() {
            drag.move_by(f64::from(response.drag_delta().x) / f64::from(geometry.bars.width()));
        }
        *range = drag.range();
    }
    if response.drag_stopped() && held.take().is_some() {
        done.committed = true;
    }
}

/// The keys' part, while focused and keys reach it (no modal over it, no popup open): Left
/// and Right move the range, with Shift narrow and widen it, with Ctrl (Cmd) in larger steps;
/// Home resets. The keys are taken from the frame's input, and the four arrows kept from
/// moving the focus.
fn keys(ui: &Ui, response: &Response, axis: (f64, f64), range: &mut (f64, f64), reset: (f64, f64), done: &mut Done) {
    let keep = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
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
        let step = part_of(axis, if modifiers.command { KEY_STEP_LARGE } else { KEY_STEP });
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

/// What the picker is drawn in: the theme's palette, and the look's disabled style while the
/// picker is disabled where the look has one.
struct Look<'a> {
    palette: &'a Palette,
    disabled: Option<DisabledStyle>,
}

/// Paint the histogram (log-scaled bars on the plot's ground, faded outside the range), the
/// band and edges (the `active` part lit) and the colour bar under it. Disabled where the look
/// has a [`DisabledStyle`], the histogram's edge is dashed and the range's edges are in its
/// icon colour.
fn paint(
    painter: &Painter,
    geometry: &Geometry,
    histogram: &ValueHistogram,
    ((left, right), active): ((f32, f32), Option<Grab>),
    shading: &Shading,
    look: &Look<'_>,
) {
    let palette = look.palette;
    let colours = palette.chart();
    let bars = geometry.bars;
    painter.rect_filled(bars, RADIUS_SMALL, colours.plot);
    let peak = histogram.counts.iter().map(|count| (*count as f64).ln_1p()).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let bins = histogram.counts.len() as f64;
    // A bin's edge as a share of the values' span: their width may overflow.
    let edge = |index: usize| geometry.axis.place(value_at((histogram.min, histogram.max), index as f64 / bins));
    for (index, count) in histogram.counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        let (x0, x1) = if histogram.max > histogram.min {
            let x0 = edge(index);
            (x0, edge(index + 1).max(x0 + CHART_BIN_MIN_WIDTH))
        } else {
            // One value: a bar a grab wide at it.
            let at = geometry.axis.place(histogram.min);
            (at - CHART_RANGE_GRAB / 2.0, at + CHART_RANGE_GRAB / 2.0)
        };
        let height = ((*count as f64).ln_1p() / peak) as f32 * bars.height();
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, bars.bottom() - height), pos2(x1, bars.bottom())),
            0,
            palette.text_muted,
        );
    }
    let fade = colours.plot.gamma_multiply(CHART_RANGE_FADE_OPACITY);
    painter.rect_filled(Rect::from_min_max(bars.min, pos2(left, bars.bottom())), 0, fade);
    painter.rect_filled(Rect::from_min_max(pos2(right, bars.top()), bars.max), 0, fade);
    if active == Some(Grab::Both) {
        painter.rect_filled(
            Rect::from_min_max(pos2(left, bars.top()), pos2(right, bars.bottom())),
            0,
            palette.accent_soft,
        );
    }
    let rest = match look.disabled {
        Some(style) => {
            style.paint_outline(painter, bars, f32::from(RADIUS_SMALL));
            style.icon
        }
        None => {
            painter.rect_stroke(bars, RADIUS_SMALL, palette.line(colours.axis), egui::StrokeKind::Inside);
            palette.accent_ink
        }
    };
    for (x, grab) in [(left, Grab::Low), (right, Grab::High)] {
        let lit = active == Some(grab) || active == Some(Grab::Both);
        let (stroke, colour) =
            if lit { (CHART_RANGE_EDGE_ACTIVE_WIDTH, palette.text) } else { (CHART_LINE_WIDTH, rest) };
        painter.line_segment([pos2(x, bars.top()), pos2(x, bars.bottom())], egui::Stroke::new(stroke, colour));
        let [w, h] = CHART_RANGE_HANDLE;
        painter.rect_filled(Rect::from_center_size(pos2(x, bars.top() + h / 2.0), vec2(w, h)), RADIUS_SMALL, colour);
    }
    paint_bar(painter, geometry.bar(), (left, right), shading);
}

/// The colour bar: the map from the low edge to the high edge; past them, the colours the
/// picture gives values under and over the range ([`Shading::shade`]: the map's ends unless
/// set).
fn paint_bar(painter: &Painter, bar: Rect, (left, right): (f32, f32), shading: &Shading) {
    let strip = |x0: f32, x1: f32, rgba: [u8; 4]| {
        painter.rect_filled(Rect::from_x_y_ranges(x0..=x1, bar.y_range()), 0, data_colour(rgba));
    };
    strip(bar.left(), left, shading.shade(f64::NEG_INFINITY, (0.0, 1.0)));
    strip(right, bar.right(), shading.shade(f64::INFINITY, (0.0, 1.0)));
    let between = Rect::from_x_y_ranges(left..=right, bar.y_range());
    let colours: Vec<_> = shading
        .colour_bar(usize::from(CHART_RANGE_BAR_STEPS))
        .into_iter()
        .map(|[r, g, b]| data_colour([r, g, b, 255]))
        .collect();
    gradient(painter, between, egui::Direction::LeftToRight, &colours);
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
