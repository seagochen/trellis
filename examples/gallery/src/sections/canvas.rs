//! Canvas: the same small picture in two canvases, one fitted as `Fit::Natural` (never past
//! 100 %: content looked at) and one as `Fit::Fill` (as large as the view: content worked on),
//! each with the bar of zoom buttons under it and a label drawn on the content.

use egui::{Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use trellis::egui::canvas::{self, Canvas, Fit, IMAGE_ZOOMS, ViewBar, ViewTool};
use trellis::egui::icons::Icon;
use trellis::egui::look::{self as tokens, Palette};

use super::{boxed, caption, group};

/// The picture's size at 100 %: smaller than the view, so the two fits differ.
const PICTURE: Vec2 = Vec2::new(240.0, 150.0);
/// A box drawn on the picture, in its own units.
const BOX: Rect = Rect { min: Pos2::new(60.0, 40.0), max: Pos2::new(170.0, 120.0) };

/// The two canvases.
pub struct State {
    natural: Canvas,
    fill: Canvas,
}

impl Default for State {
    fn default() -> Self {
        Self { natural: Canvas::new(IMAGE_ZOOMS, Fit::Natural), fill: Canvas::new(IMAGE_ZOOMS, Fit::Fill) }
    }
}

/// The zoom buttons' icons and keys.
fn bar() -> ViewBar<'static> {
    ViewBar {
        zoom_out: ViewTool::new(Icon::ZoomOut).keys("Ctrl+−"),
        zoom_in: ViewTool::new(Icon::ZoomIn).keys("Ctrl+="),
        fit: ViewTool::new(Icon::FitView).keys("Ctrl+0"),
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Fit::Natural and Fit::Fill", |ui| {
        caption(ui, "Drag to pan, scroll to zoom, double-click to fit again. The percentage asks for 100 %.");
        ui.columns(2, |columns| {
            if let [left, right] = columns {
                view(left, &mut state.natural, "Fit::Natural: a viewer's picture, a diagram");
                view(right, &mut state.fill, "Fit::Fill: a picture being labelled");
            }
        });
    });
}

/// One canvas with its bar, showing the picture.
fn view(ui: &mut Ui, canvas: &mut Canvas, title: &str) {
    caption(ui, title);
    boxed(ui, 320.0, |ui| {
        ui.allocate_ui(Vec2::new(ui.available_width(), tokens::VIEW_BAR_HEIGHT), |ui| {
            canvas::view_bar(ui, canvas, &bar(), |_| {}, |_| {});
        });
        let (_, view) = canvas.show(ui, PICTURE, true);
        let palette = Palette::of(ui);
        let painter = ui.painter_at(view.rect);
        let picture = view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, PICTURE));
        painter.rect_filled(picture, 0.0, palette.surface);
        painter.circle_filled(picture.center(), picture.height() / 5.0, palette.accent_soft);
        let shown = view.rect_to_screen(BOX);
        painter.rect_stroke(shown, 0.0, Stroke::new(2.0, palette.accent), StrokeKind::Outside);
        canvas::label_chip(&painter, shown.left_top(), "car".to_string(), tokens::OVERLAY_SIZE, palette.accent);
    });
}
