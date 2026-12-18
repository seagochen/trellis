#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

//! The canvas: zooming about a point and within the zooms allowed, fitting, the mapping both
//! ways, what is asked done at the next frame, the zoom buttons clicked, labels that read on
//! any colour; in both themes, sized from the look.

use egui::{Color32, Pos2, Rect, Vec2};
use egui_kittest::kittest::Queryable;

use super::*;
use crate::look::ink_on;
use crate::look::{CANVAS_FIT_MARGIN, CANVAS_LABEL_PAD, contrast_ratio};
use crate::testing::icon;
use crate::testing::{frame_ctx, themed};

/// The zoom buttons with the test icon.
fn bar() -> ViewBar<'static> {
    ViewBar {
        zoom_out: ViewTool::new(icon()),
        zoom_in: ViewTool::new(icon()).keys("Ctrl+="),
        fit: ViewTool::new(icon()),
    }
}

#[test]
fn zoom_keeps_its_point_and_stays_within_its_bounds() {
    let mut view = Viewport::new(0.2..=3.0);
    let fixed = Vec2::new(300.0, 200.0);
    let before = (fixed - view.pan) / view.zoom;
    view.zoom_by(2.0, fixed);
    assert!(((fixed - view.pan) / view.zoom - before).length() < 0.001);
    view.zoom_by(100.0, fixed);
    assert_eq!(view.zoom, 3.0);
    view.zoom_by(0.0001, fixed);
    assert_eq!(view.zoom, 0.2);
    assert_eq!(Viewport::new(2.0..=4.0).zoom, 2.0, "zoom 1 held within the zooms");
}

#[test]
fn a_point_maps_to_the_screen_and_back() {
    let view = Viewport::new(0.1..=10.0).with_pan(Vec2::new(30.0, -20.0));
    let mut view = view;
    view.zoom = 2.5;
    let origin = Vec2::new(100.0, 50.0);
    let point = Pos2::new(12.0, 34.0);
    let screen = view.to_screen(point, origin);
    assert!((view.to_content(screen, origin) - point).length() < 0.001);
    let frame = view.view(Rect::from_min_size(origin.to_pos2(), Vec2::new(400.0, 300.0)), Vec2::new(80.0, 60.0));
    assert_eq!(frame.to_screen(point), screen);
    assert!((frame.to_content(screen) - point).length() < 0.001);
    assert_eq!(frame.content_rect().size(), Vec2::new(200.0, 150.0));
    assert_eq!(frame.clamp(Pos2::new(-5.0, 99.0)), Pos2::new(0.0, 60.0));
}

#[test]
fn the_box_under_the_pointer_is_the_one_drawn_last_there() {
    let mut view = Viewport::new(0.2..=3.0);
    view.zoom = 2.0;
    let origin = Vec2::new(100.0, 0.0);
    let boxes = [
        Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(50.0, 20.0)),
        Rect::from_min_size(Pos2::new(40.0, 0.0), Vec2::new(50.0, 20.0)),
    ];
    // At zoom 2 the first spans 100–200 across, the second 180–280.
    assert_eq!(hit(view, origin, Pos2::new(150.0, 10.0), boxes.into_iter()), Some(0));
    assert_eq!(hit(view, origin, Pos2::new(190.0, 10.0), boxes.into_iter()), Some(1), "overlapping: the top one");
    assert_eq!(hit(view, origin, Pos2::new(100.0, 0.0), boxes.into_iter()), Some(0), "its edge is in it");
    assert_eq!(hit(view, origin, Pos2::new(99.0, 10.0), boxes.into_iter()), None);
}

#[test]
fn fitted_content_is_centred_within_the_margin_and_not_past_its_most() {
    let mut view = Viewport::new(0.2..=2.5);
    let bounds = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(100.0, 50.0));
    let size = Vec2::new(400.0, 300.0);
    view.fit(bounds, size, Fit::Natural);
    assert_eq!(view.zoom, 1.0, "content looked at is not blown up");
    assert_eq!(view.to_screen(bounds.center(), Vec2::ZERO), Pos2::new(200.0, 150.0));
    view.fit(bounds, size, Fit::Fill);
    assert_eq!(view.zoom, 2.5, "a picture worked on may be, up to the most zoom");
    let large = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 100.0));
    view.fit(large, size, Fit::Natural);
    assert_eq!(view.zoom, (size.x - 2.0 * CANVAS_FIT_MARGIN) / 1000.0, "the margin from the look");
}

