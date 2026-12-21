//! Keyboard shortcuts: the
//! chords a program binds, how they read and match a press, the user's own bindings and the
//! conflicts a new one must not make, the table that changes them and the sheet that lists
//! them. A program keeps its own table of shortcuts ([`Shortcut`]s in [`Group`]s) and its
//! words; the names in a shortcut are message ids the program's [`Words`] say.
//!
//! - [`text`]: chords as people read them (`Ctrl+Shift+Z`, `⌘Z`) and as settings keep them;
//! - [`input`]: whether a shortcut was pressed this frame, a digit's pick, the arrows' nudge;
//! - [`bindings`]: the user's bindings, what a shortcut is bound to now, the conflicts;
//! - [`preferences`]: the table that records a new key for a shortcut;
//! - [`sheet()`]: the dialog listing the shortcuts that work where the user is.

pub mod bindings;
pub mod input;
pub mod preferences;
pub mod sheet;
#[cfg(test)]
mod tests;
pub mod text;

use egui::{Key, KeyboardShortcut, Modifiers};

pub use bindings::{conflict_in, effective, effective_in, is_modifier, overrides, rebindable, use_overrides};
pub use input::{chord_hit, digit, hit, hit_once, nudge, pick};
pub use preferences::{Rebinding, bindings_table, recording};
pub use sheet::{keycaps, set_sheet_open, sheet, sheet_open};
pub use text::{chord_name, chord_text, hint, keys_text, parse_chord};

/// What says a message id in the program's words: a shortcut's action, a gesture's keys.
pub type Words = fn(&str) -> String;

/// Which modifiers a chord needs. Ctrl is ⌘ on macOS. Each but [`Mods::Plain`] and
/// [`Mods::Any`] is exact: Alt+K and Alt+Shift+K are two chords, and one press fires only one
/// of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mods {
    /// No Ctrl / ⌘ and no Shift (Alt is ignored).
    Plain,
    /// Shift, without Ctrl / ⌘ or Alt.
    Shift,
    /// Ctrl without Shift or Alt.
    Command,
    /// Ctrl with Shift, without Alt.
    CommandShift,
    /// Ctrl with Alt, without Shift.
    CommandAlt,
    /// Alt without Ctrl / ⌘ or Shift.
    Alt,
    /// Alt with Shift, without Ctrl / ⌘.
    AltShift,
    /// Whatever is held.
    Any,
}

impl Mods {
    /// Whether `modifiers` held are what these need.
    pub fn matches(self, modifiers: &Modifiers) -> bool {
        let (command, shift, alt) = (modifiers.command, modifiers.shift, modifiers.alt);
        match self {
            Mods::Plain => !command && !shift,
            Mods::Shift => shift && !command && !alt,
            Mods::Command => command && !shift && !alt,
            Mods::CommandShift => command && shift && !alt,
            Mods::CommandAlt => command && alt && !shift,
            Mods::Alt => alt && !command && !shift,
            Mods::AltShift => alt && shift && !command,
            Mods::Any => true,
        }
    }

    /// The modifiers to hold for these: what a test presses, what egui consumes.
    pub fn modifiers(self) -> Modifiers {
        match self {
            Mods::Plain | Mods::Any => Modifiers::NONE,
            Mods::Shift => Modifiers::SHIFT,
            Mods::Command => Modifiers::COMMAND,
            Mods::CommandShift => Modifiers::COMMAND | Modifiers::SHIFT,
            Mods::CommandAlt => Modifiers::COMMAND | Modifiers::ALT,
            Mods::Alt => Modifiers::ALT,
            Mods::AltShift => Modifiers::ALT | Modifiers::SHIFT,
        }
    }
}

/// One key with the modifiers it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// The key.
    pub key: Key,
    /// The modifiers it needs.
    pub mods: Mods,
}

impl Chord {
    /// The chord as egui's shortcut: what egui consumes, what a test presses.
    pub fn shortcut(self) -> KeyboardShortcut {
        KeyboardShortcut::new(self.mods.modifiers(), self.key)
    }
}

/// A chord of `key` with `mods`.
pub const fn chord(key: Key, mods: Mods) -> Chord {
    Chord { key, mods }
}

/// `key` alone, not while typing.
pub const fn plain(key: Key) -> Chord {
    Chord { key, mods: Mods::Plain }
}

/// 1 to 9, for a shortcut that picks one of up to nine things.
pub const DIGITS: &[Chord] = &[
    plain(Key::Num1),
    plain(Key::Num2),
    plain(Key::Num3),
    plain(Key::Num4),
    plain(Key::Num5),
    plain(Key::Num6),
    plain(Key::Num7),
    plain(Key::Num8),
    plain(Key::Num9),
];

/// What a shortcut does and the keys or gesture that do it; the bindings the user changed
/// replace `chords` ([`effective`]).
#[derive(Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// What it does, for people: a message id (its binding is kept under it).
    pub action: &'static str,
    /// The keys that do it.
    pub chords: &'static [Chord],
    /// How to write the keys when the chords alone do not say it (digit ranges, mouse
    /// gestures; a message id when it has words); gestures have no chords.
    pub text: Option<&'static str>,
    /// Fires while a text field has focus (only command chords should).
    pub while_typing: bool,
}

/// A shortcut of `chords`, paused while typing.
pub const fn keys(action: &'static str, chords: &'static [Chord]) -> Shortcut {
    Shortcut { action, chords, text: None, while_typing: false }
}

/// A shortcut of `chords` that fires while typing too.
pub const fn typed(action: &'static str, chords: &'static [Chord]) -> Shortcut {
    Shortcut { action, chords, text: None, while_typing: true }
}

/// A shortcut of the keys 1–9 (the nth label, category …).
pub const fn digits(action: &'static str) -> Shortcut {
    Shortcut { action, chords: DIGITS, text: Some("1–9"), while_typing: false }
}

/// A mouse or key gesture a table only describes: `text` says it (a message id when it has
/// words), no chord fires it.
pub const fn gesture(action: &'static str, text: &'static str) -> Shortcut {
    Shortcut { action, chords: &[], text: Some(text), while_typing: false }
}

/// A titled list of shortcuts and where they work.
#[derive(Debug)]
pub struct Group {
    /// Its title: a message id.
    pub title: &'static str,
    /// The editor (a program's id for it) that binds them, if any.
    pub editor: Option<&'static str>,
    /// It works on one page only: its keys clash with its own and the app-wide ones', not
    /// with the editors'.
    pub page: bool,
    /// Its shortcuts.
    pub shortcuts: &'static [&'static Shortcut],
}

impl Group {
    /// Its keys work everywhere: in every editor and on every page.
    pub fn app_wide(&self) -> bool {
        self.editor.is_none() && !self.page
    }
}
