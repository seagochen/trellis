//! Reading the keys pressed this frame: a shortcut hit, a chord hit, a digit, the arrows'
//! nudge. No key fires while one is being recorded for a new binding, nor where keys do not
//! reach the `Ui` it is read in: under a modal or while a popup is open
//! ([`crate::input::keys_reach`]); read in the modal, it fires. Keys that do not fire while
//! typing pause while a text field has the keyboard ([`crate::input::text_input_focused`]); a
//! button or view holding focus does not pause them.

use egui::{Key, Ui};

use super::{Chord, Shortcut, effective, recording};
use crate::input::{keys_reach, text_input_focused};

/// Whether keys pressed now fire nothing read in `ui`: one is being recorded, keys do not
/// reach `ui`'s layer, or `typing` pauses them and a text field has the keyboard.
fn paused(ui: &Ui, typing: bool) -> bool {
    let ctx = ui.ctx();
    recording(ctx) || !keys_reach(ctx, ui.layer_id()) || typing && text_input_focused(ctx)
}

/// Was `chord` pressed this frame? The presses a held key repeats count too, unless `once`.
///
/// Uses the modifiers recorded on the key event itself: when a frame is slow, a whole
/// Ctrl+Enter (press and release) can arrive within one frame, and the frame-end modifier
/// state no longer shows Ctrl.
fn pressed_as(ctx: &egui::Context, chord: &Chord, once: bool) -> bool {
    ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(event, egui::Event::Key { key, pressed: true, repeat, modifiers, .. }
                if *key == chord.key && !(once && *repeat) && chord.mods.matches(modifiers))
        })
    })
}

/// Whether one of the shortcut's chords was pressed this frame.
pub fn hit(ui: &Ui, shortcut: &Shortcut) -> bool {
    hit_as(ui, shortcut, false)
}

/// As [`hit`], but a chord held down fires once, not again as its key repeats: for a
/// shortcut that acts and moves on, as submit does, where next and previous
/// keep stepping while held.
pub fn hit_once(ui: &Ui, shortcut: &Shortcut) -> bool {
    hit_as(ui, shortcut, true)
}

/// Whether one of the shortcut's chords was pressed this frame; its repeats too, unless
/// `once`.
fn hit_as(ui: &Ui, shortcut: &Shortcut, once: bool) -> bool {
    if paused(ui, !shortcut.while_typing) {
        return false;
    }
    effective(shortcut).iter().any(|chord| pressed_as(ui.ctx(), chord, once))
}

/// Whether `chord` was pressed this frame (its repeats too), typing or not: a code editor's
/// keys, which no binding replaces. Never while a key is being recorded, nor where keys do not
/// reach `ui`.
pub fn chord_hit(ui: &Ui, chord: &Chord) -> bool {
    !paused(ui, false) && pressed_as(ui.ctx(), chord, false)
}

/// How far the arrow keys move a selected thing this frame: one point a
/// press, ten with Shift. Not with Ctrl / ⌘ or Alt (Alt + arrows go elsewhere), nor while
/// typing or recording a key, nor where keys do not reach `ui`.
pub fn nudge(ui: &Ui) -> Option<egui::Vec2> {
    if paused(ui, true) {
        return None;
    }
    let mut total = egui::Vec2::ZERO;
    ui.input(|input| {
        for event in &input.events {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = event else { continue };
            if modifiers.command || modifiers.alt {
                continue;
            }
            let step = if modifiers.shift { 10.0 } else { 1.0 };
            match key {
                Key::ArrowLeft => total.x -= step,
                Key::ArrowRight => total.x += step,
                Key::ArrowUp => total.y -= step,
                Key::ArrowDown => total.y += step,
                _ => {}
            }
        }
    });
    (total != egui::Vec2::ZERO).then_some(total)
}

/// The thing picked with a 1–9 shortcut among `count`: a digit beyond them does nothing.
pub fn pick(ui: &Ui, shortcut: &Shortcut, count: usize) -> Option<usize> {
    digit(ui, shortcut).filter(|index| *index < count)
}

/// The 0-based index of the chord pressed of a shortcut of several (1–9).
pub fn digit(ui: &Ui, shortcut: &Shortcut) -> Option<usize> {
    if paused(ui, !shortcut.while_typing) {
        return None;
    }
    shortcut.chords.iter().position(|chord| pressed_as(ui.ctx(), chord, false))
}
