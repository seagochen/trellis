//! Changing keys in a program's preferences: the table grouped as the
//! program's [`Group`]s list it, a key recorded for a shortcut, refused when it would also
//! fire another one there.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Key, Modifiers, RichText, Ui};

use super::{
    Chord, Group, Mods, Shortcut, Words, chord_text, conflict_in, is_modifier, keys_text, overrides, rebindable,
};
use crate::controls::{ButtonVariant, enabled_button};
use crate::feedback::error_text;
use crate::look::{Palette, SHORTCUT_ACTION_MIN_WIDTH, SHORTCUT_KEYS_WIDTH, SHORTCUT_RESET_WIDTH, SPACE_S, SPACE_XS};

/// Changing keys: the shortcut waiting for its new key, and why the last one was refused.
#[derive(Default)]
pub struct Rebinding {
    recording: Option<&'static str>,
    refused: Option<String>,
}

impl Rebinding {
    /// What saving the bindings answered: why it failed, if it did.
    pub fn saved(&mut self, result: Result<(), String>) {
        if let Err(problem) = result {
            self.refused = Some(problem);
        }
    }

    /// The shortcut waiting for its new key, if one is.
    pub fn waiting(&self) -> Option<&'static str> {
        self.recording
    }
}

/// A key is being recorded: no shortcut fires on it.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// Whether a key is being recorded for a new binding, anywhere in the process: while one is,
/// no shortcut fires in any egui `Context` of it (a process serves one program).
pub fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

impl Drop for Rebinding {
    // Preferences closed while recording: the keys work again.
    fn drop(&mut self) {
        if self.recording.is_some() {
            RECORDING.store(false, Ordering::Relaxed);
        }
    }
}

/// The chord a key press makes: Shift alone and Shift with Alt are what they are; Shift
/// with Ctrl and Alt is kept as Ctrl and Alt (a chord of ours has no third modifier).
pub fn recorded(key: Key, modifiers: &Modifiers) -> Chord {
    let mods = match (modifiers.command, modifiers.shift, modifiers.alt) {
        (true, _, true) => Mods::CommandAlt,
        (true, true, false) => Mods::CommandShift,
        (true, false, false) => Mods::Command,
        (false, _, true) => Mods::Alt,
        (false, true, false) => Mods::Shift,
        (false, false, false) => Mods::Plain,
    };
    Chord { key, mods }
}

/// The key a new binding takes from these events: the first one pressed that is not a
/// modifier, with the modifiers held.
pub fn pressed_key(events: &[egui::Event]) -> Option<(Key, Modifiers)> {
    events.iter().find_map(|event| match event {
        egui::Event::Key { key, pressed: true, modifiers, .. } if !is_modifier(*key) => Some((*key, *modifiers)),
        _ => None,
    })
}

/// The table of `groups`, as a program's preferences show it: a key button starts recording
/// the shortcut's new key (Esc stops), refused when it would also fire another shortcut
/// there; a reset per row and for all. `words` say the program's message ids. The bindings
/// to save when they changed ([`Rebinding::saved`] takes the answer); they are not used
/// before the program calls [`super::use_overrides`].
pub fn table_ui(
    ui: &mut Ui,
    groups: &[Group],
    words: Words,
    rebinding: &mut Rebinding,
) -> Option<BTreeMap<String, Chord>> {
    let mut overrides = overrides();
    let mut changed = record(ui, groups, words, rebinding, &mut overrides);
    let trellis = crate::words();
    ui.horizontal(|ui| {
        ui.label(RichText::new(trellis.text("trellis-shortcuts-hint")).small().color(Palette::of(ui).text_muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let reset = trellis.text("trellis-shortcuts-reset-all");
            if enabled_button(ui, !overrides.is_empty(), reset, ButtonVariant::Secondary).clicked() {
                overrides.clear();
                rebinding.refused = None;
                changed = true;
            }
        });
    });
    if let Some(refused) = &rebinding.refused {
        error_text(ui, refused.as_str());
    }
    // A shortcut listed in several groups is one binding: shown once per group.
    for group in groups {
        ui.add_space(SPACE_S);
        ui.label(RichText::new(words(group.title)).strong());
        for shortcut in group.shortcuts {
            changed |= row_ui(ui, shortcut, words, rebinding, &mut overrides);
        }
    }
    RECORDING.store(rebinding.recording.is_some(), Ordering::Relaxed);
    changed.then_some(overrides)
}

