//! The zoom buttons over or under a canvas (an image view's bar, a diagram's tools), the bar
//! under a canvas with a slot either side for the program (say, the shortcut sheet's keyboard
//! at its left, a mask's opacity at its right), and the
//! navigator: the content small with the part in view framed.

use egui::{ImageSource, Key, Pos2, RichText, Sense, TextureId, Ui, Vec2};

use super::{Canvas, View};
use crate::controls;
use crate::icons::Icon;
use crate::look::{
    Density, NAVIGATOR_MAX_HEIGHT, Palette, SECTION_SIZE, SPACE_M, SPACE_S, VIEW_BAR_HEIGHT, ZOOM_PERCENT_WIDTH,
};
use crate::shortcuts::{Mods, Shortcut, chord, keys, keys_text};
use crate::texture::WHOLE;

/// What a zoom button asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomAsk {
    /// Zoom out a step.
    Out,
    /// Zoom in a step.
    In,
    /// Fit the content into the view.
    Fit,
    /// Show the content at 100 %, about the middle of the view: what is there stays there
    /// ([`super::Viewport::apply`], [`Canvas::apply`]).
    Actual,
}

/// Zoom in a step: the keys a program binds for it, said on the standard bar's button.
pub const ZOOM_IN: Shortcut = keys("trellis-view-zoom-in", &[chord(Key::Equals, Mods::Command)]);
/// Zoom out a step: the keys a program binds for it, said on the standard bar's button.
pub const ZOOM_OUT: Shortcut = keys("trellis-view-zoom-out", &[chord(Key::Minus, Mods::Command)]);
/// Fit the content into the view: the keys a program binds for it, said on the standard
/// bar's button.
pub const ZOOM_FIT: Shortcut = keys("trellis-view-fit", &[chord(Key::Num0, Mods::Command)]);

/// One zoom button's icon and its keys, said after its name on hover.
#[derive(Clone)]
pub struct ViewTool<'a> {
    /// The button's icon.
    pub icon: ImageSource<'a>,
    /// The keys that do the same, as people read them, if any.
    pub keys: Option<String>,
}

impl<'a> ViewTool<'a> {
    /// A button of `icon` without keys.
    pub fn new(icon: impl Into<ImageSource<'a>>) -> Self {
        Self { icon: icon.into(), keys: None }
    }

    /// The button with `keys` said on hover.
    pub fn keys(mut self, keys: impl Into<String>) -> Self {
        self.keys = Some(keys.into());
        self
    }
}

/// The zoom buttons' icons and keys: [`ViewBar::standard`], or the program's own.
#[derive(Clone)]
pub struct ViewBar<'a> {
    /// Zoom out a step.
    pub zoom_out: ViewTool<'a>,
    /// Zoom in a step.
    pub zoom_in: ViewTool<'a>,
    /// Fit the content into the view.
    pub fit: ViewTool<'a>,
}

impl ViewBar<'static> {
    /// The icon set's zoom icons, each saying the keys of its standard shortcut
    /// ([`ZOOM_OUT`], [`ZOOM_IN`], [`ZOOM_FIT`]) as the user bound them.
    pub fn standard() -> Self {
        let tool = |icon: Icon, shortcut: &Shortcut| {
            ViewTool::new(icon).keys(keys_text(shortcut, |id| crate::words().text(id)))
        };
        ViewBar {
            zoom_out: tool(Icon::ZoomOut, &ZOOM_OUT),
            zoom_in: tool(Icon::ZoomIn, &ZOOM_IN),
            fit: tool(Icon::FitView, &ZOOM_FIT),
        }
    }
}

/// A zoom button: its icon, its name (and keys) on hover; whether it was clicked.
fn tool(ui: &mut Ui, tool: &ViewTool<'_>, id: &str) -> bool {
    let name = crate::words().text(id);
    let hint = match &tool.keys {
        Some(keys) => format!("{name} ({keys})"),
        None => name.clone(),
    };
    controls::icon_action(ui, tool.icon.clone(), &name).on_hover_text(hint).clicked()
}

