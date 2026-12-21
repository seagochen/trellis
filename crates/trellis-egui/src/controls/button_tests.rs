use super::*;
use crate::look::{LINE_WIDTH_HIGH, PRESS_WIDTH_HIGH};
use crate::testing::{click, frame_ctx, icon, key, pointer, themed, with_icons};
use egui::{Event, Key, Pos2, Shape, Stroke};

struct Painted {
    response: Response,
    fill: Color32,
    stroke: Stroke,
}

fn button_frame(shapes: &[egui::epaint::ClippedShape], rect: Rect) -> (Color32, Stroke) {
    let same_size = |shape: &egui::epaint::RectShape| {
        (shape.rect.width() - rect.width()).abs() < 4.0 && (shape.rect.height() - rect.height()).abs() < 4.0
    };
    crate::testing::shapes(shapes)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(shape) if same_size(shape) => Some((shape.fill, shape.stroke)),
            _ => None,
        })
        .expect("native button has a painted frame")
}

fn frame(ctx: &egui::Context, variant: ButtonVariant, enabled: bool, events: Vec<Event>) -> Painted {
    let mut response = None;
    let output = frame_ctx(ctx, events, |ui| {
        let before = ui.visuals().widgets.inactive.weak_bg_fill;
        response =
            Some(crate::layout::enabled(ui, enabled, |ui| Button::new("Action").variant(variant).show(ui)).inner);
        assert_eq!(ui.visuals().widgets.inactive.weak_bg_fill, before, "a component must not restyle the next");
    });
    let response = response.expect("the button is drawn in the frame");
    let (fill, stroke) = button_frame(&output.shapes, response.rect);
    Painted { response, fill, stroke }
}

#[test]
fn every_variant_answers_hover_press_and_disabled_in_both_themes() {
    for theme in crate::look::Theme::ALL {
        for variant in ButtonVariant::ALL {
            let ctx = crate::testing::in_theme(theme);
            frame(&ctx, variant, true, Vec::new());
            let resting = frame(&ctx, variant, true, Vec::new());
            assert!((resting.response.rect.height() - CONTROL_HEIGHT).abs() < 0.5, "the look's height");
            let pos = resting.response.rect.center();
            frame(&ctx, variant, true, vec![Event::PointerMoved(pos)]);
            let hovered = frame(&ctx, variant, true, Vec::new());
            assert_ne!(resting.fill, hovered.fill, "hover needs visible feedback");
            frame(&ctx, variant, true, vec![pointer(pos, true)]);
            let pressed = frame(&ctx, variant, true, Vec::new());
            assert_ne!(hovered.fill, pressed.fill, "press differs from hover");
            if theme.palette().is_high_contrast() {
                for (state, painted) in [("resting", &resting), ("hovered", &hovered)] {
                    assert!(painted.stroke.width >= LINE_WIDTH_HIGH, "{state} {variant:?}: the bold edge");
                }
                assert_eq!(pressed.stroke.width, PRESS_WIDTH_HIGH, "pressed {variant:?}: bolder still");
            }
            assert!(frame(&ctx, variant, true, vec![pointer(pos, false)]).response.clicked());
            frame(&ctx, variant, false, Vec::new());
            let disabled = frame(&ctx, variant, false, Vec::new());
            assert!(!disabled.response.enabled());
            if let Some(style) = theme.palette().disabled_style() {
                // Under high contrast the disabled style's ground, the edge dashed over an
                // unseen one as wide as ever (a ghost too: every control shows its edge).
                assert_eq!(disabled.fill, style.background, "{variant:?}: the accent and tones dropped");
                assert_eq!(disabled.stroke.color, Color32::TRANSPARENT, "{variant:?}: the edge is dashed");
                assert!(disabled.stroke.width >= LINE_WIDTH_HIGH, "{variant:?}: as wide as ever");
            } else {
                // Resting, faded once by egui's opacity of the disabled `Ui`: never mixed first.
                let alpha = theme.palette().disabled_alpha();
                assert_eq!(disabled.fill, resting.fill.gamma_multiply(alpha), "{variant:?}: the fill faded once");
                assert_eq!(
                    disabled.stroke,
                    Stroke::new(resting.stroke.width, resting.stroke.color.gamma_multiply(alpha)),
                    "{variant:?}: the edge faded once"
                );
            }
            assert!(!frame(&ctx, variant, false, click(pos)).response.clicked());
        }
    }
}

