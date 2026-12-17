//! Modal controls shared by forms and confirmation prompts. The host decides
//! whether a backdrop click cancels the current operation.
use egui::{Context, Id, Key, Modal, ModalResponse, Modifiers, Response, Ui};

/// Window chrome including the host's shadow.
pub fn frame(ctx: &Context) -> egui::Frame {
    egui::Frame::window(&ctx.style_of(ctx.theme()))
}

/// A modal with the same frame as the host's windows.
pub fn modal(ctx: &Context, id: Id) -> Modal {
    Modal::new(id).frame(frame(ctx))
}

/// Only the topmost dialog receives Enter, after focused editors and popups.
pub fn enter(ui: &Ui) -> bool {
    let ctx = ui.ctx();
    ctx.memory(|memory| memory.top_modal_layer() == Some(ui.layer_id()))
        && !egui::Popup::is_any_open(ctx)
        && !ctx.egui_wants_keyboard_input()
        && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
}

/// Close requests and Escape. A popup receives Escape before the dialog.
pub fn dismissed<T>(modal: &ModalResponse<T>) -> bool {
    modal.response.should_close()
        || (modal.is_top_modal
            && !modal.any_popup_open
            && modal.response.ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)))
}

/// Place the primary action at the right edge without consuming the remaining height.
pub fn footer<R>(ui: &mut Ui, buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(12.0);
    ui.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons).inner).inner
}

/// Draw both actions in a footer. Validation gates the primary action only.
/// Cancellation takes priority when Enter and a click arrive together.
pub fn confirm_actions(
    ui: &mut Ui,
    ready: bool,
    enter: bool,
    confirm: impl FnOnce(&mut Ui) -> Response,
    cancel: impl FnOnce(&mut Ui) -> Response,
) -> Option<bool> {
    let go = ui.add_enabled_ui(ready, confirm).inner;
    if cancel(ui).clicked() {
        Some(false)
    } else if ready && go.enabled() && (go.clicked() || enter) {
        Some(true)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_forms_still_offer_cancel_and_ignore_enter() {
        let ctx = Context::default();
        ctx.run_ui(Default::default(), |ui| {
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
                                ui.button("Go")
                            },
                            |ui| {
                                offered = ui.is_enabled();
                                ui.button("Cancel")
                            },
                        )
                    });
                    assert!(offered);
                    assert_eq!(answer, (ready && enter).then_some(true));
                }
            }
        })
        .textures_delta
        .clear();
    }
}
