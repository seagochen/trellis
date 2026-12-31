use super::*;
use crate::testing::{click, frame_ctx, key, pointer, themed};
use egui::{Event, Rect, pos2, vec2};

#[test]
fn invalid_forms_still_offer_cancel_and_ignore_enter() {
    let ctx = Context::default();
    frame_ctx(&ctx, Vec::new(), |ui| {
        for ready in [false, true] {
            for enter in [false, true] {
                let mut offered = false;
                let answer = footer(ui, |ui| {
                    confirm_actions(
                        ui,
                        ready,
                        enter,
                        |ui| {
                            assert_eq!(ui.is_enabled(), ready);
                            crate::controls::secondary_button(ui, "Go")
                        },
                        |ui| {
                            offered = ui.is_enabled();
                            crate::controls::secondary_button(ui, "Cancel")
                        },
                    )
                });
                assert!(offered);
                let expected = if ready && enter { Decision::Confirmed } else { Decision::Open };
                assert_eq!(answer, expected);
            }
        }
    });
}

#[test]
fn width_tiers_are_bounded_and_tall_bodies_leave_the_footer_visible() {
    for theme in crate::look::Theme::ALL {
        for width in [DialogWidth::Narrow, DialogWidth::Medium, DialogWidth::Wide] {
            let ctx = crate::testing::in_theme(theme);
            for _ in 0..2 {
                frame_ctx(&ctx, Vec::new(), |ui| {
                    let response = Dialog::new(Id::new("tall"), "Title").width(width).show(ui.ctx(), |dialog| {
                        dialog.fixed(|ui| ui.add_space(56.0));
                        let scroll = dialog.scroll(None, false, |ui| {
                            ui.allocate_space(vec2(100.0, 2400.0));
                        });
                        let footer = dialog.footer(|ui, _| crate::controls::secondary_button(ui, "Save").rect);
                        (scroll.inner_rect, scroll.content_size, footer)
                    });
                    let (body, content, footer) = response.inner;
                    assert!(body.width() <= width.points() + 0.1);
                    assert!(content.y > body.height());
                    assert!(footer.top() >= body.bottom());
                    assert!(footer.bottom() < 700.0);
                });
            }
        }
    }
}

#[test]
fn escape_cancels_and_enter_requests_the_primary_action() {
    let ctx = Context::default();
    let mut cancelled = false;
    let mut entered = false;
    for events in [Vec::new(), vec![key(egui::Key::Enter)], vec![key(egui::Key::Escape)]] {
        frame_ctx(&ctx, events, |ui| {
            let response = Dialog::new(Id::new("keys"), "Title").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    ui.label("Body");
                });
                dialog.footer(|ui, enter| {
                    entered |= enter;
                    let _ = crate::controls::secondary_button(ui, "Save");
                });
            });
            cancelled |= response.cancelled;
        });
    }
    assert!(entered);
    assert!(cancelled);
}

#[test]
fn a_multiline_enter_adds_a_line_without_requesting_the_primary_action() {
    let ctx = Context::default();
    let mut text = String::new();
    let mut entered = false;
    for events in [Vec::new(), vec![key(egui::Key::Enter)]] {
        frame_ctx(&ctx, events, |ui| {
            Dialog::new(Id::new("multiline"), "Title").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    ui.text_edit_multiline(&mut text).request_focus();
                });
                dialog.footer(|ui, enter| {
                    entered |= enter;
                    let _ = crate::controls::secondary_button(ui, "Save");
                });
            });
        });
    }
    assert!(text.contains('\n'));
    assert!(!entered);
}

#[test]
fn a_new_dialog_is_a_form_and_only_forms_ignore_the_backdrop() {
    let policy = DialogKind::ALL.map(|kind| (kind, kind.backdrop_closes()));
    assert_eq!(policy, [(DialogKind::Form, false), (DialogKind::Explanation, true), (DialogKind::Media, true)]);
    assert_eq!(Dialog::new(Id::new("form"), "Title").kind, DialogKind::Form);
    assert_eq!(Dialog::custom(Id::new("wizard")).kind, DialogKind::Form);
}

