//! Shortcuts as people read them (`Ctrl+Y / Ctrl+Shift+Z`, ⌘ on macOS and iOS) and as settings keep
//! them (`Ctrl+Shift+Z` on every system).

use egui::Key;

use super::{Chord, Mods, Shortcut, Words, effective, is_modifier};

/// The command key's cap: `⌘` on Apple's systems (macOS, and iOS with a keyboard), else `Ctrl`.
fn command_cap() -> &'static str {
    if cfg!(any(target_os = "macos", target_os = "ios")) { "⌘" } else { "Ctrl" }
}

/// Every modifier's cap, on any system: what [`chord_caps`] reads before a key.
const MODIFIER_CAPS: [&str; 4] = ["⌘", "Ctrl", "Shift", "Alt"];

/// The caps of the modifiers `mods` asks for, in the order written.
fn modifier_caps(mods: Mods) -> Vec<&'static str> {
    let command = command_cap();
    match mods {
        Mods::Plain | Mods::Any => Vec::new(),
        Mods::Shift => vec!["Shift"],
        Mods::Command => vec![command],
        Mods::CommandShift => vec![command, "Shift"],
        Mods::CommandAlt => vec![command, "Alt"],
        Mods::Alt => vec!["Alt"],
        Mods::AltShift => vec!["Alt", "Shift"],
    }
}

/// How a modifier's cap is written before what follows it: `⌘` joins it directly, a named
/// one with `+` (`⌘Shift+Z`, `Ctrl+Shift+Z`).
fn written(cap: &str) -> String {
    if cap == "⌘" { cap.to_string() } else { format!("{cap}+") }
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

/// A chord as people read it: `Ctrl+Shift+Z`, `⌘Z`, `Alt+1`, `Shift+F5`, `Ctrl++`.
pub fn chord_text(chord: &Chord) -> String {
    let mut text: String = modifier_caps(chord.mods).into_iter().map(written).collect();
    text.push_str(&key_name(chord.key));
    text
}

/// The modifier `text` begins with as [`chord_text`] writes it, and what follows it; none
/// when nothing follows (`Shift` alone is a key's name).
fn leading_modifier(text: &str) -> Option<(&'static str, &str)> {
    MODIFIER_CAPS.iter().find_map(|cap| {
        let after = text.strip_prefix(written(cap).as_str())?.trim_start();
        (!after.is_empty()).then_some((*cap, after))
    })
}

/// The key caps of one chord as people read it (an alternative of [`keys_text`]): each
/// modifier [`chord_text`] writes, then the key, which may be `+` itself (`Ctrl++`). What
/// follows the modifiers in a program's own words is split at `+` (`Space + drag`).
pub(crate) fn chord_caps(text: &str) -> Vec<&str> {
    let mut caps = Vec::new();
    let mut rest = text.trim();
    while let Some((cap, after)) = leading_modifier(rest) {
        caps.push(cap);
        rest = after;
    }
    let keys: Vec<&str> = rest.split('+').map(str::trim).filter(|key| !key.is_empty()).collect();
    if keys.is_empty() && !rest.is_empty() {
        caps.push(rest);
    } else {
        caps.extend(keys);
    }
    caps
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

/// Read `Ctrl+Shift+Z`, `Alt+ArrowRight`, `Alt+Shift+K`, `Shift+F5`, `B` (what
/// [`chord_name`] writes).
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
        ["Alt", "Shift"] => Mods::AltShift,
        _ => return None,
    };
    Some(Chord { key, mods })
}

/// A chord as settings keep it, the same on every system (`Ctrl` is ⌘ on macOS and iOS), unlike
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
        Mods::AltShift => format!("Alt+Shift+{key}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever the modifiers and the key, `+` and `=` too, the caps read back from a chord's
    /// text are its modifiers and its key.
    #[test]
    fn a_chord_s_text_splits_back_into_its_caps() {
        let all = [
            Mods::Plain,
            Mods::Shift,
            Mods::Command,
            Mods::CommandShift,
            Mods::CommandAlt,
            Mods::Alt,
            Mods::AltShift,
            Mods::Any,
        ];
        for mods in all {
            for key in [Key::Z, Key::Plus, Key::Minus, Key::Equals, Key::F5, Key::ArrowUp, Key::Comma] {
                let chord = Chord { key, mods };
                let text = chord_text(&chord);
                let name = key_name(key);
                let mut expected = modifier_caps(mods);
                expected.push(&name);
                assert_eq!(chord_caps(&text), expected, "{text}");
            }
        }
    }

    /// Either system's way of writing them, and a program's own words.
    #[test]
    fn caps_are_read_by_modifier_not_by_plus() {
        assert_eq!(chord_caps("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(chord_caps("⌘Shift+Z"), ["⌘", "Shift", "Z"]);
        assert_eq!(chord_caps("⌘+"), ["⌘", "+"]);
        assert_eq!(chord_caps("Ctrl+Shift+Z"), ["Ctrl", "Shift", "Z"]);
        assert_eq!(chord_caps("Space + drag"), ["Space", "drag"]);
        assert_eq!(chord_caps("1–9"), ["1–9"]);
        assert_eq!(chord_caps("Shift"), ["Shift"]);
    }
}
