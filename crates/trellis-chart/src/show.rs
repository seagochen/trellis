//! A chart in a `Ui`: its header (title and the table view's switch), its legend, then its plot
//! with axes or its table view, or why it cannot be drawn. The pointer reads values (hover),
//! the wheel zooms and a drag pans the numeric axes, a double click shows all the data again.
//! What the chart keeps (zoom, hidden series, table view) is in egui's memory under its id;
//! what it draws is computed for its spec and data and kept there too ([`crate::pace`]).
//! A following chart ([`Chart::follow_x`]) shows the newest span of x until zoomed or panned,
//! then a "Back to live" button over the plot (a button: Space or Enter when focused) that,
//! as a double click does, follows again.
//!
//! For AccessKit the plot is an image named by the chart's title (or kind) and described by
//! its kind, its number of series and its axes' ranges; legend entries are check boxes.
//!
//! Disabled with its `Ui` ([`layout::enabled`](trellis_egui::layout::enabled)), the chart reads
//! as ever but answers no pointer (no values on hover, no zoom or pan, no legend toggles);
//! where the look has a [`DisabledStyle`] its plot (or table view) is edged in dashes and its
//! legend's words are italic in the disabled colour.

use egui::{Align, Layout, Rect, Response, Sense, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType};
use trellis_egui::canvas::wheel_zoom;
use trellis_egui::controls::{Button, IconAction};
use trellis_egui::icons::Icon;
use trellis_egui::look::chart::CHART_HEIGHT;
use trellis_egui::look::{DisabledStyle, Palette, RADIUS, SPACE_S, SPACE_XS, Tone};

use crate::axes::Axes;
use crate::hover::{find, paint_found, tip, tip_ui};
use crate::pace::scene_for;
use crate::paint::{Inks, marks};
use crate::scene::{Axis, Scene};
use crate::spec::{Chart, ChartError};
use crate::view::{ChartState, Range, Shown, Transform, panned, zoomed};
use crate::words::{error_words, number, word, word_with};
use crate::{legend, table};

impl Chart<'_> {
    /// Draw the chart across `ui`'s width, its state kept under `id_salt` (unique among the
    /// charts of `ui`); the response of the whole chart. A chart that cannot be drawn shows
    /// why in its place.
    pub fn show(self, ui: &mut Ui, id_salt: impl egui::AsIdSalt) -> Response {
        let id = ui.make_persistent_id(id_salt);
        let mut state = ChartState::load(ui.ctx(), id);
        let scene = scene_for(ui.ctx(), id, self.frame, &self.spec, self.revision);
        let ink = Inks::of(&Palette::of(ui));
        let height = self.height.unwrap_or(CHART_HEIGHT);
        let name = self.title.clone().unwrap_or_else(|| word(self.spec.kind.word()));
        let response = ui
            .vertical(|ui| {
                header(ui, id, self.title.as_deref(), scene.is_ok(), &mut state);
                match &scene {
                    Ok(scene) => {
                        if legend::wanted(scene) {
                            legend::show(ui, id.with("legend"), scene, &ink, &mut state);
                        }
                        body(ui, id, scene, &ink, height, &name, &mut state);
                    }
                    Err(error) => problem(ui, error, height),
                }
            })
            .response;
        state.store(ui.ctx(), id);
        response
    }
}

/// The header: the title, and the switch between the plot and the table view.
fn header(ui: &mut Ui, id: egui::Id, title: Option<&str>, drawable: bool, state: &mut ChartState) {
    if title.is_none() && !drawable {
        return;
    }
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        if let Some(title) = title {
            ui.label(egui::RichText::new(title).strong().color(palette.text));
        }
        if drawable {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = word(if state.table { "trellis-chart-chart-view" } else { "trellis-chart-table-view" });
                let toggle = ui
                    .push_id(id.with("table-toggle"), |ui| {
                        IconAction::new(Icon::Table, &label).selected(state.table).show(ui)
                    })
                    .inner;
                if toggle.on_hover_text(&label).clicked() {
                    state.table = !state.table;
                }
            });
        }
    });
    ui.add_space(SPACE_XS);
}

/// Why the chart cannot be drawn, in its place.
fn problem(ui: &mut Ui, error: &ChartError, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let tone = if *error == ChartError::NoData { Tone::Muted } else { Tone::Danger };
    let text = error_words(error);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)), |ui| {
        trellis_egui::feedback::callout(ui, tone, |ui| ui.label(text));
    });
}

