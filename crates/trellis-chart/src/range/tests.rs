//! A range picker in a harness: every theme, the look's sizes, dragging an edge and the band,
//! staying inside the values, the double click and Home resets, the keys, hovering, disabled,
//! no values, and AccessKit.

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use trellis_egui::look::chart::{
    CHART_LINE_WIDTH, CHART_RANGE_EDGE_ACTIVE_WIDTH, CHART_RANGE_HANDLE, CHART_RANGE_HISTOGRAM,
};
use trellis_egui::look::data_colour;
use trellis_egui::look::{Look, Theme};
use trellis_egui::testing;

use super::RangePicker;
use trellis_colormap::ValueHistogram;

/// What the harness keeps: the range, what the picker said last, and whether it is enabled.
struct Picked {
    range: (f64, f64),
    changed: bool,
    /// Whether the picker's `Response::changed()` said so on any frame.
    response_changed: bool,
    committed: bool,
    reset: bool,
    rect: egui::Rect,
    enabled: bool,
}

/// 0 to 1000 in steps of ten, a bump around 300.
fn values() -> Vec<f64> {
    let mut values: Vec<f64> = (0..=100).map(|i| f64::from(i) * 10.0).collect();
    values.extend((0..200).map(|i| 280.0 + f64::from(i % 40)));
    values
}

fn harness(histogram: &ValueHistogram, look: Look, dark: bool, enabled: bool) -> Harness<'_, Picked> {
    let start = Picked {
        range: (200.0, 600.0),
        changed: false,
        response_changed: false,
        committed: false,
        reset: false,
        rect: egui::Rect::NOTHING,
        enabled,
    };
    let mut harness = Harness::builder().with_size(Vec2::new(420.0, 160.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, picked: &mut Picked| {
            if !picked.enabled {
                ui.disable();
            }
            let mut range = picked.range;
            let out = RangePicker::new(histogram).reset_to((100.0, 900.0)).show(ui, "range", &mut range);
            picked.range = range;
            picked.changed |= out.changed;
            picked.response_changed |= out.response.changed();
            picked.committed |= out.committed;
            picked.reset |= out.reset;
            picked.rect = out.response.rect;
        },
        start,
    );
    Theme { look, dark }.install(&harness.ctx);
    harness.run_steps(3);
    harness
}

/// The x of `value` on the picker's axis (0 to 1000).
fn x_of(harness: &Harness<'_, Picked>, value: f64) -> f32 {
    let rect = harness.state().rect;
    rect.left() + (value / 1000.0) as f32 * rect.width()
}

/// A point on the histogram at `value`.
fn at(harness: &Harness<'_, Picked>, value: f64) -> Pos2 {
    Pos2::new(x_of(harness, value), harness.state().rect.top() + CHART_RANGE_HISTOGRAM / 2.0)
}

fn button(harness: &mut Harness<'_, Picked>, pos: Pos2, pressed: bool) {
    harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    harness.step();
}

/// Drag from `from` to `to` in a few moves, then let go.
fn drag(harness: &mut Harness<'_, Picked>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.step();
    button(harness, from, true);
    for k in 1..=4 {
        harness.hover_at(from + (to - from) * k as f32 / 4.0);
        harness.step();
    }
    button(harness, to, false);
    harness.run_steps(2);
}

/// Press and release `key` with `modifiers`, then let the picker answer.
fn press<State>(harness: &mut Harness<'_, State>, key: egui::Key, modifiers: Modifiers) {
    harness.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    harness.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    harness.run_steps(2);
}

fn close(found: (f64, f64), wanted: (f64, f64), within: f64) -> bool {
    (found.0 - wanted.0).abs() <= within && (found.1 - wanted.1).abs() <= within
}

