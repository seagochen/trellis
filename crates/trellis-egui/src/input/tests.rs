//! The input gate's rules on their own: typing is a text field's focus, a press is the top
//! layer's, keys stop under a modal or an open popup, and a key taken is gone.

use egui::{Id, Key, LayerId, Order, Rect, pos2, vec2};

use super::*;
use crate::testing::{frame_ctx, key, themed};

/// A modal's id in these tests.
const MODAL: &str = "gate-modal";

/// A frame with a modal over the page when `modal`; what `read` saw on the page's layer.
fn page_frame<T: Default>(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    modal: bool,
    mut read: impl FnMut(&Ui) -> T,
) -> T {
    let mut seen = T::default();
    frame_ctx(ctx, events, |ui| {
        seen = read(ui);
        if modal {
            egui::Modal::new(Id::new(MODAL)).show(ui.ctx(), |ui| ui.label("over"));
        }
    });
    seen
}

#[test]
fn typing_is_a_text_field_holding_the_keyboard_not_any_focus() {
    let ctx = themed(false);
    let button = |ui: &mut Ui| {
        crate::controls::secondary_button(ui, "plain").request_focus();
    };
    frame_ctx(&ctx, Vec::new(), button);
    frame_ctx(&ctx, Vec::new(), button);
    assert!(ctx.memory(|memory| memory.focused().is_some()));
    assert!(!text_input_focused(&ctx), "a focused button is not typing");
    let field = |ui: &mut Ui| {
        let mut text = String::new();
        ui.text_edit_singleline(&mut text).request_focus();
    };
    frame_ctx(&ctx, Vec::new(), field);
    frame_ctx(&ctx, Vec::new(), field);
    assert!(text_input_focused(&ctx), "a focused field is");
}

#[test]
fn a_press_lands_only_on_the_top_layer_under_it() {
    let ctx = themed(false);
    let covered = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
    let mut lands = (false, false);
    for _ in 0..3 {
        frame_ctx(&ctx, Vec::new(), |ui| {
            egui::Area::new(Id::new("over")).fixed_pos(covered.min).order(Order::Foreground).show(ui.ctx(), |ui| {
                ui.allocate_space(covered.size());
            });
            let page = ui.max_rect();
            lands = (press_lands(ui, page, covered.center()), press_lands(ui, page, pos2(500.0, 400.0)));
        });
    }
    assert_eq!(lands, (false, true), "under the area: not the page's; beside it: the page's");
    let mut outside = true;
    frame_ctx(&ctx, Vec::new(), |ui| {
        outside = press_lands(ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)), pos2(500.0, 400.0))
    });
    assert!(!outside, "outside the rect given");
}

#[test]
fn keys_stop_under_a_modal_and_while_a_popup_is_open() {
    let ctx = themed(false);
    let reach = |ui: &Ui| keys_reach(ui.ctx(), ui.layer_id());
    assert!(page_frame(&ctx, Vec::new(), false, reach));
    page_frame(&ctx, Vec::new(), true, reach);
    assert!(!page_frame(&ctx, Vec::new(), true, reach), "under a modal");
    let modal = LayerId::new(Order::Foreground, Id::new(MODAL));
    assert!(keys_reach(&ctx, modal), "the modal itself");
    let ctx = themed(false);
    let popup = |ui: &Ui| {
        egui::Popup::open_id(ui.ctx(), Id::new("a-popup"));
        reach(ui)
    };
    assert!(!page_frame(&ctx, Vec::new(), false, popup), "a popup takes the keys first");
}

#[test]
fn a_key_taken_is_gone_for_what_is_drawn_after_and_none_is_taken_under_a_modal() {
    let ctx = themed(false);
    let both = |ui: &Ui| (take_key(ui, Key::Escape), take_key(ui, Key::Escape));
    assert_eq!(page_frame(&ctx, vec![key(Key::Escape)], false, both), (true, false));
    page_frame(&ctx, Vec::new(), true, both);
    let mut after = false;
    frame_ctx(&ctx, vec![key(Key::Escape)], |ui| {
        assert!(!take_key(ui, Key::Escape), "under the modal");
        egui::Modal::new(Id::new(MODAL)).show(ui.ctx(), |ui| ui.label("over"));
        after = ui.input(|input| input.key_pressed(Key::Escape));
    });
    assert!(after, "left for the modal");
}