#[test]
fn buttons_show_keyboard_focus_and_activate_with_enter() {
    for variant in [ButtonVariant::Primary, ButtonVariant::Secondary, ButtonVariant::DangerOutline] {
        let ctx = themed(false);
        let resting = frame(&ctx, variant, true, Vec::new());
        ctx.memory_mut(|memory| memory.request_focus(resting.response.id));
        frame(&ctx, variant, true, Vec::new());
        let focused = frame(&ctx, variant, true, Vec::new());
        assert!(focused.response.has_focus());
        assert_ne!(resting.fill, focused.fill, "focus is visible without a pointer");
        assert!(focused.stroke.width > resting.stroke.width);
        assert!(frame(&ctx, variant, true, vec![key(Key::Enter)]).response.clicked());
    }
}

#[test]
fn a_compact_button_is_a_row_high_and_goes_whole_to_the_next_line() {
    let ctx = themed(true);
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 300.0));
    let mut rects = None;
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            rects = Some(
                ui.horizontal_wrapped(|ui| {
                    let first = ui.add_sized([200.0, 20.0], egui::Label::new("x"));
                    // `add_enabled` disables it in the row itself: a scope of its own would not wrap.
                    let button = ui.add_enabled(false, Button::new("A rather long action").compact());
                    (first.rect, button)
                })
                .inner,
            );
        });
    });
    output.textures_delta.clear();
    let (first, button) = rects.expect("the row is drawn in the frame");
    assert!((button.rect.height() - ROW_HEIGHT).abs() < 0.5);
    assert!(button.rect.top() >= first.bottom(), "{first:?} {:?}", button.rect);
    assert!(!button.enabled());
}

/// A compact button with an icon: a row high (the look's) in both themes, its icon painted,
/// clicked only while enabled, whole on the next line of a wrapped row.
#[test]
fn a_compact_icon_text_button_is_a_row_high_paints_its_icon_and_answers_only_when_enabled() {
    for theme in crate::look::Theme::ALL {
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            with_icons(&ctx);
            let shown = std::cell::Cell::new((Rect::NOTHING, Rect::NOTHING, false));
            let run = |events: Vec<Event>| {
                frame_ctx(&ctx, events, |ui| {
                    ui.set_width(260.0);
                    ui.horizontal_wrapped(|ui| {
                        let first = ui.add_sized([200.0, 20.0], egui::Label::new("x"));
                        let button = ui.add_enabled(enabled, Button::new("Add row").icon(Icon::Add).compact());
                        shown.set((first.rect, button.rect, shown.get().2 | button.clicked()));
                    });
                })
            };
            run(Vec::new());
            let output = run(Vec::new());
            let (first, button, _) = shown.get();
            assert!((button.height() - ROW_HEIGHT).abs() < 0.5, "{button:?}");
            assert!(button.top() >= first.bottom(), "{first:?} {button:?}");
            let images = output.shapes.iter().filter(|clipped| matches!(clipped.shape, Shape::Mesh(_))).count();
            assert!(images >= 1, "its icon is painted");
            for events in click(button.center()) {
                run(vec![events]);
            }
            assert_eq!(shown.get().2, enabled);
        }
    }
}

/// The frameless tool buttons: the look's sizes, a name for screen readers, a click, nothing
/// while disabled.
#[test]
fn icon_actions_have_the_look_s_size_a_name_and_answer_clicks_only_when_enabled() {
    for theme in crate::look::Theme::ALL {
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            let shown = std::cell::Cell::new((Rect::NOTHING, Rect::NOTHING, Rect::NOTHING));
            let run = |events: Vec<Event>| {
                let mut clicked = (false, false, false);
                frame_ctx(&ctx, events, |ui| {
                    crate::layout::enabled(ui, enabled, |ui| {
                        ui.horizontal(|ui| {
                            let action = icon_action(ui, icon(), "Stage");
                            let close = close_action(ui, "Close");
                            let counted = IconAction::new(icon(), "Sync").counts("↑1").show(ui);
                            shown.set((action.rect, close.rect, counted.rect));
                            clicked = (action.clicked(), close.clicked(), counted.clicked());
                        });
                    });
                });
                clicked
            };
            run(Vec::new());
            let rects = shown.get();
            assert!((rects.0.width() - ACTION_SIZE).abs() < 0.5 && (rects.0.height() - ACTION_SIZE).abs() < 0.5);
            assert!((rects.1.width() - ACTION_SIZE).abs() < 0.5);
            assert!(rects.2.width() > ACTION_SIZE);
            let at = rects.0.center();
            let mut got = false;
            for events in click(at) {
                got |= run(vec![events]).0;
            }
            assert_eq!(got, enabled);
        }
    }
}