/// Only the release completes a click beside it; a form stays.
#[test]
fn every_dialog_kind_keeps_its_backdrop_rule() {
    for kind in DialogKind::ALL {
        let ctx = Context::default();
        let corner = pos2(2.0, 200.0);
        let mut cancelled = Vec::new();
        for events in
            [Vec::new(), vec![Event::PointerMoved(corner)], vec![pointer(corner, true)], vec![pointer(corner, false)]]
        {
            frame_ctx(&ctx, events, |ui| {
                let response = Dialog::new(Id::new("kind"), "Title").kind(kind).show(ui.ctx(), |dialog| {
                    dialog.body(|ui| {
                        ui.label("Draft");
                    });
                });
                cancelled.push(response.cancelled);
            });
        }
        assert_eq!(cancelled, [false, false, false, kind.backdrop_closes()], "{kind:?}");
    }
}

/// A click on the window's title bar moves or maximizes the window: it never closes the dialog
/// in front, whatever its kind.
#[test]
fn a_click_on_the_title_bar_does_not_close_a_dialog() {
    let ctx = Context::default();
    let on_bar = pos2(300.0, 10.0);
    let mut cancelled = false;
    let mut run = |events| {
        frame_ctx(&ctx, events, |ui| {
            crate::window::set_bar(ui.ctx(), Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 30.0)));
            let response = Dialog::new(Id::new("about"), "About").kind(DialogKind::Explanation).show(ui.ctx(), |d| {
                d.body(|ui| {
                    ui.label("Version");
                });
            });
            cancelled |= response.cancelled;
        });
    };
    run(Vec::new());
    for event in click(on_bar) {
        run(vec![event]);
    }
    assert!(!cancelled);
}

#[test]
fn the_close_button_cancels() {
    let ctx = themed(true);
    let run = |events| {
        let mut shown = (Rect::NOTHING, false);
        frame_ctx(&ctx, events, |ui| {
            let response = Dialog::new(Id::new("closing"), "Title").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    ui.label("Body");
                });
            });
            let frame = ui.ctx().memory(|memory| memory.area_rect(Id::new("closing"))).unwrap_or(Rect::NOTHING);
            shown = (frame, response.cancelled);
        });
        shown
    };
    run(Vec::new());
    let (frame, _) = run(Vec::new());
    // The close button sits at the title row's right end, inside the frame's margin.
    let at = pos2(
        frame.right() - 16.0 - crate::look::CONTROL_HEIGHT / 2.0,
        frame.top() + 16.0 + crate::look::CONTROL_HEIGHT / 2.0,
    );
    let mut cancelled = false;
    for event in click(at) {
        cancelled |= run(vec![event]).1;
    }
    assert!(cancelled);
}

#[test]
fn a_nested_dialog_remains_above_its_parent_when_both_reopen() {
    let ctx = Context::default();
    let parent = Id::new("parent");
    let child = Id::new("child");
    for child_open in [true, false, true] {
        frame_ctx(&ctx, Vec::new(), |ui| {
            Dialog::new(parent, "Parent").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    ui.allocate_space(vec2(300.0, 200.0));
                });
            });
            if child_open {
                Dialog::new(child, "Child").show(ui.ctx(), |dialog| {
                    dialog.body(|ui| {
                        ui.allocate_space(vec2(100.0, 80.0));
                    });
                });
            }
        });
        let expected = if child_open { child } else { parent };
        assert_eq!(ctx.layer_id_at(pos2(500.0, 350.0)), Some(egui::LayerId::new(egui::Order::Foreground, expected)));
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "checks egui's own ComboBox and its native entries in a dialog, below Trellis's wrapper"
)]
fn a_combo_box_in_a_dialog_opens_above_it_and_takes_the_click() {
    let ctx = Context::default();
    let mut chosen = String::from("a");
    let combo = std::cell::Cell::new(Rect::NOTHING);
    let item = std::cell::Cell::new(Rect::NOTHING);
    let run = |events: Vec<Event>, chosen: &mut String| {
        for event in events.into_iter().map(Some).chain([None]) {
            frame_ctx(&ctx, event.into_iter().collect(), |ui| {
                Dialog::new(Id::new("form"), "Title").show(ui.ctx(), |dialog| {
                    dialog.body(|ui| {
                        let shown =
                            egui::ComboBox::from_id_salt("host").selected_text(chosen.clone()).show_ui(ui, |ui| {
                                let _ = ui.selectable_value(chosen, "a".into(), "a");
                                item.set(ui.selectable_value(chosen, "b".into(), "b").rect);
                            });
                        combo.set(shown.response.rect);
                    });
                });
            });
        }
    };
    run(vec![], &mut chosen);
    run(vec![], &mut chosen);
    run(click(combo.get().center()), &mut chosen);
    assert!(egui::Popup::is_any_open(&ctx));
    assert_ne!(
        ctx.layer_id_at(item.get().center()),
        Some(egui::LayerId::new(egui::Order::Foreground, Id::new("form")))
    );
    run(click(item.get().center()), &mut chosen);
    assert_eq!(chosen, "b");
}

