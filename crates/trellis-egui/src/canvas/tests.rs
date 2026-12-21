//! The canvas: zooming about a point and within the zooms allowed, fitting, the mapping both
//! ways, what is asked done at the next frame, the zoom buttons clicked, labels that read on
//! any colour; in both themes, sized from the look.

use egui::{Color32, Pos2, Rect, Vec2};
use egui_kittest::kittest::Queryable;

use super::*;
use crate::look::ClassColour;
use crate::look::{CANVAS_FIT_MARGIN, CANVAS_LABEL_PAD, contrast_ratio};
use crate::look::{Ink, ink_on};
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
    let mut viewport = Viewport::new(0.2..=3.0);
    viewport.zoom = 2.0;
    let view =
        viewport.view(Rect::from_min_size(Pos2::new(100.0, 0.0), Vec2::new(400.0, 300.0)), Vec2::new(90.0, 20.0));
    let boxes = [
        Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(50.0, 20.0)),
        Rect::from_min_size(Pos2::new(40.0, 0.0), Vec2::new(50.0, 20.0)),
    ];
    // At zoom 2 the first spans 100–200 across, the second 180–280.
    assert_eq!(hit(view, Pos2::new(150.0, 10.0), boxes.into_iter()), Some(0));
    assert_eq!(hit(view, Pos2::new(190.0, 10.0), boxes.into_iter()), Some(1), "overlapping: the top one");
    assert_eq!(hit(view, Pos2::new(100.0, 0.0), boxes.into_iter()), Some(0), "its edge is in it");
    assert_eq!(hit(view, Pos2::new(99.0, 10.0), boxes.into_iter()), None);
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
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let mut canvas = Canvas::new(0.02..=64.0, Fit::Fill);
        let size = Vec2::new(2000.0, 1000.0);
        let mut view = None;
        let output = frame_ctx(&ctx, Vec::new(), |ui| view = Some(canvas.show(ui, size, Pan::Primary).view));
        let view = view.expect("the canvas is drawn in the frame");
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
            canvas.show(ui, size, Pan::Primary);
        });
        assert!((canvas.zoom() - zoom * ZOOM_STEP).abs() < 0.0001);
        canvas.set_view(1.0, Some(Pos2::new(100.0, 100.0)));
        let mut shown = None;
        frame_ctx(&ctx, Vec::new(), |ui| shown = Some(canvas.show(ui, size, Pan::Primary).view));
        let shown = shown.expect("the canvas is drawn in the frame");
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
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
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
#[expect(
    clippy::disallowed_methods,
    reason = "data colours a program gives a label, made from numbers as a program would"
)]
fn a_label_reads_on_its_colour_and_is_padded_from_the_look() {
    for tint in [Color32::YELLOW, Color32::from_rgb(20, 40, 160), Color32::from_rgba_unmultiplied(0, 200, 0, 90)] {
        let ink = ink_on(tint);
        let other = if ink == Color32::BLACK { Color32::WHITE } else { Color32::BLACK };
        assert!(contrast_ratio(ink, tint.to_opaque()) >= contrast_ratio(other, tint.to_opaque()));
    }
    let ctx = themed(false);
    let mut chip = Rect::NOTHING;
    let anchor = Pos2::new(100.0, 100.0);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        chip = paint_label_chip(ui.painter(), anchor, "cat", 14.0, Ink::Data(ClassColour::rgba(200, 40, 10, 90)));
    });
    assert_eq!(chip.left_bottom(), anchor, "above its anchor");
    let near = |[r, g, b, a]: [u8; 4]| r.abs_diff(200) <= 2 && g.abs_diff(40) <= 2 && b.abs_diff(10) <= 2 && a == 255;
    assert!(
        crate::testing::fills(&output.shapes).iter().any(|(_, fill)| near(fill.to_srgba_unmultiplied())),
        "the class's colour, made opaque"
    );
    assert!(chip.height() > 2.0 * CANVAS_LABEL_PAD.y + 10.0);
}