/// In every theme: the histogram's ground is the plot's opaque colour, the look's height; the
/// edges are the accent, the look's width, with tabs of the look's size.
#[test]
fn every_theme_draws_the_histogram_edges_and_bar() {
    let histogram = ValueHistogram::new(&values());
    for theme in Theme::ALL {
        let Theme { look, dark } = theme;
        let harness = harness(&histogram, look, dark, true);
        let palette = theme.palette();
        let plot = palette.chart().plot;
        assert_eq!(plot.a(), 255, "{look:?} {dark}");
        let shapes = testing::shapes(&harness.output().shapes);
        let ground = shapes.iter().any(|shape| {
            matches!(shape, Shape::Rect(rect) if rect.fill == plot && rect.rect.height() == CHART_RANGE_HISTOGRAM)
        });
        assert!(ground, "{look:?} {dark}");
        let edges = shapes
            .iter()
            .filter(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.color == palette.accent_ink && stroke.width == CHART_LINE_WIDTH))
            .count();
        assert_eq!(edges, 2, "{look:?} {dark}");
        let tab = Vec2::new(CHART_RANGE_HANDLE[0], CHART_RANGE_HANDLE[1]);
        let tabs = shapes
            .iter()
            .filter(
                |shape| matches!(shape, Shape::Rect(rect) if rect.fill == palette.accent_ink && rect.rect.size() == tab),
            )
            .count();
        assert_eq!(tabs, 2, "{look:?} {dark}");
        assert!(harness.query_by_label("200").is_none(), "numbers are painted, not widgets");
    }
}

/// Dragging the low edge moves the low end only, committed when let go.
#[test]
fn dragging_an_edge_moves_that_end() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::STANDARD, false, true);
    let (from, to) = (at(&harness, 200.0), at(&harness, 300.0));
    drag(&mut harness, from, to);
    let picked = harness.state();
    assert!(close(picked.range, (300.0, 600.0), 3.0), "{:?}", picked.range);
    assert!(picked.changed && picked.committed && !picked.reset);
    assert!(picked.response_changed, "the response says it changed too");
}

/// Dragging the band moves both ends with the width kept; pushed past the end, it stops there.
#[test]
fn dragging_the_band_moves_both_and_stays_inside() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::GLASS, true, true);
    let (from, to) = (at(&harness, 400.0), at(&harness, 500.0));
    drag(&mut harness, from, to);
    let range = harness.state().range;
    assert!(close(range, (300.0, 700.0), 3.0), "{range:?}");
    let (from, to) = (at(&harness, 500.0), at(&harness, 1500.0));
    drag(&mut harness, from, to);
    let range = harness.state().range;
    assert!(close(range, (600.0, 1000.0), 1e-9), "{range:?}");
    let (from, to) = (at(&harness, 800.0), Pos2::new(0.0, at(&harness, 0.0).y));
    drag(&mut harness, from, to);
    assert!(close(harness.state().range, (0.0, 400.0), 1e-9), "{:?}", harness.state().range);
}

/// A double click resets the range to the one given.
#[test]
fn a_double_click_resets() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::HIGH_CONTRAST, false, true);
    let pos = at(&harness, 400.0);
    for pressed in [true, false, true, false] {
        button(&mut harness, pos, pressed);
    }
    harness.run_steps(2);
    let picked = harness.state();
    assert_eq!(picked.range, (100.0, 900.0));
    assert!(picked.reset && picked.committed);
}

