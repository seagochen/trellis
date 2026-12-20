//! Canvas: the same small picture in two canvases, one fitted as `Fit::Natural` (never past
//! 100 %: content looked at) and one as `Fit::Fill` (as large as the view: content worked on),
//! each with the bar of zoom buttons under it, a labelled box drawn on the content, and the
//! sun's name in text that grows and shrinks with the zoom.

use egui::{Align2, Pos2, Rect, Ui, Vec2};
use trellis::annotate::geometry::Geometry;
use trellis::annotate::paint::{Emphasis, paint_shape};
use trellis::egui::canvas::{self, Canvas, Fit, IMAGE_ZOOMS, Pan, ViewBar};
use trellis::egui::look::{self as tokens, Ink};
use trellis::egui::look::{ClassColour, data_colour};

use super::{boxed, caption, group};

/// The picture's size at 100 %: smaller than the view, so the two fits differ.
const PICTURE: Vec2 = Vec2::new(240.0, 150.0);
/// A box drawn on the picture, in its own units.
const BOX: Rect = Rect { min: Pos2::new(60.0, 40.0), max: Pos2::new(170.0, 120.0) };
/// The picture's colours, RGBA: a sky and a sun. A picture is the program's data, the same
/// in every theme, opaque, and apart from every theme's canvas ground.
const SKY: [u8; 4] = [140, 180, 220, 255];
/// The sun on the sky.
const SUN: [u8; 4] = [250, 220, 140, 255];
/// The sun's name, written on the sky: part of the picture, the same in every theme.
const SUN_INK: [u8; 4] = [40, 60, 90, 255];
/// The box's class colour: the program's data, the same in every theme.
const CAR: ClassColour = ClassColour::rgb(0xF0, 0x6E, 0x2B);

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

/// One canvas with its bar, showing the picture and a box of a class on it, drawn as
/// trellis::annotate draws a shape, with the class's label.
fn view(ui: &mut Ui, canvas: &mut Canvas, title: &str) {
    caption(ui, title);
    boxed(ui, 320.0, |ui| {
        ui.allocate_ui(Vec2::new(ui.available_width(), tokens::VIEW_BAR_HEIGHT), |ui| {
            canvas::view_bar(ui, canvas, &ViewBar::standard(), |_| {}, |_| {});
        });
        let view = canvas.show(ui, PICTURE, Pan::Primary).view;
        let painter = ui.painter_at(view.rect);
        let picture = view.rect_to_screen(Rect::from_min_size(Pos2::ZERO, PICTURE));
        painter.rect_filled(picture, 0.0, data_colour(SKY));
        painter.circle_filled(picture.center(), picture.height() / 5.0, data_colour(SUN));
        // Text of the content's own, at the look's size times the zoom: it scales with the sun.
        let under_sun = view.to_screen(Pos2::new(PICTURE.x / 2.0, PICTURE.y * 0.84));
        painter.text(under_sun, Align2::CENTER_TOP, "sun", view.font(tokens::SMALL_SIZE), data_colour(SUN_INK));
        // The class's colour is the program's data.
        paint_shape(&painter, &view, &Geometry::Rect(BOX), Ink::Data(CAR), Emphasis::Plain);
        let corner = view.rect_to_screen(BOX).left_top();
        canvas::paint_label_chip(&painter, corner, "car", tokens::OVERLAY_SIZE, Ink::Data(CAR));
    });
}

#[cfg(test)]
mod tests {
    use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, TouchPhase, Vec2};
    use egui_kittest::Harness;

    use trellis::egui::look::{Theme, contrast_ratio};

    use super::State;
    use crate::sections::{painted, pictures_on_canvas};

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

    /// The picture in every theme: opaque, and apart from the canvas's ground.
    #[test]
    fn the_picture_is_opaque_and_apart_from_the_canvas_in_every_theme() {
        for theme in Theme::ALL {
            let mut state = State::default();
            let shapes = painted(theme, |ui| super::show(ui, &mut state));
            let canvas = theme.palette().canvas;
            let pictures = pictures_on_canvas(&shapes, canvas);
            assert_eq!(pictures.len(), 2, "{theme:?}: a picture in each canvas");
            for picture in pictures {
                assert!(picture.is_opaque(), "{theme:?}: {picture:?}");
                assert!(contrast_ratio(picture, canvas) >= 3.0, "{theme:?}: {picture:?} on {canvas:?}");
            }
        }
    }
}