#[test]
fn a_canvas_fits_small_content_by_its_fit_natural_at_its_size_fill_to_the_view() {
    let ctx = themed(false);
    let small = Vec2::new(40.0, 30.0);
    for (fit, natural) in [(Fit::Natural, true), (Fit::Fill, false)] {
        let mut canvas = Canvas::new(IMAGE_ZOOMS, fit);
        let mut view = None;
        frame_ctx(&ctx, Vec::new(), |ui| view = Some(canvas.show(ui, small, Pan::Primary).view));
        let view = view.expect("the canvas is drawn in the frame");
        if natural {
            assert_eq!(canvas.zoom(), 1.0, "a picture looked at keeps its size");
        } else {
            let room = view.rect.size() - Vec2::splat(2.0 * CANVAS_FIT_MARGIN);
            assert!((canvas.zoom() - (room.x / small.x).min(room.y / small.y)).abs() < 1e-3, "blown up to the view");
        }
    }
    assert_eq!(Fit::Natural.most(0.5), 0.5, "never past the most zoom there is");
}

/// The navigator's ground has the corners of the picture laid on it, the picture reaching
/// them when its shape is the map's, so nothing of the ground shows past the picture's
/// square corners; in every theme.
#[test]
fn the_navigator_s_ground_has_the_corners_of_its_picture() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let mut canvas = Canvas::default();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            ui.allocate_ui(Vec2::new(400.0, 300.0), |ui| canvas.show(ui, Vec2::new(160.0, 90.0), Pan::Secondary));
            ui.allocate_ui(Vec2::new(200.0, 400.0), |ui| navigator(ui, &mut canvas, egui::TextureId::default()));
        });
        let painted = crate::testing::shapes(&output.shapes);
        let picture = painted
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                _ => None,
            })
            .expect("the navigator's picture");
        let ground = painted
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Rect(rect) if rect.fill == theme.palette().canvas && rect.rect == picture => {
                    Some(rect.corner_radius)
                }
                _ => None,
            })
            .expect("the navigator's ground under its picture");
        assert_eq!(ground, egui::CornerRadius::ZERO, "{theme:?}: the picture's square corners");
    }
}

/// The wheel's scroll of `delta` points down the page (negative scrolls down, zooms out).
fn wheel(delta: f32) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, delta),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A page in a scroll area: a strip, a canvas 200 points tall, a long strip; the canvas and
/// how far the page has scrolled.
struct Page {
    canvas: Canvas,
    offset: f32,
}

/// The page in a harness 400 × 300, a 60th of a second a step (two clicks make a double click).
fn page() -> egui_kittest::Harness<'static, Page> {
    let mut harness =
        egui_kittest::Harness::builder().with_size(Vec2::new(400.0, 300.0)).with_step_dt(1.0 / 60.0).build_ui_state(
            |ui, page: &mut Page| {
                let output = egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.allocate_space(Vec2::new(ui.available_width(), 100.0));
                    ui.allocate_ui(Vec2::new(ui.available_width(), 200.0), |ui| {
                        page.canvas.show(ui, Vec2::new(200.0, 100.0), Pan::Primary);
                    });
                    ui.allocate_space(Vec2::new(ui.available_width(), 600.0));
                });
                page.offset = output.state.offset.y;
            },
            Page { canvas: Canvas::new(IMAGE_ZOOMS, Fit::Natural), offset: 0.0 },
        );
    harness.run_steps(2);
    harness
}