#[test]
fn a_click_beside_a_confirm_with_a_field_keeps_it_and_escape_cancels() {
    let ctx = themed(false);
    let id = Id::new("confirm-field");
    let mut reason = String::new();
    let mut frame = |events: Vec<Event>, focus: bool| {
        let mut answer = Decision::Open;
        let mut open = false;
        frame_ctx(&ctx, events, |ui| {
            answer = confirm(ui.ctx(), id, ConfirmSpec::new("Drop", "Go"), |ui| {
                let field = ui.add(crate::controls::text_field(&mut reason));
                if focus {
                    field.request_focus();
                }
                !reason.is_empty()
            });
            open = ui.ctx().memory(|memory| memory.top_modal_layer().is_some_and(|layer| layer.id == id));
        });
        (answer, open)
    };
    let corner = pos2(5.0, 200.0);
    frame(Vec::new(), true);
    assert_eq!(frame(vec![Event::Text("blurry".into())], false), (Decision::Open, true));
    frame(vec![Event::PointerMoved(corner)], false);
    frame(vec![pointer(corner, true)], false);
    assert_eq!(frame(vec![pointer(corner, false)], false).0, Decision::Open, "a click beside it does not cancel");
    assert_eq!(frame(Vec::new(), false), (Decision::Open, true), "still open the frame after");
    assert_eq!(frame(vec![key(egui::Key::Escape)], false).0, Decision::Cancelled, "Esc cancels it");
    assert_eq!(reason, "blurry", "what was typed stayed");
}

#[test]
fn a_confirm_goes_ahead_on_enter_only_when_ready() {
    for ready in [false, true] {
        let ctx = themed(ready);
        let id = Id::new("ready");
        let mut answer = Decision::Open;
        for events in [Vec::new(), vec![key(egui::Key::Enter)]] {
            frame_ctx(&ctx, events, |ui| {
                let spec = ConfirmSpec::new("Rename", "Rename").primary().width(DialogWidth::Medium);
                let now = confirm(ui.ctx(), id, spec, |_| ready);
                if answer == Decision::Open {
                    answer = now;
                }
            });
        }
        assert_eq!(answer, if ready { Decision::Confirmed } else { Decision::Open });
    }
}

/// What a modal's key is read through: egui's [`ModalResponse`] or a [`DialogResponse`].
#[derive(Clone, Copy, Debug)]
enum Through {
    Modal,
    Dialog,
}

/// A popup beside the modal as it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PopupState {
    None,
    /// Open, and stays open.
    Open,
    /// Open as the modal is shown; the key closes it while the modal's contents are drawn.
    ClosedByKey,
}

/// One frame of the modal "gated" (covered by the modal "cover" when `covered`) with `popup`:
/// its two tries at `key`, read `through`.
fn gated_frame(
    ctx: &Context,
    through: Through,
    events: Vec<Event>,
    covered: bool,
    popup: PopupState,
    key: egui::Key,
) -> (bool, bool) {
    let mut taken = (false, false);
    frame_ctx(ctx, events, |ui| {
        let ctx = ui.ctx();
        if popup != PopupState::None {
            egui::Popup::open_id(ctx, Id::new("a-popup"));
        }
        let contents = |ui: &mut Ui| {
            if popup == PopupState::ClosedByKey && ui.input(|input| input.key_pressed(key)) {
                egui::Popup::close_all(ui.ctx());
            }
        };
        taken = match through {
            Through::Modal => {
                let shown = egui::Modal::new(Id::new("gated")).show(ctx, contents);
                if covered {
                    egui::Modal::new(Id::new("cover")).show(ctx, |ui| ui.label("cover"));
                }
                (crate::input::take_modal_key(&shown, key), crate::input::take_modal_key(&shown, key))
            }
            Through::Dialog => {
                let shown = Dialog::custom("gated").show_custom(ctx, contents);
                if covered {
                    Dialog::custom("cover").show_custom(ctx, |ui| ui.label("cover"));
                }
                (shown.take_key(ctx, key), shown.take_key(ctx, key))
            }
        };
    });
    taken
}

