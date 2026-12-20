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
    let at = pos2(frame.right() - 16.0 - CONTROL_HEIGHT / 2.0, frame.top() + 16.0 + CONTROL_HEIGHT / 2.0);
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