#[test]
fn a_canvas_fits_its_content_when_first_shown_and_does_what_is_asked_next_frame() {
    for theme in crate::testing::variants() {
        let palette = theme.palette();
        let ctx = theme.ctx();
        let mut canvas = Canvas::new(0.02..=64.0, Fit::Fill);
        let size = Vec2::new(2000.0, 1000.0);
        let mut view = None;
        let output = frame_ctx(&ctx, Vec::new(), |ui| view = Some(canvas.show(ui, size, true).1));
        let view = view.unwrap();
        assert!((view.content_rect().center() - view.rect.center()).length() < 0.01, "centred");
        assert!(view.content_rect().width() <= view.rect.width() - 2.0 * CANVAS_FIT_MARGIN + 0.01);
        assert!(
            output
                .shapes
                .iter()
                .any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == palette.canvas)),
            "on the canvas colour"
        );
        let zoom = canvas.zoom();
        canvas.apply(ZoomAsk::In);
        assert_eq!(canvas.zoom(), zoom, "not before the next frame");
        frame_ctx(&ctx, Vec::new(), |ui| {
            canvas.show(ui, size, true);
        });
        assert!((canvas.zoom() - zoom * ZOOM_STEP).abs() < 0.0001);
        canvas.set_view(1.0, Some(Pos2::new(100.0, 100.0)));
        let mut shown = None;
        frame_ctx(&ctx, Vec::new(), |ui| shown = Some(canvas.show(ui, size, true).1));
        let shown = shown.unwrap();
        assert_eq!(canvas.zoom(), 1.0);
        assert!((shown.to_screen(Pos2::new(100.0, 100.0)) - shown.rect.center()).length() < 0.01);
        assert_eq!(canvas.last(), Some(shown));
    }
}

#[test]
fn the_zoom_buttons_zoom_about_the_middle_and_ask_for_a_fit() {
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, (view, fit): &mut (Viewport, bool)| {
            ui.horizontal(|ui| {
                if let Some(ask) = zoom_buttons(ui, &bar(), Some(view.zoom)) {
                    *fit |= view.apply(ask, Vec2::new(400.0, 300.0));
                }
            });
        },
        (Viewport::new(0.2..=3.0), false),
    );
    let words = crate::words();
    harness.get_by_label(&words.text("trellis-view-zoom-in")).click();
    harness.run();
    assert_eq!(harness.state().0.zoom, 1.25);
    harness.get_by_label(&words.text("trellis-view-zoom-out")).click();
    harness.run();
    assert_eq!(harness.state().0.zoom, 1.0);
    assert!(!harness.state().1);
    harness.get_by_label(&words.text("trellis-view-fit")).click();
    harness.run();
    assert!(harness.state().1, "fitted when the canvas is next drawn");
    harness.get_by_label("100%").click();
    harness.run();
    assert_eq!(harness.state().0.zoom, 1.0);
}

#[test]
fn the_view_bar_holds_the_program_s_slots_either_side() {
    for theme in crate::testing::variants() {
        let ctx = theme.ctx();
        let mut canvas = Canvas::new(0.1..=8.0, Fit::Fill);
        let (mut leading, mut trailing) = (Rect::NOTHING, Rect::NOTHING);
        frame_ctx(&ctx, Vec::new(), |ui| {
            view_bar(
                ui,
                &mut canvas,
                &bar(),
                |ui| leading = ui.label("keys").rect,
                |ui| trailing = ui.label("opacity").rect,
            );
        });
        assert!(leading.right() < trailing.left(), "{leading:?} {trailing:?}");
        assert!(leading.left() < 50.0 && trailing.right() > 900.0);
    }
}

#[test]
fn a_label_reads_on_its_colour_and_is_padded_from_the_look() {
    for tint in [Color32::YELLOW, Color32::from_rgb(20, 40, 160), Color32::from_rgba_unmultiplied(0, 200, 0, 90)] {
        let ink = ink_on(tint);
        let other = if ink == Color32::BLACK { Color32::WHITE } else { Color32::BLACK };
        assert!(contrast_ratio(ink, tint.to_opaque()) >= contrast_ratio(other, tint.to_opaque()));
    }
    let ctx = themed(false);
    let mut chip = Rect::NOTHING;
    let anchor = Pos2::new(100.0, 100.0);
    frame_ctx(&ctx, Vec::new(), |ui| chip = label_chip(ui.painter(), anchor, "cat".into(), 14.0, Color32::RED));
    assert_eq!(chip.left_bottom(), anchor, "above its anchor");
    assert!(chip.height() > 2.0 * CANVAS_LABEL_PAD.y + 10.0);
}

#[test]
fn a_canvas_fits_small_content_by_its_fit_natural_at_its_size_fill_to_the_view() {
    let ctx = themed(false);
    let small = Vec2::new(40.0, 30.0);
    for (fit, natural) in [(Fit::Natural, true), (Fit::Fill, false)] {
        let mut canvas = Canvas::new(IMAGE_ZOOMS, fit);
        let mut view = None;
        frame_ctx(&ctx, Vec::new(), |ui| view = Some(canvas.show(ui, small, true).1));
        let view = view.unwrap();
        if natural {
            assert_eq!(canvas.zoom(), 1.0, "a picture looked at keeps its size");
        } else {
            let room = view.rect.size() - Vec2::splat(2.0 * CANVAS_FIT_MARGIN);
            assert!((canvas.zoom() - (room.x / small.x).min(room.y / small.y)).abs() < 1e-3, "blown up to the view");
        }
    }
    assert_eq!(Fit::Natural.most(0.5), 0.5, "never past the most zoom there is");
}
