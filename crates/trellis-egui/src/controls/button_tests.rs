use super::*;
use crate::look::{CONTROL_HEIGHT, DISMISS_SIZE, ROW_HEIGHT};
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

/// The four faces keys are tried on: plain and icon-leading, normal and compact.
fn keyed(icon: bool, compact: bool, keys: &str) -> Button<'static> {
    let button = Button::new("New instance").keys(keys);
    let button = if icon { button.icon(Icon::Add) } else { button };
    if compact { button.compact() } else { button }
}

/// Where the text saying `words` is painted among `output`'s shapes, and its glyphs' colour.
fn painted_words(output: &egui::FullOutput, words: &str) -> Option<(Rect, Color32)> {
    crate::testing::shapes(&output.shapes).into_iter().find_map(|shape| match shape {
        Shape::Text(text) if text.galley.text() == words => {
            let glyph = text.galley.rows.iter().flat_map(|row| &row.visuals.mesh.vertices).next()?.color;
            let colour = if glyph == Color32::PLACEHOLDER { text.fallback_color } else { glyph };
            Some((Rect::from_min_size(text.pos, text.galley.size()), colour))
        }
        _ => None,
    })
}

/// Keys widen a button, plain or after an icon, normal or compact, by what they take and the
/// gaps before them, and are painted inside it after its words; empty keys add nothing, and
/// longer keys widen it more. Its height stays the look's, in every theme.
#[test]
fn keys_widen_a_button_by_what_they_take_and_empty_keys_add_nothing() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        for (icon, compact) in [(false, false), (true, false), (false, true), (true, true)] {
            let name = format!("{} icon {icon} compact {compact}", theme.label());
            let shown = |keys: &str| {
                let mut rect = Rect::NOTHING;
                let output = frame_ctx(&ctx, Vec::new(), |ui| rect = keyed(icon, compact, keys).show(ui).rect);
                (rect, output)
            };
            let (none, _) = shown("");
            let (empty, _) = shown("");
            let (short, output) = shown("Ctrl+N");
            let (long, long_output) = shown("Ctrl+Shift+Alt+F12");
            assert_eq!(none, empty, "{name}: empty keys add nothing");
            let height = if compact { ROW_HEIGHT } else { CONTROL_HEIGHT };
            for rect in [none, short, long] {
                assert!((rect.height() - height).abs() < 0.5, "{name}: {rect:?}");
            }
            let (label, _) = painted_words(&output, "New instance").expect("the words");
            let (keys, _) = painted_words(&output, "Ctrl+N").expect("the keys");
            let gap = 2.0 * crate::look::SPACE_S - 2.0 * SPACE_XXS;
            assert!((short.width() - none.width() - keys.width() - gap).abs() < 1.0, "{name}: {none:?} {short:?}");
            assert!(keys.left() >= label.right() + gap - 0.5, "{name}: after the words");
            assert!(short.contains_rect(keys), "{name}: inside the button");
            let (long_keys, _) = painted_words(&long_output, "Ctrl+Shift+Alt+F12").expect("the long keys");
            assert!(long.width() > short.width() && long.contains_rect(long_keys), "{name}");
        }
    }
}

/// A compact button with keys is measured whole in a row that wraps: it stays on the line
/// when it fits and goes whole to the next when it does not, never past the row's end.
#[test]
fn a_compact_button_with_keys_is_measured_whole_in_a_wrapping_row() {
    let ctx = themed(false);
    let mut width = 0.0;
    frame_ctx(&ctx, Vec::new(), |ui| width = keyed(true, true, "Ctrl+Shift+N").show(ui).rect.width());
    for (room, wraps) in [(width + 2.0, false), (width - 2.0, true)] {
        let mut rects = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING);
        frame_ctx(&ctx, Vec::new(), |ui| {
            ui.set_max_width(300.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let filler = ui.add_sized([300.0 - room, 20.0], egui::Label::new("x"));
                let button = keyed(true, true, "Ctrl+Shift+N").show(ui);
                rects = (filler.rect, button.rect, ui.max_rect());
            });
        });
        let (filler, button, row) = rects;
        assert_eq!(button.top() >= filler.bottom(), wraps, "room {room}: {filler:?} {button:?}");
        assert!(button.right() <= row.right() + 0.5, "room {room}: {button:?} {row:?}");
    }
}