/// A double click of the primary button at `at`.
fn double_click(harness: &mut egui_kittest::Harness<'static, Page>, at: Pos2) {
    for pressed in [true, false, true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
}

#[test]
fn the_wheel_and_a_pinch_zoom_a_canvas_in_a_scroll_area_and_the_page_stays() {
    let mut harness = page();
    let fitted = harness.state().canvas.zoom();
    let over = Pos2::new(150.0, 180.0);
    harness.hover_at(over);
    harness.event(wheel(-120.0));
    // egui spreads a wheel's scroll over several frames: let it settle.
    harness.run_steps(60);
    let wheeled = harness.state().canvas.zoom();
    assert!(wheeled < fitted, "zoomed out: {fitted} → {wheeled}");
    assert_eq!(harness.state().offset, 0.0, "the page does not scroll under the canvas");
    let under = harness.state().canvas.last().map(|view| view.to_content(over));
    harness.event(egui::Event::Zoom(2.0));
    harness.run_steps(2);
    assert!((harness.state().canvas.zoom() - wheeled * 2.0).abs() < 1e-4, "a pinch zooms as much");
    let kept = harness.state().canvas.last().map(|view| view.to_content(over));
    assert!(under.zip(kept).is_some_and(|(under, kept)| under.distance(kept) < 0.01), "about the pointer");
    double_click(&mut harness, over);
    harness.run_steps(2);
    assert_eq!(harness.state().canvas.zoom(), fitted, "a double click fits again");
    harness.hover_at(Pos2::new(150.0, 50.0));
    harness.event(wheel(-120.0));
    harness.run_steps(60);
    assert!(harness.state().offset > 0.0, "off the canvas the page scrolls");
}

#[test]
fn a_diagram_s_canvas_zooms_with_the_wheel_and_a_pinch() {
    let mut harness = egui_kittest::Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(
        |ui, canvas: &mut Canvas| {
            canvas.show(ui, Vec2::new(100.0, 50.0), Pan::None);
        },
        Canvas::new(0.1..=10.0, Fit::Natural),
    );
    harness.run();
    let over = Pos2::new(100.0, 100.0);
    let content = |canvas: &Canvas| canvas.last().map_or(Pos2::ZERO, |view| view.to_content(over));
    let under = content(harness.state());
    harness.hover_at(over);
    harness.event(egui::Event::Zoom(2.0));
    harness.run_steps(2);
    assert_eq!(harness.state().zoom(), 2.0);
    assert!((content(harness.state()) - under).length() < 1e-3, "about the pointer");
    harness.event(wheel(120.0));
    harness.run_steps(60);
    assert!(harness.state().zoom() > 2.0, "the wheel up zooms in");
}

/// `canvas` shown for content `size` with `pan` in a frame of `events`: the frame's view.
fn shown(ctx: &egui::Context, canvas: &mut Canvas, size: Vec2, pan: Pan, events: Vec<egui::Event>) -> View {
    let mut view = None;
    frame_ctx(ctx, events, |ui| view = Some(canvas.show(ui, size, pan).view));
    view.expect("the canvas is drawn in the frame")
}

/// A left drag pans a canvas only when its [`Pan`] says so.
#[test]
fn a_canvas_pans_with_the_left_button_only_as_its_pan_says() {
    for (pan, moves) in [(Pan::Primary, true), (Pan::Secondary, false), (Pan::None, false)] {
        let ctx = themed(false);
        let mut canvas = Canvas::new(IMAGE_ZOOMS, Fit::Natural);
        let size = Vec2::new(200.0, 100.0);
        let before = shown(&ctx, &mut canvas, size, pan, Vec::new());
        let from = before.rect.center();
        let (half, to) = (from + Vec2::new(20.0, 0.0), from + Vec2::new(40.0, 0.0));
        let drag = [
            egui::Event::PointerMoved(from),
            crate::testing::pointer(from, true),
            egui::Event::PointerMoved(half),
            egui::Event::PointerMoved(to),
            crate::testing::pointer(to, false),
        ];
        for event in drag {
            shown(&ctx, &mut canvas, size, pan, vec![event]);
        }
        let after = shown(&ctx, &mut canvas, size, pan, Vec::new());
        assert_eq!(after.origin != before.origin, moves, "{pan:?}");
    }
}

/// A diagram's canvas ([`Pan::None`]) is panned and fitted by its program: its content growing
/// does not fit it again, [`Canvas::pan_by`] moves it and [`Canvas::fit_to`] fits a part of it
/// wherever it is.
#[test]
fn a_diagram_s_canvas_is_panned_and_fitted_by_its_program() {
    let ctx = themed(false);
    let mut canvas = Canvas::new(0.2..=2.0, Fit::Natural);
    let first = shown(&ctx, &mut canvas, Vec2::new(200.0, 100.0), Pan::None, Vec::new());
    let grown = Vec2::new(2000.0, 1000.0);
    let after = shown(&ctx, &mut canvas, grown, Pan::None, Vec::new());
    assert_eq!((after.origin, after.zoom), (first.origin, first.zoom), "not fitted again");
    canvas.pan_by(Vec2::new(30.0, -10.0));
    let panned = shown(&ctx, &mut canvas, grown, Pan::None, Vec::new());
    assert_eq!(panned.origin, first.origin + Vec2::new(30.0, -10.0));
    let boxes = Rect::from_min_size(Pos2::new(-500.0, -200.0), Vec2::new(1000.0, 400.0));
    canvas.fit_to(boxes);
    let fitted = shown(&ctx, &mut canvas, grown, Pan::None, Vec::new());
    let placed = fitted.rect_to_screen(boxes);
    assert!((placed.center() - fitted.rect.center()).length() < 0.01, "centred");
    assert!(placed.width() <= fitted.rect.width() - 2.0 * CANVAS_FIT_MARGIN + 0.01);
}

#[test]
fn the_zoom_buttons_mean_the_same_to_a_viewport_and_a_canvas() {
    let ctx = themed(false);
    let size = Vec2::new(2000.0, 1000.0);
    let mut canvas = Canvas::new(IMAGE_ZOOMS, Fit::Fill);
    let mut shown = None;
    frame_ctx(&ctx, Vec::new(), |ui| shown = Some(canvas.show(ui, size, Pan::Primary).view));
    canvas.set_view(0.5, Some(Pos2::new(300.0, 200.0)));
    frame_ctx(&ctx, Vec::new(), |ui| shown = Some(canvas.show(ui, size, Pan::Primary).view));
    let before = shown.expect("the canvas is drawn in the frame");
    let middle = before.to_content(before.rect.center());
    // A viewport where the canvas is, asked the same.
    let mut viewport = Viewport::new(IMAGE_ZOOMS).with_pan(before.origin - before.rect.min);
    viewport.zoom = before.zoom;
    assert!(!viewport.apply(ZoomAsk::Actual, before.rect.size()));
    canvas.apply(ZoomAsk::Actual);
    frame_ctx(&ctx, Vec::new(), |ui| shown = Some(canvas.show(ui, size, Pan::Primary).view));
    let after = shown.expect("the canvas is drawn in the frame");
    assert_eq!(after.zoom, 1.0);
    assert!((after.to_content(after.rect.center()) - middle).length() < 0.01, "what was in the middle stays");
    assert_eq!(viewport.zoom, 1.0);
    let done = viewport.view(after.rect, size);
    assert!((done.origin - after.origin).length() < 0.01, "the viewport does the same");
}

#[test]
fn a_fitted_view_holds_content_whole_and_maps_both_ways() {
    let rect = Rect::from_min_size(Pos2::new(10.0, 5.0), Vec2::new(100.0, 80.0));
    let view = View::fitted(rect, Vec2::new(200.0, 100.0));
    assert_eq!(view.zoom, 0.5);
    assert_eq!(view.content_rect(), Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 50.0)));
    let point = Pos2::new(37.0, 81.0);
    assert!((view.to_content(view.to_screen(point)) - point).length() < 1e-4);
    assert_eq!(view.to_content_clamped(Pos2::new(0.0, 200.0)), Pos2::new(0.0, 100.0), "held inside");
}

