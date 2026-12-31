//! Changing keys in a program's preferences: the table grouped as the
//! program's [`Group`]s list it, a key recorded for a shortcut, refused when it would also
//! fire another one there.

use std::collections::BTreeMap;

use egui::{Key, Modifiers, RichText, Ui};

use super::{
    Chord, Group, Mods, Shortcut, Words, chord_text, conflict_in, is_modifier, keycaps, keys_text, overrides,
    rebindable,
};
use crate::controls::{Button, ButtonVariant};
use crate::feedback::error_text;
use crate::look::{
    Density, Palette, SHORTCUT_ACTION_MIN_WIDTH, SHORTCUT_KEYS_WIDTH, SHORTCUT_RESET_WIDTH, SPACE_S, SPACE_XS,
};

/// Changing keys: the shortcut waiting for its new key, and why the last one was refused.
///
/// A key is recorded only while [`bindings_table`] draws the table: from the frame its key button
/// is clicked until a key is taken, Esc stops it, or a frame passes without the table (the
/// program closed its preferences). The program may keep its `Rebinding` across closing and
/// opening them; nothing needs calling when they close.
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

    /// The shortcut waiting for its new key in `ctx`, if one is ([`recording`]).
    pub fn waiting(&self, ctx: &egui::Context) -> Option<&'static str> {
        self.recording.filter(|_| recording(ctx))
    }
}

/// Where `ctx` keeps the root viewport's frame in which [`bindings_table`] last drew the table
/// recording a key.
fn recorded_in() -> egui::Id {
    egui::Id::new("trellis-shortcuts-recording")
}

/// The frame of `ctx`'s root viewport (the preferences may be drawn in another viewport).
fn frame(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

/// Whether a key is being recorded for a new binding in `ctx`: the table recorded one in this
/// frame or the one before. No shortcut fires meanwhile ([`super::hit`] and the other
/// queries); once a frame has passed without the table, the keys work again.
pub fn recording(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<u64>(recorded_in())).is_some_and(|drawn| drawn + 1 >= frame(ctx))
}

/// The chord a key press makes: Shift alone and Shift with Alt are what they are; Shift
/// with Ctrl and Alt is kept as Ctrl and Alt (a chord of ours has no third modifier).
pub fn recorded(key: Key, modifiers: &Modifiers) -> Chord {
    let mods = match (modifiers.command, modifiers.shift, modifiers.alt) {
        (true, _, true) => Mods::CommandAlt,
        (true, true, false) => Mods::CommandShift,
        (true, false, false) => Mods::Command,
        (false, true, true) => Mods::AltShift,
        (false, false, true) => Mods::Alt,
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
pub fn bindings_table(
    ui: &mut Ui,
    groups: &[Group],
    words: Words,
    rebinding: &mut Rebinding,
) -> Option<BTreeMap<String, Chord>> {
    let ctx = ui.ctx().clone();
    if !recording(&ctx) {
        // The table was closed while recording: that key is no longer awaited.
        rebinding.recording = None;
    }
    let mut overrides = overrides();
    let mut changed = record(ui, groups, words, rebinding, &mut overrides);
    let trellis = crate::words();
    ui.horizontal(|ui| {
        ui.label(RichText::new(trellis.text("trellis-shortcuts-hint")).small().color(Palette::of(ui).text_muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let reset = trellis.text("trellis-shortcuts-reset-all");
            let any = !overrides.is_empty();
            if crate::layout::enabled(ui, any, |ui| Button::new(reset).show(ui)).inner.clicked() {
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
    let drawn = frame(&ctx);
    ctx.data_mut(|data| {
        if rebinding.recording.is_some() {
            data.insert_temp(recorded_in(), drawn);
        } else {
            data.remove::<u64>(recorded_in());
        }
    });
    changed.then_some(overrides)
}

/// The key pressed while recording, taken before any shortcut sees it while keys reach the
/// table ([`crate::input::keys_reach`]): Esc stops, another key is bound unless it clashes
/// (then why is kept). Whether the bindings changed.
fn record(
    ui: &Ui,
    groups: &[Group],
    words: Words,
    rebinding: &mut Rebinding,
    overrides: &mut BTreeMap<String, Chord>,
) -> bool {
    let Some(action) = rebinding.recording else { return false };
    if !crate::input::keys_reach(ui.ctx(), ui.layer_id()) {
        return false;
    }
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

/// One shortcut's row, its parts centred on one line: its keys in a column of their own (a
/// button that records new ones when they can be changed, else the keys as caps, as the sheet
/// shows them), what it does wrapped in the width left, so that no row widens the dialog, and
/// a reset once changed. Whether the bindings changed.
fn row_ui(
    ui: &mut Ui,
    shortcut: &'static Shortcut,
    words: Words,
    rebinding: &mut Rebinding,
    overrides: &mut BTreeMap<String, Chord>,
) -> bool {
    let trellis = crate::words();
    let mut changed = false;
    ui.horizontal(|ui| {
        // Both columns a control high at least, centred on the row: one line for all.
        let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
        ui.allocate_ui_with_layout(egui::vec2(SHORTCUT_KEYS_WIDTH, Density::of(ui).control_height()), layout, |ui| {
            ui.set_width(SHORTCUT_KEYS_WIDTH);
            if !rebindable(shortcut) {
                keycaps(ui, &keys_text(shortcut, words));
                return;
            }
            let recording = rebinding.recording == Some(shortcut.action);
            let (shown, variant) = if recording {
                (trellis.text("trellis-shortcut-press"), ButtonVariant::Primary)
            } else {
                (keys_text(shortcut, words), ButtonVariant::Secondary)
            };
            let key = Button::new(shown).variant(variant).show(ui);
            if key.on_hover_text(trellis.text("trellis-shortcut-change")).clicked() {
                rebinding.recording = if recording { None } else { Some(shortcut.action) };
                rebinding.refused = None;
            }
        });
        let width = (ui.available_width() - SHORTCUT_RESET_WIDTH).max(SHORTCUT_ACTION_MIN_WIDTH);
        ui.allocate_ui_with_layout(egui::vec2(width, Density::of(ui).control_height()), layout, |ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(words(shortcut.action)).wrap());
        });
        let reset = trellis.text("trellis-shortcut-reset");
        if overrides.contains_key(shortcut.action) && Button::new(reset).compact().show(ui).clicked() {
            overrides.remove(shortcut.action);
            changed = true;
        }
    });
    ui.add_space(SPACE_XS);
    changed
}