/// Acceptance: egui's modal response and a dialog's response take a modal's key by the same
/// rule: on top, with no popup open as it was shown, a plain press, once.
#[test]
fn a_modal_and_a_dialog_take_their_key_by_the_same_rule() {
    let ctrl =
        |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    for k in [egui::Key::Escape, egui::Key::Enter] {
        let cases = [
            ("on top", vec![key(k)], false, PopupState::None, (true, false)),
            ("nothing pressed", Vec::new(), false, PopupState::None, (false, false)),
            ("with a modifier", vec![ctrl(k)], false, PopupState::None, (false, false)),
            ("covered by another modal", vec![key(k)], true, PopupState::None, (false, false)),
            ("a popup open", vec![key(k)], false, PopupState::Open, (false, false)),
            ("its popup closed by the key", vec![key(k)], false, PopupState::ClosedByKey, (false, false)),
        ];
        for (case, events, covered, popup, expected) in cases {
            for through in [Through::Modal, Through::Dialog] {
                let ctx = themed(false);
                // egui ranks a modal shown for the first time under the one it knew: from the
                // next frame on.
                for _ in 0..3 {
                    gated_frame(&ctx, through, Vec::new(), covered, popup, k);
                }
                let taken = gated_frame(&ctx, through, events.clone(), covered, popup, k);
                assert_eq!(taken, expected, "{case}, {k:?}, through {through:?}");
            }
        }
    }
}

/// Acceptance: a dialog closed this frame takes no key, so it never also goes ahead; the key
/// is left in the input.
#[test]
fn a_cancelled_dialog_takes_no_key() {
    let ctx = themed(false);
    let mut seen = (true, false);
    for events in [Vec::new(), vec![key(egui::Key::Escape), key(egui::Key::Enter)]] {
        frame_ctx(&ctx, events, |ui| {
            let ctx = ui.ctx();
            let shown = Dialog::new("closing", "Title").show_custom(ctx, |ui| ui.label("body"));
            let taken = shown.take_key(ctx, egui::Key::Enter);
            let left = ctx.input(|input| input.key_pressed(egui::Key::Enter));
            seen = (shown.cancelled && !taken, left);
        });
    }
    assert_eq!(seen, (true, true), "cancelled by Escape, Enter not taken");
    let response = DialogResponse { inner: (), cancelled: true, is_top_modal: true, any_popup_open: false };
    frame_ctx(&ctx, vec![key(egui::Key::Enter)], |ui| {
        assert!(!response.take_key(ui.ctx(), egui::Key::Enter));
    });
}

/// A keyboard over the lower half of the window leaves a form whole above it: its title and
/// buttons in the window, its lowest field in sight, without waiting for an event.
#[test]
fn a_form_over_a_keyboard_that_comes_up_stays_in_what_is_left() {
    use crate::look::Density;
    let ctx = themed(true);
    Density::Touch.install(&ctx);
    let mut fields = vec![String::new(); 6];
    let mut shown = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING);
    let mut frame = |ctx: &Context, height: f32| {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1180.0, height));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            let form = Dialog::new(Id::new("form"), "Title").show(ui.ctx(), |dialog| {
                let field = dialog.body(|ui| {
                    let mut last = Rect::NOTHING;
                    for (index, text) in fields.iter_mut().enumerate() {
                        let field = crate::controls::text_field(text).id(Id::new(("field", index))).show(ui);
                        last = field.response.rect.intersect(ui.clip_rect());
                    }
                    last
                });
                (field, dialog.footer(|ui, _| crate::controls::secondary_button(ui, "Save").rect))
            });
            let (field, footer) = form.inner;
            let whole = ui.ctx().memory(|memory| memory.area_rect(Id::new("form"))).unwrap_or(Rect::NOTHING);
            shown = (whole, field, footer);
        });
        output.textures_delta.clear();
        let typing = ctx.memory(|memory| memory.focused().is_some());
        assert_eq!(output.platform_output.ime.is_some(), typing, "the keyboard goes and comes");
        let again = output.viewport_output.values().any(|viewport| viewport.repaint_delay.is_zero());
        (shown, again)
    };
    for _ in 0..3 {
        frame(&ctx, 820.0);
    }
    ctx.memory_mut(|memory| memory.request_focus(Id::new(("field", 5))));
    frame(&ctx, 820.0);
    for height in (340..440).step_by(4).map(|height| height as f32) {
        frame(&ctx, 820.0);
        let mut left = 10;
        while frame(&ctx, height).1 && left > 0 {
            left -= 1;
        }
        let ((whole, field, footer), _) = frame(&ctx, height);
        assert!(whole.top() >= 0.0 && whole.bottom() <= height, "{height}: {whole:?}");
        assert!(field.height() >= 43.5 && field.bottom() <= footer.top(), "{height}: {field:?} {footer:?} {whole:?}");
    }
}