#[test]
fn the_standard_bar_has_the_icon_set_s_zoom_icons_and_the_standard_keys() {
    let bar = ViewBar::standard();
    let words = |id: &str| crate::words().text(id);
    assert_eq!(bar.zoom_in.keys, Some(crate::shortcuts::keys_text(&ZOOM_IN, words)));
    assert_eq!(bar.zoom_out.keys, Some(crate::shortcuts::keys_text(&ZOOM_OUT, words)));
    assert_eq!(bar.fit.keys, Some(crate::shortcuts::keys_text(&ZOOM_FIT, words)));
    assert_eq!(format!("{:?}", bar.zoom_in.icon), format!("{:?}", egui::ImageSource::from(crate::icons::Icon::ZoomIn)));
    for shortcut in [&ZOOM_IN, &ZOOM_OUT, &ZOOM_FIT] {
        assert!(!crate::words().text(shortcut.action).starts_with("trellis-"), "{} has words", shortcut.action);
    }
}

/// The awkward numbers a program may hand a canvas: NaN, the infinities, ends out of order,
/// negatives, subnormals and the largest `f32`.
const AWKWARD: [f32; 9] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0, 1e-45, 5.0, f32::MAX, -f32::MAX];

/// Whatever the zooms given, a viewport has ordered, positive and finite zooms and a zoom
/// within them; zooming, fitting and mapping it never panic.
#[test]
fn any_zooms_given_make_a_usable_viewport() {
    for (start, end) in AWKWARD.iter().flat_map(|a| AWKWARD.iter().map(move |b| (*a, *b))) {
        for viewport in [Viewport::new(start..=end), Canvas::new(start..=end, Fit::Fill).viewport] {
            let (least, most) = (*viewport.zooms().start(), *viewport.zooms().end());
            assert!(least > 0.0 && least <= most && most.is_finite(), "{start}..={end}: {least}..={most}");
            assert!(viewport.zoom >= least && viewport.zoom <= most, "{start}..={end}: zoom {}", viewport.zoom);
            let mut moved = viewport;
            moved.zoom_by(f32::NAN, Vec2::splat(10.0));
            assert!(moved.zoom >= least && moved.zoom <= most, "{start}..={end}: zoom by NaN");
        }
    }
    let one = Viewport::new(5.0..=1.0);
    assert_eq!(one.zooms(), 1.0..=5.0, "ends in either order");
    assert_eq!(Viewport::new(f32::NAN..=2.0).zooms(), 2.0..=2.0, "a NaN end gives way to the other");
    assert_eq!(Viewport::new(f32::NAN..=f32::NAN).zooms(), 1.0..=1.0, "no end at all: zoom 1");
}