/// The keys are part of the one button: one accessible node named by its words with the keys
/// as its keyboard shortcut, one click target that a click on the keys presses; the keys
/// register no shortcut, and a disabled button takes neither click.
#[test]
fn keys_are_part_of_one_button_that_registers_no_shortcut() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, state: &mut (bool, u32, Rect)| {
            let response = crate::layout::enabled(ui, state.0, |ui| Button::new("Save").keys("Ctrl+S").show(ui)).inner;
            state.1 += u32::from(response.clicked());
            state.2 = response.rect;
        },
        (true, 0, Rect::NOTHING),
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    assert_eq!(harness.query_all_by_role(Role::Button).count(), 1, "one button");
    let button = harness.get_by_role_and_label(Role::Button, "Save");
    assert_eq!(button.accesskit_node().data().keyboard_shortcut(), Some("Ctrl+S"));
    assert!(harness.query_by_label("Ctrl+S").is_none(), "the keys are not a node of their own");
    let rect = harness.state().2;
    let on_keys = Pos2::new(rect.right() - SPACE_XXS * 6.0, rect.center().y);
    harness.hover_at(on_keys);
    harness.run();
    harness.event(pointer(on_keys, true));
    harness.run();
    harness.event(pointer(on_keys, false));
    harness.run();
    assert_eq!(harness.state().1, 1, "a click on the keys presses it once");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::S);
    harness.run();
    assert_eq!(harness.state().1, 1, "the keys register no shortcut");
    harness.state_mut().0 = false;
    harness.run();
    for at in [rect.center(), on_keys] {
        for event in click(at) {
            harness.event(event);
            harness.run();
        }
    }
    assert_eq!(harness.state().1, 1, "disabled: inert");
}

/// The keys' ink: the quieter text on the variants drawn on the surface, the words' own on a
/// solid fill, readable on the button's ground in every theme; while disabled, the look's
/// disabled colour where it has one, else the same ink faded once by egui.
#[test]
fn keys_read_on_every_variant_and_take_the_disabled_look() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        for variant in ButtonVariant::ALL {
            let name = format!("{} {variant:?}", theme.label());
            let draw = |enabled: bool| {
                frame_ctx(&ctx, Vec::new(), |ui| {
                    crate::layout::enabled(ui, enabled, |ui| {
                        Button::new("Save").keys("Ctrl+S").variant(variant).show(ui)
                    });
                })
            };
            let (_, ink) = painted_words(&draw(true), "Ctrl+S").expect("the keys");
            assert_eq!(ink, variant.keys_ink(&palette), "{name}");
            let (fill, ..) = variant.colours(&palette);
            let ground = if fill.a() == 0 { palette.page } else { fill };
            let ratio = crate::look::contrast_ratio(ink, ground);
            assert!(ratio >= palette.ink_floor(), "{name}: {ratio:.2}");
            let (_, disabled) = painted_words(&draw(false), "Ctrl+S").expect("the keys, disabled");
            match palette.disabled_style() {
                Some(style) => assert_eq!(disabled, style.text, "{name}"),
                None => assert_eq!(disabled, ink.gamma_multiply(palette.disabled_alpha()), "{name}"),
            }
        }
    }
}

/// A button showing only an icon shows no keys: as wide as without them, its tooltip says them.
#[test]
fn an_icon_only_button_ignores_keys() {
    let ctx = themed(false);
    with_icons(&ctx);
    let mut rects = (Rect::NOTHING, Rect::NOTHING);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        rects.0 = Button::icon_only(Icon::Add, "New instance").show(ui).rect;
        rects.1 = Button::icon_only(Icon::Add, "New instance").keys("Ctrl+N").show(ui).rect;
    });
    assert_eq!(rects.0.size(), rects.1.size());
    assert!(painted_words(&output, "Ctrl+N").is_none());
}