/// Zoom out, the zoom as a percentage when `zoom` is given (a click asks for 100 %), zoom in
/// and fit, left to right; what was asked.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
pub fn zoom_buttons(ui: &mut Ui, bar: &ViewBar<'_>, zoom: Option<f32>) -> Option<ZoomAsk> {
    let mut asked = None;
    if tool(ui, &bar.zoom_out, "trellis-view-zoom-out") {
        asked = Some(ZoomAsk::Out);
    }
    if let Some(zoom) = zoom {
        let palette = Palette::of(ui);
        let percent = egui::Button::new(RichText::new(format!("{:.0}%", zoom * 100.0)).color(palette.text))
            .frame(false)
            .min_size(egui::vec2(ZOOM_PERCENT_WIDTH, Density::of(ui).action_size()));
        if ui.add(percent).on_hover_text(crate::words().text("trellis-view-actual-size")).clicked() {
            asked = Some(ZoomAsk::Actual);
        }
    }
    if tool(ui, &bar.zoom_in, "trellis-view-zoom-in") {
        asked = Some(ZoomAsk::In);
    }
    if tool(ui, &bar.fit, "trellis-view-fit") {
        asked = Some(ZoomAsk::Fit);
    }
    asked
}

/// The bar under a canvas: what `leading` adds at its left, the zoom buttons in its middle,
/// what `trailing` adds at its right; what the zoom buttons ask is done to `canvas`.
pub fn view_bar(
    ui: &mut Ui,
    canvas: &mut Canvas,
    bar: &ViewBar<'_>,
    leading: impl FnOnce(&mut Ui),
    trailing: impl FnOnce(&mut Ui),
) {
    ui.horizontal_centered(|ui| {
        let whole = ui.max_rect();
        ui.add_space(SPACE_S);
        leading(ui);
        let gap = ui.spacing().item_spacing.x;
        let width = 3.0 * (Density::of(ui).action_size() + gap) + ZOOM_PERCENT_WIDTH + gap;
        let used = ui.cursor().left() - whole.left();
        ui.add_space(((whole.width() - width) / 2.0 - used).max(0.0));
        if let Some(ask) = zoom_buttons(ui, bar, Some(canvas.zoom())) {
            canvas.apply(ask);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(SPACE_M);
            trailing(ui);
        });
    });
}

/// The [`view_bar`] in its own panel under the canvas, `id` unique to the view.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn view_bar_panel(
    ui: &mut Ui,
    id: impl Into<egui::Id>,
    canvas: &mut Canvas,
    bar: &ViewBar<'_>,
    leading: impl FnOnce(&mut Ui),
    trailing: impl FnOnce(&mut Ui),
) {
    let frame = egui::Frame::new().fill(Palette::of(ui).surface);
    egui::Panel::bottom(id)
        .exact_size(VIEW_BAR_HEIGHT)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| view_bar(ui, canvas, bar, leading, trailing));
}

/// The navigator, as in an image editor's: the content's `texture` small, the
/// part of it the canvas showed last framed; a click or drag there centres the view on that
/// point at the same zoom. Nothing before the canvas was first shown. Disabled with the `Ui`,
/// it moves nothing, its edge dashed where the look has a
/// [`DisabledStyle`](crate::look::DisabledStyle).
pub fn navigator(ui: &mut Ui, canvas: &mut Canvas, texture: TextureId) {
    let Some(view) = canvas.last() else { return };
    let palette = Palette::of(ui);
    ui.label(RichText::new(crate::words().text("trellis-view-navigator")).size(SECTION_SIZE).strong());
    let size = view.size.max(Vec2::splat(1.0));
    let width = ui.available_width();
    let (area, response) = ui.allocate_exact_size(
        Vec2::new(width, (width * size.y / size.x).min(NAVIGATOR_MAX_HEIGHT)),
        Sense::click_and_drag(),
    );
    let area = super::view_inside_edge(ui, area);
    let map = View::fitted(area, size);
    let painter = ui.painter_at(area);
    // Square like the picture laid on it, which reaches the corners when its shape is the map's.
    painter.rect_filled(area, 0.0, palette.canvas);
    painter.image(texture, map.content_rect(), WHOLE, crate::look::NO_TINT);
    // What the canvas shows, within the content.
    let shown = view.shown().intersect(egui::Rect::from_min_size(Pos2::ZERO, size));
    if shown.is_positive() {
        let framed = map.rect_to_screen(shown);
        painter.rect_stroke(framed, 0.0, palette.emphasis_line(palette.danger), egui::StrokeKind::Inside);
    }
    if (response.clicked() || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        canvas.set_view(canvas.zoom(), Some(map.to_content_clamped(pointer)));
    }
    let _ = response.on_hover_cursor(egui::CursorIcon::Grab);
}