/// Focused, Left and Right move the range a hundredth of the span, Shift narrows and widens,
/// Ctrl takes larger steps, Home resets; Tab is not kept.
#[test]
fn keys_move_widen_and_reset() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::STANDARD, true, true);
    harness.get_by_label("Display range").focus();
    harness.run_steps(1);
    press(&mut harness, egui::Key::ArrowRight, Modifiers::NONE);
    assert!(close(harness.state().range, (210.0, 610.0), 1e-9), "{:?}", harness.state().range);
    assert!(harness.state().committed);
    press(&mut harness, egui::Key::ArrowLeft, Modifiers::COMMAND);
    assert!(close(harness.state().range, (110.0, 510.0), 1e-9), "{:?}", harness.state().range);
    press(&mut harness, egui::Key::ArrowRight, Modifiers::SHIFT);
    assert!(close(harness.state().range, (100.0, 520.0), 1e-9), "{:?}", harness.state().range);
    press(&mut harness, egui::Key::ArrowLeft, Modifiers::SHIFT);
    assert!(close(harness.state().range, (110.0, 510.0), 1e-9), "{:?}", harness.state().range);
    press(&mut harness, egui::Key::Home, Modifiers::NONE);
    assert_eq!(harness.state().range, (100.0, 900.0));
    assert!(harness.state().reset);
    let picker = harness.get_by_label("Display range");
    assert!(picker.accesskit_node().is_focused());
}

/// Hovering the band lights it (the accent's soft fill) and both edges.
#[test]
fn hovering_lights_the_part_a_drag_takes() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::STANDARD, false, true);
    let palette = Look::STANDARD.palette(false);
    let pos = at(&harness, 400.0);
    harness.hover_at(pos);
    harness.run_steps(2);
    let shapes = testing::shapes(&harness.output().shapes);
    assert!(shapes.iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == palette.accent_soft)));
    let lit = shapes
        .iter()
        .filter(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.width == CHART_RANGE_EDGE_ACTIVE_WIDTH && stroke.color == palette.text))
        .count();
    assert_eq!(lit, 2);
    let pos = at(&harness, 600.0);
    harness.hover_at(pos);
    harness.run_steps(2);
    let shapes = testing::shapes(&harness.output().shapes);
    assert!(!shapes.iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == palette.accent_soft)));
}

/// Disabled, a drag changes nothing.
#[test]
fn disabled_it_does_not_move() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = harness(&histogram, Look::STANDARD, false, false);
    let (from, to) = (at(&harness, 400.0), at(&harness, 500.0));
    drag(&mut harness, from, to);
    let picked = harness.state();
    assert_eq!(picked.range, (200.0, 600.0));
    assert!(!picked.changed && !picked.committed && !picked.response_changed);
}

/// Disabled, the picker answers no pointer in any theme: under it nothing lights. Under high
/// contrast the histogram's edge is dashed and the range's edges are in the look's disabled
/// colour; elsewhere they are the accent, egui's fade of the disabled `Ui` the only one.
#[test]
fn disabled_it_is_drawn_in_the_disabled_style_under_high_contrast() {
    let histogram = ValueHistogram::new(&values());
    for theme in Theme::ALL {
        let mut harness = harness(&histogram, theme.look, theme.dark, false);
        let palette = theme.palette();
        harness.hover_at(at(&harness, 400.0));
        harness.run_steps(2);
        let shapes = testing::shapes(&harness.output().shapes);
        let segments = |colour: egui::Color32| {
            shapes
                .iter()
                .filter(|shape| matches!(shape, Shape::LineSegment { stroke, .. } if stroke.color == colour))
                .count()
        };
        let lit = shapes.iter().any(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == palette.accent_soft));
        assert!(!lit, "{}: nothing lights", theme.label());
        let faded = palette.accent_ink.gamma_multiply(palette.disabled_alpha());
        match palette.disabled_style() {
            Some(style) => {
                assert!(segments(style.border) > 8, "{}: the dashed edge", theme.label());
                assert_eq!(segments(palette.accent_ink), 0, "{}: no accent edge", theme.label());
            }
            None => assert_eq!(segments(faded), 2, "{}: the accent's edges, faded once", theme.label()),
        }
    }
}