/// Whatever the content's size and the point, a point held on the content is finite and
/// inside it; a negative or NaN size counts as none.
#[test]
fn a_point_is_held_on_any_content_without_panicking() {
    for (width, height) in AWKWARD.iter().flat_map(|a| AWKWARD.iter().map(move |b| (*a, *b))) {
        for (x, y) in AWKWARD.iter().flat_map(|a| AWKWARD.iter().map(move |b| (*a, *b))) {
            let view = View {
                rect: Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0)),
                zoom: 1.0,
                origin: Pos2::ZERO,
                size: Vec2::new(width, height),
            };
            let held = view.clamp(Pos2::new(x, y));
            let extent = Vec2::new(width.max(0.0), height.max(0.0));
            assert!(!held.x.is_nan() && !held.y.is_nan(), "{x},{y} on {width}x{height}: {held:?}");
            assert!(held.x >= 0.0 && held.x <= extent.x && held.y >= 0.0 && held.y <= extent.y, "{held:?}");
            let _ = view.to_content_clamped(Pos2::new(x, y));
        }
    }
    let view = View::fitted(Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0)), Vec2::new(-5.0, f32::NAN));
    assert_eq!(view.clamp(Pos2::new(3.0, 4.0)), Pos2::ZERO, "no content: its origin");
}

/// Text on the content grows and shrinks with the zoom from the look's size, held where a
/// glyph is still drawn and still fits the atlas; the view's font is that size.
#[test]
fn text_on_the_content_is_the_look_s_size_times_the_zoom_within_bounds() {
    use crate::look::{BODY_SIZE, CANVAS_TEXT_MAX_SIZE, CANVAS_TEXT_MIN_SIZE, SMALL_SIZE};
    assert_eq!(zoomed_size(SMALL_SIZE, 1.0), SMALL_SIZE);
    assert_eq!(zoomed_size(BODY_SIZE, 2.0), 2.0 * BODY_SIZE);
    assert_eq!(zoomed_size(BODY_SIZE, 0.01), CANVAS_TEXT_MIN_SIZE);
    assert_eq!(zoomed_size(BODY_SIZE, 64.0), CANVAS_TEXT_MAX_SIZE);
    assert_eq!(zoomed_size(BODY_SIZE, f32::NAN), CANVAS_TEXT_MIN_SIZE);
    let mut viewport = Viewport::new(IMAGE_ZOOMS);
    viewport.zoom_by(1.5, Vec2::ZERO);
    let view = viewport.view(Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0)), Vec2::splat(50.0));
    assert_eq!(view.font(SMALL_SIZE), egui::FontId::proportional(1.5 * SMALL_SIZE));
}