/// The key pressed while recording, taken before any shortcut sees it: Esc stops, another
/// key is bound unless it clashes (then why is kept). Whether the bindings changed.
fn record(
    ui: &Ui,
    groups: &[Group],
    words: Words,
    rebinding: &mut Rebinding,
    overrides: &mut BTreeMap<String, Chord>,
) -> bool {
    let Some(action) = rebinding.recording else { return false };
    let pressed = ui.ctx().input_mut(|input| {
        let found = pressed_key(&input.events);
        input.events.retain(|event| !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)));
        found
    });
    let Some((key, modifiers)) = pressed else { return false };
    rebinding.recording = None;
    if key == Key::Escape {
        return false;
    }
    let chord = recorded(key, &modifiers);
    if let Some(other) = conflict_in(groups, overrides, action, &chord) {
        let keys = chord_text(&chord);
        let refused = crate::words()
            .text_with("trellis-shortcut-conflict", &[("keys", keys.as_str().into()), ("action", words(other).into())]);
        rebinding.refused = Some(refused);
        return false;
    }
    let default = groups
        .iter()
        .flat_map(|group| group.shortcuts.iter())
        .find(|shortcut| shortcut.action == action)
        .is_some_and(|shortcut| shortcut.chords == [chord]);
    if default {
        overrides.remove(action);
    } else {
        overrides.insert(action.to_string(), chord);
    }
    rebinding.refused = None;
    true
}

/// One shortcut's row: its keys (a button to change them when they can be)
/// in a column of their own, what it does wrapped in the width left, so that no row widens
/// the dialog, and a reset once changed. Whether the bindings changed.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
fn row_ui(
    ui: &mut Ui,
    shortcut: &'static Shortcut,
    words: Words,
    rebinding: &mut Rebinding,
    overrides: &mut BTreeMap<String, Chord>,
) -> bool {
    let palette = Palette::of(ui);
    let trellis = crate::words();
    let mut changed = false;
    ui.horizontal_top(|ui| {
        let text = RichText::new(keys_text(shortcut, words)).monospace().color(palette.accent_ink);
        let layout = egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true);
        ui.allocate_ui_with_layout(egui::vec2(SHORTCUT_KEYS_WIDTH, 0.0), layout, |ui| {
            ui.set_width(SHORTCUT_KEYS_WIDTH);
            if !rebindable(shortcut) {
                ui.add(egui::Label::new(text).wrap());
                return;
            }
            let recording = rebinding.recording == Some(shortcut.action);
            let shown = if recording { RichText::new(trellis.text("trellis-shortcut-press")).italics() } else { text };
            let button = ui.add(egui::Button::new(shown).selected(recording));
            if button.on_hover_text(trellis.text("trellis-shortcut-change")).clicked() {
                rebinding.recording = if recording { None } else { Some(shortcut.action) };
                rebinding.refused = None;
            }
        });
        let width = (ui.available_width() - SHORTCUT_RESET_WIDTH).max(SHORTCUT_ACTION_MIN_WIDTH);
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(words(shortcut.action)).wrap());
        });
        if overrides.contains_key(shortcut.action) && ui.small_button(trellis.text("trellis-shortcut-reset")).clicked()
        {
            overrides.remove(shortcut.action);
            changed = true;
        }
    });
    ui.add_space(SPACE_XS);
    changed
}
