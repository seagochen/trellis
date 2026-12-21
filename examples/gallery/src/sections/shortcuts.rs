//! Shortcuts: chords as people read them and as key caps, the table that changes the user's
//! bindings (with its conflict check), and the sheet that lists them.

use egui::{Grid, Key, RichText, Ui, Vec2};
use trellis::egui::controls;
use trellis::egui::look::{self as tokens, Palette};
use trellis::egui::shortcuts::{
    self, Chord, Group, Mods, Rebinding, Shortcut, chord, digits, gesture, keys, plain, typed,
};

use super::{caption, group};
use crate::words::shortcut_words;

/// Save the project.
const SAVE: Shortcut = typed("gallery-save", &[chord(Key::S, Mods::Command)]);
/// Find in the project.
const FIND: Shortcut = typed("gallery-find", &[chord(Key::F, Mods::CommandShift)]);
/// Show the next image.
const NEXT: Shortcut = keys("gallery-next-image", &[plain(Key::ArrowRight), plain(Key::D)]);
/// Choose a class by its number.
const CLASS: Shortcut = digits("gallery-choose-class");
/// Undo while the canvas has the keyboard.
const UNDO: Shortcut = keys("gallery-undo", &[chord(Key::Z, Mods::Command)]);
/// Pan the canvas.
const PAN: Shortcut = gesture("gallery-pan", "Space + drag");

/// The example's groups: app-wide keys, and a canvas's own.
const GROUPS: [Group; 2] = [
    Group { title: "gallery-everywhere", editor: None, page: false, shortcuts: &[&SAVE, &FIND] },
    Group { title: "gallery-canvas", editor: Some("canvas"), page: false, shortcuts: &[&NEXT, &CLASS, &UNDO, &PAN] },
];

/// What the bindings table keeps, and the last shortcut pressed.
#[derive(Default)]
pub struct State {
    rebinding: Rebinding,
    pressed: Option<&'static str>,
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    for shortcut in GROUPS.iter().flat_map(|group| group.shortcuts) {
        if shortcuts::hit(ui, shortcut) {
            state.pressed = Some(shortcut.action);
        }
    }
    group(ui, "Chords and key caps", |ui| {
        let palette = Palette::of(ui);
        Grid::new("gallery-chords").num_columns(3).spacing(Vec2::new(tokens::SPACE_L, tokens::SPACE_XS)).show(
            ui,
            |ui| {
                for shortcut in GROUPS.iter().flat_map(|group| group.shortcuts) {
                    ui.label(shortcut_words(shortcut.action));
                    let text = shortcuts::keys_text(shortcut, shortcut_words);
                    ui.label(RichText::new(&text).color(palette.text_muted));
                    shortcuts::keycaps(ui, &text);
                    ui.end_row();
                }
            },
        );
        let parsed = shortcuts::parse_chord("Ctrl+Shift+P").map(|chord: Chord| shortcuts::chord_name(&chord));
        caption(ui, &format!("parse_chord(\"Ctrl+Shift+P\") then chord_name: {parsed:?}"));
        let pressed = state.pressed.map_or("none yet".to_string(), shortcut_words);
        caption(ui, &format!("Last pressed here: {pressed}. Try Ctrl+S, → or 1."));
    });
    group(ui, "Bindings table", |ui| {
        ui.set_max_width(tokens::DIALOG_WIDE_WIDTH);
        if let Some(changed) = shortcuts::bindings_table(ui, &GROUPS, shortcut_words, &mut state.rebinding) {
            shortcuts::use_overrides(&changed);
            state.rebinding.saved(Ok(()));
        }
        // A button showing the keys of its shortcut as bound now: rebound above, it follows.
        let save = shortcuts::keys_text(&SAVE, shortcut_words);
        controls::Button::new(shortcut_words(SAVE.action))
            .keys(save)
            .variant(controls::ButtonVariant::Primary)
            .show(ui);
    });
    group(ui, "Shortcut sheet", |ui| {
        if controls::secondary_button(ui, "Show the shortcut sheet").clicked() {
            shortcuts::set_sheet_open(true);
        }
    });
    let groups: Vec<&Group> = GROUPS.iter().collect();
    shortcuts::sheet(ui.ctx(), &groups, "Keys are changed in the bindings table.", shortcut_words);
}

#[cfg(test)]
mod tests {
    use egui::Shape;
    use trellis::egui::look::Theme;

    use super::{State, show};
    use crate::sections::painted;

    /// The bindings table says how to change a key itself: the page adds no second line
    /// saying it again.
    #[test]
    fn how_to_change_a_key_is_said_once() {
        let mut state = State::default();
        let shapes = painted(Theme::ALL[0], |ui| show(ui, &mut state));
        let telling = shapes
            .iter()
            .filter(|(_, shape)| matches!(shape, Shape::Text(text) if text.galley.text().starts_with("Click a")))
            .count();
        assert_eq!(telling, 1);
    }
}
