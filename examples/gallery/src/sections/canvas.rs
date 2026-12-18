//! Canvas: the same small picture in two canvases, one fitted as `Fit::Natural` (never past
//! 100 %: content looked at) and one as `Fit::Fill` (as large as the view: content worked on),
//! each with the bar of zoom buttons under it and a label drawn on the content.

use egui::{Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use trellis::egui::canvas::{self, Canvas, Fit, IMAGE_ZOOMS, ViewBar};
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
            canvas::view_bar(ui, canvas, &ViewBar::standard(), |_| {}, |_| {});
        });
        let (_, view) = canvas.show(ui, PICTURE, true);
        let palette = Palette::of(ui);
        let painter = ui.painter_at(view.rect);
        let picture = view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, PICTURE));
        painter.rect_filled(picture, 0.0, palette.surface);
        painter.circle_filled(picture.center(), picture.height() / 5.0, palette.accent_soft);
        let shown = view.rect_to_screen(BOX);
        painter.rect_stroke(
            shown,
            0.0,
            Stroke::new(tokens::annotate::ANNOTATE_LINE, palette.accent),
            StrokeKind::Outside,
        );
        // The class's colour is the program's data; the accent's numbers stand in for it.
        let class = palette.accent.to_srgba_unmultiplied();
        canvas::label_chip(&painter, shown.left_top(), "car".to_string(), tokens::OVERLAY_SIZE, class);
    });
}

#[cfg(test)]
mod tests {
    use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, TouchPhase, Vec2};
    use egui_kittest::Harness;

    use super::State;

    /// The page in a scroll area, as the gallery shows it, with room to scroll below; how far
    /// the page scrolled.
    fn page() -> Harness<'static, (State, f32)> {
        let mut harness =
            Harness::builder().with_size(Vec2::new(800.0, 600.0)).with_step_dt(1.0 / 60.0).build_ui_state(
                |ui, (state, offset): &mut (State, f32)| {
                    let output = egui::ScrollArea::vertical().show(ui, |ui| {
                        super::show(ui, state);
                        ui.allocate_space(Vec2::new(ui.available_width(), 1000.0));
                    });
                    *offset = output.state.offset.y;
                },
                (State::default(), 0.0),
            );
        harness.run_steps(2);
        harness
    }

    #[test]
    fn the_page_s_canvases_zoom_under_the_pointer_and_the_page_stays() {
        let mut harness = page();
        let view = harness.state().0.fill.last().expect("shown");
        let (fitted, over) = (view.zoom, view.rect.center());
        harness.hover_at(over);
        harness.event(Event::Zoom(0.5));
        harness.run_steps(2);
        assert!((harness.state().0.fill.zoom() - fitted * 0.5).abs() < 1e-4, "a pinch zooms");
        harness.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -120.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(60);
        assert!(harness.state().0.fill.zoom() < fitted * 0.5, "the wheel zooms");
        assert_eq!(harness.state().1, 0.0, "the page does not scroll under a canvas");
        assert_eq!(harness.state().0.natural.zoom(), 1.0, "the other canvas keeps its zoom");
        for pressed in [true, false, true, false] {
            harness.event(Event::PointerButton {
                pos: over,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.step();
        }
        harness.run_steps(2);
        assert_eq!(harness.state().0.fill.zoom(), fitted, "a double click fits again");
    }
}
