//! Who this frame's keys and presses belong to: the one place the rule is kept, so no
//! component pieces it together from focus, layers, modals and popups on its own.
//!
//! - Typing is a text field holding the keyboard ([`text_input_focused`]), not any widget
//!   holding focus: a button reached with Tab or a view that takes focus on a click leaves
//!   the shortcuts working.
//! - A press counts for a layer only where that layer is the top one under it
//!   ([`press_lands`], [`pressed_in`], [`clicked_in`]): a menu, popup or dialog over it takes
//!   the press.
//! - Keys reach a layer only while no modal is above it and no popup is open
//!   ([`keys_reach`]). A component reads them while it holds focus, or is hovered while no
//!   one holds the keyboard ([`holds_keys`]). A key held down counts the same way, and not
//!   while a text field has the keyboard, where it is typing ([`key_held`]). Shortcuts are
//!   keys too: read under a modal or while a popup is open, they do not fire; read in the
//!   modal, they do.
//! - Keys reach a popup (a menu, a submenu, a list or a box shown over the page) while no
//!   modal is above it and the keyboard is with it: a widget on it holds focus, or it is the
//!   top popup ([`keys_reach_popup`], [`take_popup_key`]).
//! - Escape and Enter are taken by the innermost holder, drawn first ([`take_key`]): the
//!   dialog or window around it never sees them. A modal takes its own keys as it was shown:
//!   the top one, with no popup open ([`take_modal_key`], and for a dialog
//!   [`DialogResponse::take_key`](crate::dialog::DialogResponse::take_key)).

use egui::{Context, Key, LayerId, ModalResponse, Modifiers, Pos2, Rect, Response, Ui};

/// Whether a text field holds the keyboard: keys typed go into it.
pub fn text_input_focused(ctx: &Context) -> bool {
    ctx.text_edit_focused()
}

/// Whether no widget holds keyboard focus at all.
pub fn nobody_focused(ctx: &Context) -> bool {
    ctx.memory(|memory| memory.focused().is_none())
}

/// Whether a press at `at` lands in `rect` of `ui`'s layer: inside it, with that layer the
/// top one under the press (nothing drawn over it there, no modal above it).
pub fn press_lands(ui: &Ui, rect: Rect, at: Pos2) -> bool {
    rect.contains(at) && ui.ctx().layer_id_at(at) == Some(ui.layer_id())
}

/// Where a pointer button was pressed this frame, if it landed in `rect` of `ui`'s layer
/// ([`press_lands`]).
pub fn pressed_in(ui: &Ui, rect: Rect) -> Option<Pos2> {
    landed_in(ui, rect, ui.input(|input| input.pointer.any_pressed()))
}

/// Where a click ended this frame (a press released without a drag), if it landed in `rect`
/// of `ui`'s layer ([`press_lands`]).
pub fn clicked_in(ui: &Ui, rect: Rect) -> Option<Pos2> {
    landed_in(ui, rect, ui.input(|input| input.pointer.any_click()))
}

/// The pointer's place when `happened`, if it landed in `rect` of `ui`'s layer.
fn landed_in(ui: &Ui, rect: Rect, happened: bool) -> Option<Pos2> {
    let at = ui.input(|input| input.pointer.interact_pos()).filter(|_| happened)?;
    press_lands(ui, rect, at).then_some(at)
}

/// Whether keys may reach widgets on `layer`: no modal is above it and no popup is open (a
/// popup takes the keyboard first).
pub fn keys_reach(ctx: &Context, layer: LayerId) -> bool {
    ctx.memory(|memory| memory.is_above_modal_layer(layer)) && !egui::Popup::is_any_open(ctx)
}

/// Whether the keys this frame are `response`'s: it holds focus, or the pointer is over it
/// while no widget holds the keyboard; and keys reach its layer ([`keys_reach`]).
pub fn holds_keys(response: &Response) -> bool {
    let ctx = &response.ctx;
    let nobody = nobody_focused(ctx);
    let pointed = response.hovered() || response.contains_pointer();
    (response.has_focus() || nobody && pointed) && keys_reach(ctx, response.layer_id)
}

/// Whether `key` is held down for `ui`'s layer: keys reach it ([`keys_reach`]) and no text
/// field has the keyboard (a key held there is typing).
pub fn key_held(ui: &Ui, key: Key) -> bool {
    let ctx = ui.ctx();
    keys_reach(ctx, ui.layer_id()) && !text_input_focused(ctx) && ctx.input(|input| input.key_down(key))
}

/// Take `key`, pressed this frame without modifiers, for a holder on `ui`'s layer: whether
/// it was pressed. Taken, it is gone for everything drawn after (an enclosing dialog or
/// window). Never under a modal or while a popup is open ([`keys_reach`]).
pub fn take_key(ui: &Ui, key: Key) -> bool {
    let ctx = ui.ctx();
    keys_reach(ctx, ui.layer_id()) && consume(ctx, key)
}

/// Whether keys reach the popup on `layer` (a menu, a submenu, a list or a box shown over the
/// page): no modal is above it, and the keyboard is with it: a widget on it holds focus, or
/// no other popup is shown over it. A submenu the pointer opened over a focused entry leaves
/// that entry its keys; with no focus on either, the submenu takes them.
pub fn keys_reach_popup(ctx: &Context, layer: LayerId) -> bool {
    let focused = ctx.memory(|memory| memory.focused()).and_then(|id| ctx.read_response(id));
    let holds_focus = focused.is_some_and(|widget| widget.layer_id == layer);
    ctx.memory(|memory| {
        let over = |above: &LayerId| {
            above.order == layer.order && memory.areas().is_visible(above) && memory.allows_interaction(*above)
        };
        let top = !memory.layer_ids().skip_while(|it| *it != layer).skip(1).any(|above| over(&above));
        memory.is_above_modal_layer(layer) && (holds_focus || top)
    })
}

/// Take `key`, pressed this frame without modifiers, for the popup `ui` draws: whether it
/// was pressed. Taken, it is gone for everything drawn after. Only while keys reach that
/// popup ([`keys_reach_popup`]).
pub fn take_popup_key(ui: &Ui, key: Key) -> bool {
    let ctx = ui.ctx();
    keys_reach_popup(ctx, ui.layer_id()) && consume(ctx, key)
}

/// Take `key`, pressed this frame without modifiers, for the modal `modal` answers for:
/// whether it was pressed. Only when, as it was shown, it was the top modal and no popup was
/// open: a popup that this key closed while the modal's contents were drawn was still open
/// then, and keeps it.
pub fn take_modal_key<T>(modal: &ModalResponse<T>, key: Key) -> bool {
    take_shown_modal_key(&modal.response.ctx, modal.is_top_modal, modal.any_popup_open, key)
}

/// Take `key`, pressed this frame without modifiers, for a modal that, as it was shown, was
/// the top one (`is_top_modal`) with a popup open or not (`any_popup_open`): the rule of
/// [`take_modal_key`] and of [`DialogResponse::take_key`](crate::dialog::DialogResponse::take_key).
pub(crate) fn take_shown_modal_key(ctx: &Context, is_top_modal: bool, any_popup_open: bool, key: Key) -> bool {
    is_top_modal && !any_popup_open && consume(ctx, key)
}

/// Take `key`, pressed this frame without modifiers, from the frame's input.
fn consume(ctx: &Context, key: Key) -> bool {
    ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key))
}

#[cfg(test)]
mod tests;
