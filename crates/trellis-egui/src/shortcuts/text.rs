//! Shortcuts as people read them (`Ctrl+Y / Ctrl+Shift+Z`, ⌘ on macOS) and as settings keep
//! them (`Ctrl+Shift+Z` on every system).

use egui::Key;

use super::{Chord, Mods, Shortcut, Words, effective, is_modifier};

/// How Ctrl / ⌘ is written before a key: `⌘` on macOS, else `Ctrl+`.
fn command_prefix() -> &'static str {
    if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" }
}

/// A key as people read it (`Esc`, `PageUp`, `,`, `→`): arrows as arrows, not egui's
/// triangles (`⏵`).
fn key_name(key: Key) -> String {
    match key {
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::ArrowUp => "↑".into(),
        Key::ArrowDown => "↓".into(),
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Delete => "Delete".into(),
        Key::Backspace => "Backspace".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
        Key::Comma => ",".into(),
        other => other.symbol_or_name().to_string(),
    }
}

/// A chord as people read it: `Ctrl+Shift+Z`, `⌘Z`, `Alt+1`, `Shift+F5`.
pub fn chord_text(chord: &Chord) -> String {
    let key = key_name(chord.key);
    let command = command_prefix();
    match chord.mods {
        Mods::Plain | Mods::Any => key,
        Mods::Shift => format!("Shift+{key}"),
        Mods::Command => format!("{command}{key}"),
        Mods::CommandShift => format!("{command}Shift+{key}"),
        Mods::CommandAlt => format!("{command}Alt+{key}"),
        Mods::Alt => format!("Alt+{key}"),
    }
}

/// The keys of a shortcut as shown to people: "Ctrl+Y / Ctrl+Shift+Z"; its own `text` in
/// `words` when the chords alone do not say it.
pub fn keys_text(shortcut: &Shortcut, words: Words) -> String {
    match shortcut.text {
        Some(text) => words(text),
        None => effective(shortcut).iter().map(chord_text).collect::<Vec<_>>().join(" / "),
    }
}

/// Keys and actions, one shortcut per line, for an editor's help text: `Delete / Backspace
/// Delete the shape` and `Ctrl+Z Undo` on two lines.
pub fn hint(shortcuts: &[&Shortcut], words: Words) -> String {
    shortcuts
        .iter()
        .map(|shortcut| format!("{} {}", keys_text(shortcut, words), words(shortcut.action)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Read `Ctrl+Shift+Z`, `Alt+ArrowRight`, `Shift+F5`, `B` (what [`chord_name`] writes).
pub fn parse_chord(text: &str) -> Option<Chord> {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let (key, mods) = parts.split_last()?;
    let key = Key::from_name(key).filter(|key| !is_modifier(*key))?;
    let mods = match *mods {
        [] => Mods::Plain,
        ["Shift"] => Mods::Shift,
        ["Ctrl"] => Mods::Command,
        ["Ctrl", "Shift"] => Mods::CommandShift,
        ["Ctrl", "Alt"] => Mods::CommandAlt,
        ["Alt"] => Mods::Alt,
        _ => return None,
    };
    Some(Chord { key, mods })
}

/// A chord as settings keep it, the same on every system (`Ctrl` is ⌘ on macOS), unlike
/// [`chord_text`].
pub fn chord_name(chord: &Chord) -> String {
    let key = chord.key.name();
    match chord.mods {
        Mods::Plain | Mods::Any => key.to_string(),
        Mods::Shift => format!("Shift+{key}"),
        Mods::Command => format!("Ctrl+{key}"),
        Mods::CommandShift => format!("Ctrl+Shift+{key}"),
        Mods::CommandAlt => format!("Ctrl+Alt+{key}"),
        Mods::Alt => format!("Alt+{key}"),
    }
}