/// The bar past the range's edges takes the picture's under and over colours when the shading
/// has them, as the picture shows the values there; the map's ends when it has none.
#[test]
fn the_bar_past_the_edges_takes_the_under_and_over_colours() {
    use trellis_colormap::{Colormap, Shading};
    let histogram = ValueHistogram::new(&values());
    let (under, over) = ([0, 0, 255, 255], [255, 0, 0, 255]);
    let fills = |shading: Shading| {
        let mut harness = Harness::builder().with_size(Vec2::new(420.0, 160.0)).build_ui_state(
            |ui, range: &mut (f64, f64)| {
                let _ = RangePicker::new(&histogram).colormap(shading).show(ui, "range", range);
            },
            (200.0, 600.0),
        );
        harness.run_steps(2);
        testing::shapes(&harness.output().shapes)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) => Some(rect.fill),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let marked = Shading::new(Colormap::Viridis).past(Some(under), Some(over));
    let found = fills(marked);
    for colour in [under, over] {
        assert!(found.contains(&data_colour(colour)), "{colour:?} past an edge");
    }
    let plain = fills(Shading::new(Colormap::Viridis).reversed(true));
    let ends = [Colormap::Viridis.sample(1.0), Colormap::Viridis.sample(0.0)];
    for [r, g, b] in ends {
        assert!(plain.contains(&data_colour([r, g, b, 255])), "the reversed map's ends past the edges");
    }
    assert!(!plain.contains(&data_colour(under)));
}

/// With no value it says so and changes nothing.
#[test]
fn no_values_are_said() {
    let histogram = ValueHistogram::new(&[f64::NAN]);
    let harness = harness(&histogram, Look::STANDARD, false, true);
    assert_eq!(harness.state().range, (200.0, 600.0));
    let found = testing::shapes(&harness.output().shapes).iter().any(|shape| match shape {
        Shape::Text(text) => text.galley.text().contains("No values"),
        _ => false,
    });
    assert!(found);
}

/// One value still has an axis around it and a range that can be moved.
#[test]
fn one_value_still_has_a_range() {
    let histogram = ValueHistogram::new(&[7.0, 7.0, 7.0]);
    let mut harness = harness(&histogram, Look::STANDARD, false, true);
    harness.state_mut().range = (7.0, 7.0);
    harness.get_by_label("Display range").focus();
    harness.run_steps(1);
    press(&mut harness, egui::Key::ArrowRight, Modifiers::SHIFT);
    let (low, high) = harness.state().range;
    assert!(low < 7.0 && high > 7.0 && low >= 6.5 && high <= 7.5, "{low}..{high}");
}

/// For AccessKit it is a slider named "Display range", its value the range, described by how
/// to use it.
#[test]
fn it_is_a_named_slider() {
    let histogram = ValueHistogram::new(&values());
    let harness = harness(&histogram, Look::STANDARD, false, true);
    let node = harness.get_by_label("Display range");
    assert_eq!(node.accesskit_node().role(), Role::Slider);
    assert_eq!(node.accesskit_node().value().as_deref(), Some("200 to 600"));
    let description = node.accesskit_node().description().unwrap_or_default().to_owned();
    assert!(description.contains("double-click"), "{description}");
}

/// Focused, the picker shows exactly one focus ring in every theme (the look's own under high
/// contrast).
#[test]
fn a_focused_picker_has_one_ring_in_every_theme() {
    let histogram = ValueHistogram::new(&values());
    for theme in Theme::ALL {
        let mut harness = harness(&histogram, theme.look, theme.dark, true);
        harness.get_by_label("Display range").focus();
        harness.run_steps(2);
        let ring = theme.palette().focus_ring();
        let rings = testing::shapes(&harness.output().shapes)
            .into_iter()
            .filter(|shape| matches!(shape, Shape::Rect(rect) if rect.stroke == ring))
            .count();
        assert_eq!(rings, 1, "{theme:?}");
    }
}