/// The plot (or table view) of `scene`, `height` tall.
fn body(ui: &mut Ui, id: egui::Id, scene: &Scene, ink: &Inks, height: f32, name: &str, state: &mut ChartState) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let shown = Shown::of(scene, state);
    if state.table {
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        table::show(&mut inside, id.with("table"), scene, &shown);
        paint_disabled_edge(ui, rect);
        return;
    }
    // Laid out twice on purpose: the plot's rectangle is needed to read this frame's zoom and
    // pan, and the axes are laid out again through the window they set, so the frame shows it.
    let axes = Axes::layout(ui, rect, scene, state);
    // Clicks and drags, but no keyboard focus: the plot has no keys (the table view is the
    // keyboard's way to the data).
    let response = ui.interact(axes.transform.plot, id.with("plot"), Sense::CLICK | Sense::DRAG);
    navigate(ui, &response, scene, &axes.transform, state);
    let axes = Axes::layout(ui, rect, scene, state);
    let transform = axes.transform;
    describe(ui, &response, scene, &transform, name);
    let painter = ui.painter_at(rect);
    axes.paint_ground(&painter, scene, ink);
    let plot_painter = painter.with_clip_rect(transform.plot.intersect(painter.clip_rect()));
    marks(&plot_painter, scene, &transform, ink, &shown);
    let found = response
        .hover_pos()
        .filter(|_| !response.dragged())
        .and_then(|pointer| find(scene, &transform, &shown, pointer));
    if let Some(found) = &found {
        paint_found(&plot_painter, scene, &transform, ink, found);
    }
    axes.paint_frame(ui, &painter, scene, ink);
    paint_disabled_edge(ui, rect);
    if scene.follow.is_some() && state.window.is_some() {
        resume(ui, id, transform.plot, ink, state);
    }
    if let Some(found) = found {
        let tip = tip(scene, &found, &shown);
        egui::containers::Tooltip::for_widget(&response).at_pointer().show(|ui| tip_ui(ui, scene, ink, &tip));
    }
}

/// The dashed edge round the body at `rect` while the chart is disabled, where the look has a
/// [`DisabledStyle`]: over all else, the plot's values read as ever inside it.
fn paint_disabled_edge(ui: &Ui, rect: Rect) {
    if let Some(style) = DisabledStyle::of(ui) {
        style.paint_outline(ui.painter(), rect, f32::from(RADIUS));
    }
}

/// The "Back to live" button in the plot's top right corner, over the marks on the plot's
/// opaque ground (a glass surface would let the lines show through): clicked, the chart
/// follows its newest data again.
fn resume(ui: &mut Ui, id: egui::Id, plot: Rect, ink: &Inks, state: &mut ChartState) {
    let area = plot.shrink(SPACE_S);
    let mut corner = ui.new_child(
        UiBuilder::new().id_salt(id.with("resume")).max_rect(area).layout(Layout::right_to_left(Align::Min)),
    );
    corner.set_clip_rect(area.intersect(ui.clip_rect()));
    let ground = corner.painter().add(egui::Shape::Noop);
    let button = Button::new(word("trellis-chart-follow-resume")).compact().show(&mut corner);
    corner.painter().set(ground, egui::Shape::rect_filled(button.rect, RADIUS, ink.colours.plot));
    if button.clicked() {
        state.window = None;
    }
}

/// Zoom with the wheel or a pinch about the pointer (the canvas's gesture,
/// [`wheel_zoom`]), pan with a drag, show all again on a double click: on the numeric axes
/// only.
fn navigate(ui: &Ui, response: &Response, scene: &Scene, transform: &Transform, state: &mut ChartState) {
    let (x_moves, y_moves) = (scene.x.is_continuous(), scene.y.is_continuous());
    if !x_moves && !y_moves {
        return;
    }
    if response.double_clicked() {
        state.window = None;
        return;
    }
    let mut window: (Range, Range) = ((transform.x.low, transform.x.high), (transform.y.low, transform.y.high));
    let mut changed = false;
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            if x_moves {
                window.0 = panned(window.0, &transform.x, delta.x);
            }
            if y_moves {
                window.1 = panned(window.1, &transform.y, delta.y);
            }
            changed = true;
        }
    }
    if let Some(factor) = wheel_zoom(ui, response)
        && let Some(pointer) = response.hover_pos()
    {
        let (centre, factor) = (transform.at(pointer), f64::from(factor));
        if x_moves {
            window.0 = zoomed(window.0, centre[0], factor);
        }
        if y_moves {
            window.1 = zoomed(window.1, centre[1], factor);
        }
        changed = true;
    }
    if changed {
        state.window = Some(window);
    }
}

/// Name and describe the plot for AccessKit: the chart's name; its kind, series and ranges.
fn describe(ui: &Ui, response: &Response, scene: &Scene, transform: &Transform, name: &str) {
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, name));
    let summary = summary(scene, transform);
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(summary));
}

/// The plot's description: its kind, how many series, what each axis spans.
pub(crate) fn summary(scene: &Scene, transform: &Transform) -> String {
    let axis = |axis: &Axis, title: &str, range: Range| match axis {
        Axis::Categorical(levels) => {
            word_with("trellis-chart-axis-categories", &[("axis", title), ("count", &levels.len().to_string())])
        }
        Axis::Continuous { .. } => word_with(
            "trellis-chart-axis-range",
            &[("axis", title), ("low", &number(range.0)), ("high", &number(range.1))],
        ),
    };
    word_with(
        "trellis-chart-summary",
        &[
            ("kind", &word(scene.kind.word())),
            ("series", &scene.hues.len().to_string()),
            ("x", &axis(&scene.x, &scene.x_title, (transform.x.low, transform.x.high))),
            ("y", &axis(&scene.y, &scene.y_title, (transform.y.low, transform.y.high))),
        ],
    )
}

/// The rectangle of the plot area a chart drew under `id_salt` in `ui`'s last frame, for tests
/// that aim the pointer.
#[cfg(test)]
pub(crate) fn plot_rect(ctx: &egui::Context, id: egui::Id) -> Option<egui::Rect> {
    ctx.read_response(id.with("plot")).map(|response| response.rect)
}
