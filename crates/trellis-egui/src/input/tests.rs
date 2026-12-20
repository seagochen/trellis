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