/// A picker between two buttons over `values`, its range starting at `start`, focused.
fn between_buttons(histogram: &ValueHistogram, start: (f64, f64)) -> Harness<'_, (f64, f64)> {
    let mut harness = Harness::builder().with_size(Vec2::new(420.0, 240.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, range: &mut (f64, f64)| {
            let _ = trellis_egui::controls::secondary_button(ui, "Before");
            let _ = RangePicker::new(histogram).show(ui, "range", range);
            let _ = trellis_egui::controls::secondary_button(ui, "After");
        },
        start,
    );
    Theme { look: Look::STANDARD, dark: false }.install(&harness.ctx);
    harness.run_steps(3);
    harness.get_by_label("Display range").focus();
    // A frame to take the focus, one to keep the keys it holds.
    harness.run_steps(2);
    harness
}

/// The four arrows stay with a focused picker, as its documentation says: Up and Down move
/// neither the focus nor the range.
#[test]
fn the_arrows_stay_with_the_picker() {
    let histogram = ValueHistogram::new(&values());
    let mut harness = between_buttons(&histogram, (200.0, 600.0));
    for key in [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::ArrowDown] {
        press(&mut harness, key, Modifiers::NONE);
        assert!(harness.get_by_label("Display range").accesskit_node().is_focused(), "{key:?} moved the focus");
        assert_eq!(*harness.state(), (200.0, 600.0), "{key:?} moved the range");
    }
    press(&mut harness, egui::Key::Tab, Modifiers::NONE);
    assert!(!harness.get_by_label("Display range").accesskit_node().is_focused(), "Tab moves on");
}

/// A focused picker keeps its range while a popup is open (the popup takes the keys first)
/// and under a modal (which holds the keyboard). With neither, the keys move it again.
#[test]
fn a_picker_under_a_popup_or_a_modal_answers_no_key() {
    let histogram = ValueHistogram::new(&values());
    for modal in [false, true] {
        let mut harness =
            Harness::builder().with_size(Vec2::new(420.0, 240.0)).with_step_dt(1.0 / 60.0).build_ui_state(
                |ui, (range, over): &mut ((f64, f64), bool)| {
                    let _ = RangePicker::new(&histogram).show(ui, "range", range);
                    match *over {
                        true if modal => {
                            egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
                        }
                        true => egui::Popup::open_id(ui.ctx(), egui::Id::new("a-popup")),
                        false => {}
                    }
                },
                ((200.0, 600.0), false),
            );
        Theme { look: Look::STANDARD, dark: false }.install(&harness.ctx);
        harness.run_steps(3);
        harness.get_by_label("Display range").focus();
        harness.run_steps(2);
        harness.state_mut().1 = true;
        harness.run_steps(2);
        for key in [egui::Key::ArrowRight, egui::Key::ArrowLeft, egui::Key::Home] {
            press(&mut harness, key, Modifiers::NONE);
            assert_eq!(harness.state().0, (200.0, 600.0), "modal={modal}: {key:?}");
        }
        harness.state_mut().1 = false;
        harness.run_steps(2);
        harness.get_by_label("Display range").focus();
        harness.run_steps(2);
        press(&mut harness, egui::Key::ArrowRight, Modifiers::NONE);
        assert!(close(harness.state().0, (210.0, 610.0), 1e-9), "modal={modal}: {:?}", harness.state().0);
    }
}