/// A tool button disabled with its `Ui` takes no click but still says its hint on hover.
#[test]
fn a_disabled_tool_button_still_says_its_hint() {
    use egui_kittest::kittest::Queryable;
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(200.0, 80.0)).build_ui_state(
        |ui, clicked: &mut bool| {
            *clicked |=
                crate::layout::enabled(ui, false, |ui| IconAction::new(icon(), "Nothing to clear").tooltip().show(ui))
                    .inner
                    .clicked();
        },
        false,
    );
    harness.ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness.get_by_label("Nothing to clear").click();
    harness.run_steps(3);
    assert!(!harness.state(), "disabled: no click");
    harness.get_by_label("Nothing to clear").hover();
    harness.run_steps(3);
    let said = harness
        .output()
        .shapes
        .iter()
        .filter(|shape| matches!(&shape.shape, Shape::Text(text) if text.galley.job.text == "Nothing to clear"));
    assert_eq!(said.count(), 1, "the hint shows over the disabled button");
}

#[test]
fn a_dismiss_button_is_small_and_says_what_it_does() {
    let ctx = themed(false);
    let shown = std::cell::Cell::new((Rect::NOTHING, false));
    let run = |events: Vec<Event>| {
        frame_ctx(&ctx, events, |ui| {
            let response = ui.horizontal(|ui| dismiss_button(ui, "Close")).inner.clicked();
            shown.set((ui.min_rect(), shown.get().1 | response));
        });
    };
    run(Vec::new());
    let rect = shown.get().0;
    let at = Pos2::new(rect.left() + DISMISS_SIZE / 2.0, rect.top() + DISMISS_SIZE / 2.0);
    for events in click(at) {
        run(vec![events]);
    }
    assert!(shown.get().1);
}

/// The ⋯ of a card: an action's size in either theme, named, a click only while enabled, and
/// its icon drawn inside it.
#[test]
fn a_more_action_is_an_action_s_size_and_answers_clicks_only_when_enabled() {
    for theme in crate::look::Theme::ALL {
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            with_icons(&ctx);
            let shown = std::cell::Cell::new(Rect::NOTHING);
            let run = |events: Vec<Event>| {
                let mut clicked = false;
                let output = frame_ctx(&ctx, events, |ui| {
                    let response = crate::layout::enabled(ui, enabled, |ui| more_action(ui, "More")).inner;
                    shown.set(response.rect);
                    clicked = response.clicked();
                });
                (clicked, output)
            };
            let (_, output) = run(Vec::new());
            let rect = shown.get();
            assert!((rect.width() - ACTION_SIZE).abs() < 0.5 && (rect.height() - ACTION_SIZE).abs() < 0.5);
            let icons = output
                .shapes
                .iter()
                .filter(|shape| {
                    matches!(shape.shape, Shape::Mesh(_)) && rect.contains_rect(shape.shape.visual_bounding_rect())
                })
                .count();
            assert_eq!(icons, 1);
            let mut got = false;
            for event in click(rect.center()) {
                got |= run(vec![event]).0;
            }
            assert_eq!(got, enabled);
        }
    }
}

#[test]
fn an_icon_button_and_a_link_answer_clicks() {
    let ctx = themed(true);
    let rects = std::cell::Cell::new((Rect::NOTHING, Rect::NOTHING));
    let clicks = std::cell::Cell::new((false, false));
    let run = |events: Vec<Event>| {
        frame_ctx(&ctx, events, |ui| {
            let button = Button::icon_only(Icon::Check, "Keep")
                .variant(ButtonVariant::Success)
                .min_size(Vec2::splat(CONTROL_HEIGHT))
                .show(ui);
            let link = crate::controls::text_link(ui, "Show more");
            rects.set((button.rect, link.rect));
            let (a, b) = clicks.get();
            clicks.set((a | button.clicked(), b | link.clicked()));
        });
    };
    run(Vec::new());
    let (button, link) = rects.get();
    assert!(button.height() >= CONTROL_HEIGHT - 0.5);
    for events in click(button.center()) {
        run(vec![events]);
    }
    for events in click(link.center()) {
        run(vec![events]);
    }
    assert_eq!(clicks.get(), (true, true));
}