/// Space held is the canvas's pan only while keys reach it: not while a text field has the
/// keyboard (it is typing), nor under a modal or while a popup is open.
#[test]
fn space_held_pans_only_while_keys_reach_the_canvas() {
    #[derive(Clone, Copy, Debug)]
    enum Over {
        Nothing,
        Field,
        Modal,
        Popup,
    }
    let space = egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for over in [Over::Nothing, Over::Field, Over::Modal, Over::Popup] {
        let ctx = themed(false);
        let mut text = String::new();
        let mut held = false;
        for events in [Vec::new(), Vec::new(), vec![space.clone()], Vec::new()] {
            frame_ctx(&ctx, events, |ui| {
                match over {
                    Over::Field => ui.text_edit_singleline(&mut text).request_focus(),
                    Over::Popup => egui::Popup::open_id(ui.ctx(), egui::Id::new("a-popup")),
                    Over::Nothing | Over::Modal => {}
                }
                held = Canvas::space_held(ui);
                if let Over::Modal = over {
                    egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
                }
            });
        }
        assert!(ctx.input(|input| input.key_down(egui::Key::Space)), "{over:?}: Space is down");
        assert_eq!(held, matches!(over, Over::Nothing), "{over:?}");
    }
}

/// One frame of `canvas` over the whole screen, enabled `on`, with `events`: what it painted,
/// its area and its view.
fn canvas_frame(
    ctx: &egui::Context,
    on: bool,
    canvas: &mut Canvas,
    events: Vec<egui::Event>,
) -> (egui::FullOutput, Rect, View) {
    let mut view = None;
    let output = frame_ctx(ctx, events, |ui| {
        let shown = crate::layout::enabled(ui, on, |ui| canvas.show(ui, Vec2::new(400.0, 300.0), Pan::Primary));
        view = Some((shown.inner.response.rect, shown.inner.view));
    });
    let (whole, view) = view.expect("shown");
    (output, whole, view)
}

/// Disabled, a canvas takes no drag: the view stays where it was. Under high contrast its edge
/// is dashed in the look's disabled colour and its view sits inside the edge, so what is drawn
/// in the view leaves the edge whole; elsewhere the view is the whole area, as enabled.
#[test]
fn a_disabled_canvas_takes_no_drag_and_keeps_its_edge_clear() {
    for theme in crate::look::Theme::ALL {
        for on in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            let mut canvas = Canvas::default();
            let (_, _, before) = canvas_frame(&ctx, on, &mut canvas, Vec::new());
            let at = before.rect.center();
            let to = at + Vec2::new(40.0, 20.0);
            canvas_frame(&ctx, on, &mut canvas, vec![egui::Event::PointerMoved(at), crate::testing::pointer(at, true)]);
            canvas_frame(&ctx, on, &mut canvas, vec![egui::Event::PointerMoved(to)]);
            let (output, whole, after) = canvas_frame(&ctx, on, &mut canvas, vec![crate::testing::pointer(to, false)]);
            let moved = (after.origin - before.origin).length() > 1.0;
            assert_eq!(moved, on, "{} enabled {on}: panned", theme.label());
            let style = theme.palette().disabled_style().filter(|_| !on);
            let inside = style.map_or(whole, |_| whole.shrink(crate::look::DISABLED_EDGE_WIDTH));
            assert_eq!(after.rect, inside, "{} enabled {on}", theme.label());
            let dashed = crate::testing::shapes(&output.shapes).into_iter().any(|shape| {
                matches!(shape, egui::Shape::LineSegment { stroke, .. }
                    if style.is_some_and(|style| stroke.color == style.border))
            });
            assert_eq!(dashed, style.is_some(), "{} enabled {on}: the dashed edge", theme.label());
        }
    }
}