/// Over values as far apart as the finite numbers go, every key and drag leaves a finite,
/// ordered range inside the values, and the picker paints no NaN.
#[test]
fn a_span_past_the_largest_f64_keeps_a_finite_range() {
    let huge = [
        vec![-f64::MAX, f64::MAX],
        vec![-f64::MAX, 0.0, f64::MAX / 2.0],
        vec![f64::MIN_POSITIVE, f64::MAX],
        vec![-5e-324, 5e-324],
    ];
    let keys = [
        (egui::Key::ArrowRight, Modifiers::NONE),
        (egui::Key::ArrowLeft, Modifiers::COMMAND),
        (egui::Key::ArrowRight, Modifiers::SHIFT),
        (egui::Key::ArrowLeft, Modifiers::SHIFT),
        (egui::Key::ArrowLeft, Modifiers::SHIFT | Modifiers::COMMAND),
    ];
    for values in huge {
        let histogram = ValueHistogram::new(&values);
        let (least, most) = (histogram.min, histogram.max);
        for start in [(least, most), (0.0, 1.0), (f64::NAN, f64::INFINITY)] {
            let mut harness = between_buttons(&histogram, start);
            for (key, modifiers) in keys {
                press(&mut harness, key, modifiers);
                let (low, high) = *harness.state();
                assert!(low.is_finite() && high.is_finite() && low <= high, "{values:?} {key:?}: {low}..{high}");
                assert!(low >= least && high <= most, "{values:?} {key:?}: {low}..{high} past the values");
            }
            let rect = harness.get_by_label("Display range").rect();
            let (from, to) = (rect.center(), rect.center() + Vec2::new(rect.width() / 4.0, 0.0));
            harness.hover_at(from);
            harness.step();
            harness.event(Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            });
            harness.hover_at(to);
            harness.step();
            harness.event(Event::PointerButton {
                pos: to,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
            harness.run_steps(2);
            let (low, high) = *harness.state();
            assert!(low.is_finite() && high.is_finite() && low <= high, "{values:?} dragged: {low}..{high}");
            let shapes = testing::shapes(&harness.output().shapes);
            let finite = shapes.iter().all(|shape| crate::tests::positions(shape).iter().all(|at| at.is_finite()));
            assert!(finite, "{values:?}: a shape at a NaN or infinite position");
            let _ = harness.ctx.tessellate(harness.output().shapes.clone(), harness.ctx.pixels_per_point());
        }
    }
}

/// A range the program gives with an end not a number or infinite is taken inside the values
/// where the picker is shown: no frame says it changed (focus come and gone by Tab included)
/// and the program's range is left as given, until a key acts on it: the range is then finite,
/// and that frame alone says it changed.
#[test]
fn a_range_not_finite_is_no_change_until_moved() {
    let histogram = ValueHistogram::new(&values());
    for given in [(f64::NAN, 851_541.0), (f64::NAN, f64::NAN), (f64::NEG_INFINITY, f64::INFINITY), (5.0, f64::NAN)] {
        let mut harness =
            Harness::builder().with_size(Vec2::new(420.0, 240.0)).with_step_dt(1.0 / 60.0).build_ui_state(
                |ui, (range, changed): &mut ((f64, f64), usize)| {
                    let _ = trellis_egui::controls::secondary_button(ui, "Before");
                    *changed += usize::from(RangePicker::new(&histogram).show(ui, "range", range).changed);
                },
                (given, 0),
            );
        harness.run_steps(3);
        for _ in 0..2 {
            harness.event(Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            harness.run_steps(2);
        }
        let (range, changed) = *harness.state();
        assert_eq!(changed, 0, "{given:?}: said changed with no input");
        assert_eq!(range.0.to_bits(), given.0.to_bits(), "{given:?}: the low end rewritten");
        assert_eq!(range.1.to_bits(), given.1.to_bits(), "{given:?}: the high end rewritten");
        harness.get_by_label("Display range").focus();
        harness.run_steps(2);
        harness.event(Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(2);
        let ((low, high), changed) = *harness.state();
        assert_eq!(changed, 1, "{given:?}: a key is one change");
        assert!(low.is_finite() && high.is_finite() && low <= high, "{given:?}: {low}..{high}");
    }
}

/// The hover tip is one translated message: the value under the pointer, then the hint.
#[test]
fn the_tip_is_the_value_then_the_hint() {
    let tip = crate::words::word_with("trellis-chart-range-tip", &[("value", "2.5")]);
    assert_eq!(tip, format!("2.5\n{}", crate::words::word("trellis-chart-range-hint")));
}