#[test]
fn a_component_holds_the_keys_with_focus_or_when_pointed_at_while_no_one_has_focus() {
    let ctx = themed(false);
    let mut rect = Rect::NOTHING;
    let mut holds = false;
    let mut focus = false;
    let mut field = false;
    let draw = |ui: &mut Ui, rect: &mut Rect, holds: &mut bool, focus: bool, field: bool| {
        if field {
            let mut text = String::new();
            ui.text_edit_singleline(&mut text).request_focus();
        }
        let response = ui.allocate_response(vec2(200.0, 100.0), egui::Sense::click());
        if focus {
            response.request_focus();
        }
        *rect = response.rect;
        *holds = holds_keys(&response);
    };
    frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut rect, &mut holds, focus, field));
    assert!(!holds, "neither focused nor pointed at");
    let over = vec![egui::Event::PointerMoved(rect.center())];
    for _ in 0..2 {
        frame_ctx(&ctx, over.clone(), |ui| draw(ui, &mut rect, &mut holds, focus, field));
    }
    assert!(holds, "pointed at, no one has focus");
    field = true;
    for _ in 0..2 {
        frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut rect, &mut holds, focus, field));
    }
    assert!(!holds, "pointed at, but a field has the keyboard");
    (field, focus) = (false, true);
    frame_ctx(&ctx, vec![egui::Event::PointerMoved(pos2(900.0, 650.0))], |ui| {
        draw(ui, &mut rect, &mut holds, focus, field)
    });
    frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut rect, &mut holds, focus, field));
    assert!(holds, "focused, not pointed at");
}

/// Two popups, `lower` drawn first and `upper` over it while `both`, a button on the lower
/// focused when `focus`, and a modal over them when `modal`; whether keys reached each.
fn popups_frame(ctx: &egui::Context, both: bool, focus: bool, modal: bool) -> (bool, bool) {
    let (lower, upper) =
        (LayerId::new(Order::Foreground, Id::new("lower")), LayerId::new(Order::Foreground, Id::new("upper")));
    let mut reach = (false, false);
    frame_ctx(ctx, Vec::new(), |ui| {
        egui::Area::new(lower.id).order(Order::Foreground).fixed_pos(pos2(10.0, 10.0)).show(ui.ctx(), |ui| {
            let button = crate::controls::secondary_button(ui, "lower");
            if focus {
                button.request_focus();
            }
        });
        if both {
            egui::Area::new(upper.id)
                .order(Order::Foreground)
                .fixed_pos(pos2(200.0, 10.0))
                .show(ui.ctx(), |ui| ui.label("upper"));
        }
        if modal {
            egui::Modal::new(Id::new(MODAL)).show(ui.ctx(), |ui| ui.label("over"));
        }
        reach = (keys_reach_popup(ui.ctx(), lower), keys_reach_popup(ui.ctx(), upper));
    });
    reach
}

#[test]
fn keys_reach_the_top_popup_or_the_one_holding_focus_and_none_under_a_modal() {
    let ctx = themed(false);
    for _ in 0..2 {
        popups_frame(&ctx, false, false, false);
    }
    assert!(popups_frame(&ctx, false, false, false).0, "the only popup");
    for _ in 0..2 {
        popups_frame(&ctx, true, false, false);
    }
    assert_eq!(popups_frame(&ctx, true, false, false), (false, true), "the top one, no one focused");
    for _ in 0..2 {
        popups_frame(&ctx, true, true, false);
    }
    assert_eq!(popups_frame(&ctx, true, true, false), (true, true), "the lower one holds focus");
    for _ in 0..2 {
        popups_frame(&ctx, true, false, true);
    }
    assert_eq!(popups_frame(&ctx, true, false, true), (false, false), "under a modal");
    for _ in 0..2 {
        popups_frame(&ctx, false, false, false);
    }
    assert!(popups_frame(&ctx, false, false, false).0, "the others gone, it has them again");
}

