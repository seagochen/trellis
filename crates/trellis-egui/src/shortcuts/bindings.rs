//! The user's bindings: a shortcut's keys replaced by one chord, kept by the
//! shortcut's action id, and the conflicts a new binding must not make. How they are saved
//! (a settings file's format) is the program's; [`super::chord_name`] and
//! [`super::parse_chord`] write and read each chord.

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

use egui::{Key, Modifiers};

use super::{Chord, Group, Shortcut};

/// The user's bindings, by action id: each replaces that shortcut's chords with one.
pub(super) static OVERRIDES: RwLock<BTreeMap<String, Chord>> = RwLock::new(BTreeMap::new());

/// Use `overrides` from now on: what the settings hold, or what the table just changed. A
/// thread that panicked while holding the bindings leaves them as they were, still in use.
///
/// The bindings are the whole process's, not one egui `Context`'s: a process serves one
/// program, so two programs in one process share them.
pub fn use_overrides(overrides: &BTreeMap<String, Chord>) {
    *OVERRIDES.write().unwrap_or_else(PoisonError::into_inner) = overrides.clone();
}

/// The user's bindings in use, the whole process's ([`use_overrides`]).
pub fn overrides() -> BTreeMap<String, Chord> {
    OVERRIDES.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Whether people may bind other keys to it: one with keys of its own (not 1–9, not a mouse
/// gesture).
pub fn rebindable(shortcut: &Shortcut) -> bool {
    shortcut.text.is_none() && !shortcut.chords.is_empty()
}

/// What `shortcut` is bound to under `overrides`.
pub fn effective_in(overrides: &BTreeMap<String, Chord>, shortcut: &Shortcut) -> Vec<Chord> {
    match overrides.get(shortcut.action).filter(|_| rebindable(shortcut)) {
        Some(chord) => vec![*chord],
        None => shortcut.chords.to_vec(),
    }
}

/// What `shortcut` is bound to now: the user's chord, else its defaults.
pub fn effective(shortcut: &Shortcut) -> Vec<Chord> {
    effective_in(&overrides(), shortcut)
}

/// Whether two chords can fire on the same key press: the same key, and some modifiers held
/// that both match ([`super::Mods::matches`], the one rule).
fn overlap(a: &Chord, b: &Chord) -> bool {
    let held =
        |bits: u8| Modifiers { alt: bits & 1 != 0, shift: bits & 2 != 0, command: bits & 4 != 0, ..Modifiers::NONE };
    a.key == b.key && (0..8).map(held).any(|modifiers| a.mods.matches(&modifiers) && b.mods.matches(&modifiers))
}

/// The other shortcut of `groups` that `chord` would also fire, bound to `action` under
/// `overrides`: one in a group with it, or in an app-wide group (those work everywhere); an
/// app-wide one clashes with any. A page's group works only there: its keys and an editor's
/// never fire together. Keys a table's defaults share on purpose (a key whose meaning depends
/// on the editor's state) a new binding may not share.
pub fn conflict_in(
    groups: &[Group],
    overrides: &BTreeMap<String, Chord>,
    action: &str,
    chord: &Chord,
) -> Option<&'static str> {
    let holds = |group: &Group| group.shortcuts.iter().any(|shortcut| shortcut.action == action);
    let global = groups.iter().any(|group| group.app_wide() && holds(group));
    groups
        .iter()
        .filter(|group| global || group.app_wide() || holds(group))
        .flat_map(|group| group.shortcuts.iter())
        .filter(|other| other.action != action)
        .find(|other| effective_in(overrides, other).iter().any(|bound| overlap(bound, chord)))
        .map(|other| other.action)
}

/// A modifier pressed on its own (egui reports it as a key too): part of a
/// chord, never its key.
pub fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}