#[test]
fn a_popup_key_taken_is_gone_and_none_is_taken_under_a_modal() {
    let ctx = themed(false);
    let popup = Id::new("popup");
    let mut taken = (false, false);
    let mut after = false;
    let run = |events: Vec<egui::Event>, modal: bool, taken: &mut (bool, bool), after: &mut bool| {
        frame_ctx(&ctx, events, |ui| {
            egui::Area::new(popup).order(Order::Foreground).fixed_pos(pos2(10.0, 10.0)).show(ui.ctx(), |ui| {
                *taken = (take_popup_key(ui, Key::Escape), take_popup_key(ui, Key::Escape));
            });
            if modal {
                egui::Modal::new(Id::new(MODAL)).show(ui.ctx(), |ui| ui.label("over"));
            }
            *after = ui.input(|input| input.key_pressed(Key::Escape));
        });
    };
    run(Vec::new(), false, &mut taken, &mut after);
    run(vec![key(Key::Escape)], false, &mut taken, &mut after);
    assert_eq!((taken, after), ((true, false), false), "taken once, gone after");
    run(Vec::new(), true, &mut taken, &mut after);
    run(vec![key(Key::Escape)], true, &mut taken, &mut after);
    assert_eq!((taken, after), ((false, false), true), "under the modal, left for it");
}

#[test]
fn a_modal_takes_its_key_on_top_with_no_popup_open_as_it_was_shown() {
    let ctx = themed(false);
    let mut taken = (false, false);
    let mut run = |events: Vec<egui::Event>, inner: bool, popup: bool| {
        frame_ctx(&ctx, events, |ui| {
            if popup {
                egui::Popup::open_id(ui.ctx(), Id::new("a-popup"));
            }
            let outer = egui::Modal::new(Id::new("outer")).show(ui.ctx(), |ui| {
                // A popup this key closes while the modal is drawn was open as it was shown.
                if popup && ui.input(|input| input.key_pressed(Key::Escape)) {
                    egui::Popup::close_all(ui.ctx());
                }
            });
            let over = inner.then(|| egui::Modal::new(Id::new("inner")).show(ui.ctx(), |ui| ui.label("inner")));
            taken = (take_modal_key(&outer, Key::Escape), over.is_some_and(|over| take_modal_key(&over, Key::Escape)));
        });
        taken
    };
    run(Vec::new(), false, false);
    assert_eq!(run(vec![key(Key::Escape)], false, false), (true, false), "the only modal");
    // egui ranks a modal shown for the first time under the one it knew: from the next frame on.
    run(Vec::new(), true, false);
    run(Vec::new(), true, false);
    assert_eq!(run(vec![key(Key::Escape)], true, false), (false, true), "the top one only");
    run(Vec::new(), false, true);
    assert_eq!(run(vec![key(Key::Escape)], false, true), (false, false), "its popup closed on it first");
}

#[test]
fn a_held_key_counts_where_keys_reach_and_not_while_typing() {
    let ctx = themed(false);
    let space = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let held = |events: Vec<egui::Event>, modal: bool| page_frame(&ctx, events, modal, |ui| key_held(ui, Key::Space));
    assert!(!held(Vec::new(), false), "not down");
    assert!(held(vec![space], false), "down");
    assert!(held(Vec::new(), false), "still down");
    held(Vec::new(), true);
    assert!(!held(Vec::new(), true), "under a modal");
    let mut text = String::new();
    for _ in 0..2 {
        frame_ctx(&ctx, Vec::new(), |ui| {
            ui.text_edit_singleline(&mut text).request_focus();
        });
    }
    let mut typing = true;
    frame_ctx(&ctx, Vec::new(), |ui| {
        ui.text_edit_singleline(&mut text).request_focus();
        typing = key_held(ui, Key::Space);
    });
    assert!(!typing, "a field has the keyboard");
}
