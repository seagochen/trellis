//! Shortcuts: chords read and kept as text, matched against the modifiers of each press, the
//! user's bindings and their conflicts, the table that records a key and the sheet; in both
//! themes, sized from the look. The bindings are the process's, so the tests that touch them
//! take turns.

use std::collections::BTreeMap;
use std::sync::Mutex;

use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};

use super::preferences::{pressed_key, recorded};
use super::*;
use crate::look::SHORTCUT_KEYS_WIDTH;
use crate::testing::{frame_ctx, themed};

/// One test at a time touches the bindings.
static TURN: Mutex<()> = Mutex::new(());

/// A message id as itself.
fn said(id: &str) -> String {
    id.to_string()
}

const UNDO: Shortcut = keys("undo", &[chord(Key::Z, Mods::Command)]);
const REDO: Shortcut = keys("redo", &[chord(Key::Y, Mods::Command), chord(Key::Z, Mods::CommandShift)]);
const SUBMIT: Shortcut = typed("submit", &[chord(Key::Enter, Mods::Command)]);
const SELECT: Shortcut = keys("select", &[plain(Key::V)]);
const RECT: Shortcut = keys("rect", &[plain(Key::R)]);
const LABEL: Shortcut = digits("label");
const PAN: Shortcut = gesture("pan", "Space + drag");
const OPEN: Shortcut = keys("open", &[plain(Key::Enter)]);
const DEBUG: Shortcut = keys("debug", &[plain(Key::F5)]);
const STOP: Shortcut = keys("stop", &[chord(Key::F5, Mods::Shift)]);
const ZOOM: Shortcut = keys("zoom-in", &[chord(Key::Equals, Mods::Command)]);

const GROUPS: &[Group] = &[
    Group { title: "app", editor: None, page: false, shortcuts: &[&UNDO, &REDO, &SUBMIT] },
    Group { title: "boxes", editor: Some("boxes"), page: false, shortcuts: &[&SELECT, &RECT, &LABEL, &PAN] },
    Group { title: "gallery", editor: None, page: true, shortcuts: &[&OPEN] },
];

/// A key event of `key` with `modifiers`, a repeat or not.
fn press(key: Key, modifiers: Modifiers, repeat: bool) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat, modifiers }
}

/// Whether `shortcut` fired in a frame with `events`.
fn fired(ctx: &egui::Context, events: Vec<Event>, check: impl Fn(&egui::Ui) -> bool) -> bool {
    let mut fired = false;
    frame_ctx(ctx, events, |ui| fired = check(ui));
    fired
}

#[test]
fn keys_are_written_the_way_people_read_them_and_kept_the_same_everywhere() {
    let command = if cfg!(any(target_os = "macos", target_os = "ios")) { "⌘" } else { "Ctrl+" };
    assert_eq!(keys_text(&REDO, said), format!("{command}Y / {command}Shift+Z"));
    assert_eq!(keys_text(&LABEL, said), "1–9");
    assert_eq!(keys_text(&PAN, said), "Space + drag");
    assert_eq!(chord_text(&chord(Key::F5, Mods::Shift)), "Shift+F5");
    assert_eq!(chord_text(&plain(Key::ArrowRight)), "→", "an arrow, not egui's triangle");
    assert_eq!(chord_text(&chord(Key::ArrowUp, Mods::Alt)), "Alt+↑");
    assert_eq!(chord_text(&chord(Key::S, Mods::CommandAlt)), format!("{command}Alt+S"));
    assert_eq!(hint(&[&UNDO, &PAN], said), format!("{command}Z undo\nSpace + drag pan"));
    for kept in [
        chord(Key::Z, Mods::CommandShift),
        chord(Key::ArrowRight, Mods::Alt),
        plain(Key::B),
        chord(Key::Comma, Mods::Command),
        chord(Key::F5, Mods::Shift),
        chord(Key::S, Mods::CommandAlt),
        chord(Key::K, Mods::AltShift),
    ] {
        assert_eq!(parse_chord(&chord_name(&kept)), Some(kept), "{}", chord_name(&kept));
    }
    assert_eq!(chord_name(&chord(Key::Z, Mods::CommandShift)), "Ctrl+Shift+Z");
    assert_eq!(parse_chord("Ctrl+Alt+Shift+Q"), None, "no chord of ours");
    assert_eq!(parse_chord("Shift+Alt+Q"), None, "written Alt first");
    assert_eq!(parse_chord("Ctrl+Nope"), None);
    assert_eq!(parse_chord("Ctrl+ControlLeft"), None, "a modifier is never the key");
}

#[test]
fn modifiers_match_as_each_chord_needs() {
    let plain_mods = Mods::Plain;
    assert!(plain_mods.matches(&Modifiers::NONE) && plain_mods.matches(&Modifiers::ALT));
    assert!(!plain_mods.matches(&Modifiers::SHIFT), "Shift+F5 is not F5");
    assert!(!Mods::Command.matches(&(Modifiers::COMMAND | Modifiers::ALT)), "Ctrl+Alt+S is not Ctrl+S");
    assert!(Mods::CommandAlt.matches(&(Modifiers::COMMAND | Modifiers::ALT)));
    assert!(Mods::Shift.matches(&Modifiers::SHIFT) && !Mods::Shift.matches(&(Modifiers::SHIFT | Modifiers::ALT)));
    assert!(!Mods::Alt.matches(&(Modifiers::ALT | Modifiers::SHIFT)), "Alt+Shift+K is not Alt+K");
    assert!(Mods::AltShift.matches(&(Modifiers::ALT | Modifiers::SHIFT)));
    assert!(Mods::Any.matches(&(Modifiers::COMMAND | Modifiers::SHIFT)));
    for mods in
        [Mods::Plain, Mods::Shift, Mods::Command, Mods::CommandShift, Mods::CommandAlt, Mods::Alt, Mods::AltShift]
    {
        assert!(mods.matches(&mods.modifiers()), "{mods:?} is pressed with its own modifiers");
    }
    assert_eq!(chord(Key::S, Mods::CommandAlt).shortcut().modifiers, Modifiers::COMMAND | Modifiers::ALT);
}

#[test]
fn a_shortcut_fires_on_its_chord_and_a_held_one_once_when_asked() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    let ctx = themed(false);
    assert!(fired(&ctx, vec![press(Key::Z, Modifiers::COMMAND, false)], |ui| hit(ui, &UNDO)));
    assert!(!fired(&ctx, vec![press(Key::Z, Modifiers::NONE, false)], |ui| hit(ui, &UNDO)));
    assert!(fired(&ctx, vec![press(Key::Enter, Modifiers::COMMAND, true)], |ui| hit(ui, &SUBMIT)), "repeats");
    assert!(!fired(&ctx, vec![press(Key::Enter, Modifiers::COMMAND, true)], |ui| hit_once(ui, &SUBMIT)));
    assert!(fired(&ctx, vec![press(Key::F5, Modifiers::SHIFT, false)], |ui| hit(ui, &STOP)));
    assert!(!fired(&ctx, vec![press(Key::F5, Modifiers::SHIFT, false)], |ui| hit(ui, &DEBUG)), "one of the two");
    assert!(fired(&ctx, vec![press(Key::F5, Modifiers::NONE, false)], |ui| chord_hit(ui, &DEBUG.chords[0])));
    let third = fired(&ctx, vec![press(Key::Num3, Modifiers::NONE, false)], |ui| pick(ui, &LABEL, 5) == Some(2));
    assert!(third);
    assert!(!fired(&ctx, vec![press(Key::Num7, Modifiers::NONE, false)], |ui| pick(ui, &LABEL, 5).is_some()));
    let nudged = |events| {
        let mut moved = None;
        frame_ctx(&ctx, events, |ui| moved = nudge(ui));
        moved
    };
    assert_eq!(nudged(vec![press(Key::ArrowLeft, Modifiers::SHIFT, false)]), Some(egui::vec2(-10.0, 0.0)));
    assert_eq!(nudged(vec![press(Key::ArrowLeft, Modifiers::ALT, false)]), None);
}

#[test]
fn single_keys_pause_while_typing_and_every_key_while_one_is_recorded() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    let ctx = themed(true);
    let typing_frame = |events, check: fn(&egui::Ui) -> bool| {
        let mut fired = false;
        frame_ctx(&ctx, events, |ui| {
            let mut text = String::new();
            let field = ui.text_edit_singleline(&mut text);
            field.request_focus();
            fired = check(ui);
        });
        fired
    };
    typing_frame(Vec::new(), |_| false);
    assert!(!typing_frame(vec![press(Key::V, Modifiers::NONE, false)], |ui| hit(ui, &SELECT)));
    assert!(typing_frame(vec![press(Key::Enter, Modifiers::COMMAND, false)], |ui| hit(ui, &SUBMIT)));
    ctx.memory_mut(|memory| memory.stop_text_input());
    let mut harness = preferences_harness();
    harness.get_by_label(&chord_text(&plain(Key::R))).click();
    harness.run();
    assert!(recording(&harness.ctx));
    assert!(!recording(&ctx), "recording is the table's context's");
    harness.state_mut().fired.clear();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert!(harness.state().fired.is_empty(), "recording: nothing fires");
    assert!(harness.state().saved.is_none(), "taken by the table, refused there as undo's");
    use_overrides(&BTreeMap::new());
}

/// A button reached with Tab, or a view that takes focus when clicked, holds focus but not
/// the keyboard's text: the shortcuts keep firing. Only a text field pauses them.
#[test]
fn shortcuts_fire_while_a_button_or_view_holds_focus_but_not_a_text_field() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    let zoom = press(Key::Equals, Modifiers::COMMAND, false);
    let ctx = themed(false);
    let button = |ui: &mut egui::Ui| {
        let _ = crate::controls::secondary_button(ui, "plain");
    };
    frame_ctx(&ctx, Vec::new(), button);
    frame_ctx(&ctx, vec![press(Key::Tab, Modifiers::NONE, false)], button);
    frame_ctx(&ctx, Vec::new(), button);
    assert!(ctx.memory(|memory| memory.focused().is_some()), "Tab gave the button focus");
    let mut zoomed = false;
    frame_ctx(&ctx, vec![zoom.clone()], |ui| {
        let _ = crate::controls::secondary_button(ui, "plain");
        zoomed = hit(ui, &ZOOM);
    });
    assert!(zoomed, "a button holding focus leaves the shortcuts working");
    // A view that takes focus when clicked, as a live view does.
    let ctx = themed(false);
    let view = |ui: &mut egui::Ui| {
        let response = ui.allocate_response(egui::vec2(300.0, 200.0), egui::Sense::click());
        if response.clicked() {
            response.request_focus();
        }
    };
    frame_ctx(&ctx, Vec::new(), view);
    for event in crate::testing::click(egui::pos2(100.0, 100.0)) {
        frame_ctx(&ctx, vec![event], view);
    }
    frame_ctx(&ctx, Vec::new(), view);
    assert!(ctx.memory(|memory| memory.focused().is_some()), "the click gave the view focus");
    assert!(fired(&ctx, vec![zoom.clone()], |ui| hit(ui, &ZOOM)));
    assert!(!crate::input::text_input_focused(&ctx));
    // A text field holding the keyboard pauses them.
    let ctx = themed(false);
    let field = |ui: &mut egui::Ui| {
        let mut text = String::new();
        ui.text_edit_singleline(&mut text).request_focus();
    };
    frame_ctx(&ctx, Vec::new(), field);
    frame_ctx(&ctx, Vec::new(), field);
    let mut typed = true;
    frame_ctx(&ctx, vec![zoom], |ui| {
        field(ui);
        typed = hit(ui, &ZOOM);
    });
    assert!(!typed, "a field holding the keyboard pauses them");
}

/// A modal holds the keyboard: the shortcuts read under it fire not, every kind of query
/// alike, and those read in it do; so while a popup is open. Gone, they fire again.
#[test]
fn shortcuts_under_a_modal_or_while_a_popup_is_open_do_not_fire() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    let zoom = press(Key::Equals, Modifiers::COMMAND, false);
    let ctx = themed(false);
    let page = |ctx: &egui::Context, events: Vec<Event>, modal: bool| {
        let (mut under, mut inside) = (false, false);
        frame_ctx(ctx, events, |ui| {
            under = hit(ui, &ZOOM);
            if modal {
                egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| inside = hit(ui, &ZOOM));
            }
        });
        (under, inside)
    };
    page(&ctx, Vec::new(), true);
    page(&ctx, Vec::new(), true);
    assert_eq!(page(&ctx, vec![zoom.clone()], true), (false, true), "under the modal: no; in it: yes");
    let others = |ctx: &egui::Context, events: Vec<Event>| {
        let mut fired = Vec::new();
        frame_ctx(ctx, events, |ui| {
            fired = queries(ui);
            egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
        });
        fired
    };
    for (key, modifiers) in [
        (Key::Z, Modifiers::COMMAND),
        (Key::Enter, Modifiers::COMMAND),
        (Key::F5, Modifiers::NONE),
        (Key::Num2, Modifiers::NONE),
        (Key::ArrowLeft, Modifiers::NONE),
    ] {
        assert_eq!(others(&ctx, vec![press(key, modifiers, false)]), Vec::<&str>::new(), "{key:?}");
    }
    page(&ctx, Vec::new(), false);
    assert_eq!(page(&ctx, vec![zoom.clone()], false), (true, false), "the modal gone, it fires again");
    let ctx = themed(false);
    let popup = |ui: &egui::Ui| {
        egui::Popup::open_id(ui.ctx(), egui::Id::new("a-popup"));
        hit(ui, &ZOOM)
    };
    assert!(!fired(&ctx, vec![zoom], popup), "a popup open");
}

#[test]
fn a_binding_replaces_the_defaults_and_a_clash_is_refused() {
    let mut overrides = BTreeMap::new();
    overrides.insert(REDO.action.to_string(), chord(Key::R, Mods::Command));
    overrides.insert(LABEL.action.to_string(), plain(Key::Q));
    assert_eq!(effective_in(&overrides, &REDO), [chord(Key::R, Mods::Command)]);
    assert_eq!(effective_in(&overrides, &LABEL), DIGITS, "1–9 stay");
    assert!(!rebindable(&PAN) && !rebindable(&LABEL) && rebindable(&RECT));
    let none = BTreeMap::new();
    assert_eq!(conflict_in(GROUPS, &none, RECT.action, &plain(Key::V)), Some(SELECT.action));
    assert_eq!(conflict_in(GROUPS, &none, RECT.action, &chord(Key::Z, Mods::Command)), Some(UNDO.action), "app-wide");
    assert_eq!(conflict_in(GROUPS, &none, UNDO.action, &plain(Key::V)), Some(SELECT.action), "clashes everywhere");
    assert_eq!(conflict_in(GROUPS, &none, RECT.action, &plain(Key::Enter)), None, "a page's keys stay there");
    assert_eq!(
        conflict_in(GROUPS, &none, RECT.action, &chord(Key::V, Mods::Alt)),
        Some(SELECT.action),
        "V ignores Alt"
    );
    assert_eq!(conflict_in(GROUPS, &none, RECT.action, &chord(Key::V, Mods::Shift)), None, "but not Shift");
    assert_eq!(conflict_in(GROUPS, &none, RECT.action, &chord(Key::V, Mods::AltShift)), None, "nor Alt with Shift");
    let mut moved = BTreeMap::new();
    moved.insert(SELECT.action.to_string(), plain(Key::G));
    assert_eq!(conflict_in(GROUPS, &moved, RECT.action, &plain(Key::V)), None, "a moved binding frees its key");
}

#[test]
fn a_key_pressed_on_its_own_is_not_the_key_and_the_modifiers_held_make_the_chord() {
    let ctrl = Modifiers::COMMAND;
    assert_eq!(pressed_key(&[press(Key::ControlLeft, ctrl, false)]), None, "still waiting");
    let (key, modifiers) = pressed_key(&[press(Key::ControlLeft, ctrl, false), press(Key::N, ctrl, false)])
        .expect("N after Ctrl is a chord");
    assert_eq!(recorded(key, &modifiers), chord(Key::N, Mods::Command));
    assert_eq!(recorded(Key::F5, &Modifiers::SHIFT), chord(Key::F5, Mods::Shift));
    assert_eq!(recorded(Key::S, &(Modifiers::COMMAND | Modifiers::ALT)), chord(Key::S, Mods::CommandAlt));
    assert_eq!(recorded(Key::V, &Modifiers::ALT), chord(Key::V, Mods::Alt));
    assert_eq!(recorded(Key::V, &(Modifiers::ALT | Modifiers::SHIFT)), chord(Key::V, Mods::AltShift));
    let all = Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT;
    assert_eq!(recorded(Key::V, &all), chord(Key::V, Mods::CommandAlt), "no third modifier");
}

/// The table in a harness, its bindings as changed.
fn table_harness(
    theme: crate::look::Theme,
) -> egui_kittest::Harness<'static, (Rebinding, Option<BTreeMap<String, Chord>>)> {
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, (rebinding, saved): &mut (Rebinding, Option<BTreeMap<String, Chord>>)| {
            if let Some(changed) = bindings_table(ui, GROUPS, said, rebinding) {
                *saved = Some(changed);
            }
        },
        (Rebinding::default(), None),
    );
    theme.install(&harness.ctx);
    harness.run();
    harness
}

#[test]
fn the_table_records_a_new_key_refuses_a_clash_and_stops_on_escape() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    for theme in crate::look::Theme::ALL {
        let mut harness = table_harness(theme);
        let r = chord_text(&plain(Key::R));
        let rect_button = harness.get_by_label(&r);
        assert!(rect_button.rect().width() <= SHORTCUT_KEYS_WIDTH, "in the keys column");
        rect_button.click();
        harness.run();
        assert_eq!(harness.state().0.waiting(&harness.ctx), Some(RECT.action));
        harness.key_press(Key::V);
        harness.run();
        assert!(harness.state().1.is_none(), "V is select's");
        assert!(harness.query_by_label_contains("is already").is_some(), "the refusal said");
        harness.get_by_label(&chord_text(&plain(Key::R))).click();
        harness.run();
        harness.key_press(Key::G);
        harness.run();
        let saved = harness.state().1.clone().expect("a new binding");
        assert_eq!(saved.get(RECT.action), Some(&plain(Key::G)));
        harness.state_mut().1 = None;
        harness.get_by_label(&chord_text(&plain(Key::V))).click();
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(harness.state().0.waiting(&harness.ctx), None, "Esc stops");
        assert!(harness.state().1.is_none());
        let digits = keys_text(&LABEL, said);
        assert!(harness.query_by_label(&digits).is_some(), "1–9 shown as a cap");
        let buttons: Vec<String> = harness
            .query_all_by_role(egui::accesskit::Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        assert!(!buttons.contains(&digits), "1–9 is not a button: {buttons:?}");
    }
    use_overrides(&BTreeMap::new());
}

/// A program's preferences in a harness: the table while `open`, and every kind of shortcut
/// query each frame, what fired kept.
struct Preferences {
    open: bool,
    rebinding: Rebinding,
    saved: Option<BTreeMap<String, Chord>>,
    fired: Vec<&'static str>,
}

/// Every kind of shortcut query in one frame: what fired.
fn queries(ui: &egui::Ui) -> Vec<&'static str> {
    let asked = [
        ("hit", hit(ui, &UNDO)),
        ("hit_once", hit_once(ui, &SUBMIT)),
        ("chord_hit", chord_hit(ui, &DEBUG.chords[0])),
        ("digit", digit(ui, &LABEL).is_some()),
        ("nudge", nudge(ui).is_some()),
    ];
    asked.into_iter().filter_map(|(name, fired)| fired.then_some(name)).collect()
}

/// The preferences with the table open, in a harness.
fn preferences_harness() -> egui_kittest::Harness<'static, Preferences> {
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, prefs: &mut Preferences| {
            prefs.fired.extend(queries(ui));
            if prefs.open
                && let Some(changed) = bindings_table(ui, GROUPS, said, &mut prefs.rebinding)
            {
                prefs.saved = Some(changed);
            }
        },
        Preferences { open: true, rebinding: Rebinding::default(), saved: None, fired: Vec::new() },
    );
    harness.run();
    harness
}

#[test]
fn closing_the_table_while_a_key_is_recorded_gives_every_shortcut_back() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    let mut harness = preferences_harness();
    harness.get_by_label(&chord_text(&plain(Key::R))).click();
    harness.run();
    assert_eq!(harness.state().rebinding.waiting(&harness.ctx), Some(RECT.action));
    assert!(recording(&harness.ctx));
    // The program closes its preferences and keeps the Rebinding.
    harness.state_mut().open = false;
    harness.run();
    assert!(!recording(&harness.ctx), "the table gone, no key is recorded");
    assert_eq!(harness.state().rebinding.waiting(&harness.ctx), None);
    for (modifiers, key) in [
        (Modifiers::COMMAND, Key::Z),
        (Modifiers::COMMAND, Key::Enter),
        (Modifiers::NONE, Key::F5),
        (Modifiers::NONE, Key::Num2),
        (Modifiers::NONE, Key::ArrowLeft),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
    }
    let fired = std::mem::take(&mut harness.state_mut().fired);
    for query in ["hit", "hit_once", "chord_hit", "digit", "nudge"] {
        assert!(fired.contains(&query), "{query} fires again: {fired:?}");
    }
    // Opened again: the first key pressed is a shortcut, not R's new binding.
    harness.state_mut().open = true;
    harness.run();
    harness.key_press(Key::G);
    harness.run();
    assert!(harness.state().saved.is_none(), "nothing recorded");
    assert!(overrides().is_empty());
    use_overrides(&BTreeMap::new());
}

#[test]
fn a_row_s_keys_what_it_does_and_its_reset_share_one_line() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    let mut bound = BTreeMap::new();
    bound.insert(RECT.action.to_string(), plain(Key::G));
    use_overrides(&bound);
    for theme in crate::look::Theme::ALL {
        let harness = table_harness(theme);
        let centre = |label: &str| harness.get_by_label(label).rect().center().y;
        let reset = crate::words().text("trellis-shortcut-reset");
        let key = centre(&chord_text(&plain(Key::G)));
        assert!((key - centre(RECT.action)).abs() < 1.0, "{}: the key and the action", theme.name());
        assert!((key - centre(&reset)).abs() < 1.0, "{}: the key and the reset", theme.name());
        let digits = centre(&keys_text(&LABEL, said));
        assert!((digits - centre(LABEL.action)).abs() < 1.0, "{}: caps and the action", theme.name());
    }
    use_overrides(&BTreeMap::new());
}

#[test]
fn the_reset_all_is_disabled_until_a_key_is_changed_and_resets_them_all() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    let mut harness = table_harness(crate::look::Theme { look: crate::look::Look::STANDARD, dark: false });
    let reset = crate::words().text("trellis-shortcuts-reset-all");
    harness.get_by_label(&reset).click();
    harness.run();
    assert!(harness.state().1.is_none(), "disabled: nothing to reset");
    let mut bound = BTreeMap::new();
    bound.insert(RECT.action.to_string(), plain(Key::G));
    use_overrides(&bound);
    harness.run();
    harness.get_by_label(&reset).click();
    harness.run();
    assert_eq!(harness.state().1, Some(BTreeMap::new()));
    use_overrides(&BTreeMap::new());
}

#[test]
fn the_sheet_lists_the_groups_given_and_closes_with_escape() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    for theme in crate::look::Theme::ALL {
        set_sheet_open(true);
        let mut harness = egui_kittest::Harness::builder().build_ui(|ui| {
            sheet(ui.ctx(), &[&GROUPS[1], &GROUPS[0]], "Change keys in the preferences.", said);
        });
        theme.install(&harness.ctx);
        harness.run();
        assert!(harness.query_by_label("boxes").is_some() && harness.query_by_label("rect").is_some());
        assert!(harness.query_by_label("gallery").is_none(), "only the groups given");
        harness.key_press(Key::Escape);
        harness.run();
        assert!(!sheet_open());
    }
}

#[test]
fn the_bindings_outlive_a_thread_that_panicked_holding_them() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    let poisoned = std::thread::spawn(|| {
        let _held = super::bindings::OVERRIDES.write();
        panic!("a thread dies holding the bindings");
    })
    .join();
    assert!(poisoned.is_err() && super::bindings::OVERRIDES.is_poisoned());
    let mut bound = BTreeMap::new();
    bound.insert(RECT.action.to_string(), plain(Key::G));
    use_overrides(&bound);
    assert_eq!(overrides(), bound, "written and read back");
    use_overrides(&BTreeMap::new());
    assert!(overrides().is_empty());
}

/// The caps follow the chord, not every `+`: `Ctrl++` is Ctrl and +, and macOS's ⌘ joins the
/// next modifier without one.
#[test]
fn key_caps_split_by_the_chord() {
    let ctx = crate::testing::themed(false);
    for (keys, caps) in [
        ("Ctrl++", vec!["Ctrl", "+", "+"]),
        ("⌘Shift+Z", vec!["⌘", "+", "Shift", "+", "Z"]),
        ("Ctrl+Y / Ctrl+Shift+Z", vec!["Ctrl", "+", "Y", "/", "Ctrl", "+", "Shift", "+", "Z"]),
    ] {
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            keycaps(ui, keys);
        });
        assert_eq!(crate::testing::texts(&output.shapes), caps, "{keys}");
    }
}

#[test]
fn key_caps_are_as_tall_as_a_key_and_stay_inside_a_row_either_way() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let mut caps = egui::Rect::NOTHING;
        let mut rows = Vec::new();
        frame_ctx(&ctx, Vec::new(), |ui| {
            caps = ui.scope(|ui| keycaps(ui, "Ctrl+1 / 2")).response.rect;
            for align in
                [egui::Layout::left_to_right(egui::Align::Center), egui::Layout::right_to_left(egui::Align::Center)]
            {
                let size = egui::vec2(200.0, crate::look::ROW_HEIGHT);
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(align));
                keycaps(&mut inside, "Ctrl+1");
                rows.push((rect, inside.min_rect()));
            }
        });
        let name = theme.name();
        assert!(caps.height() < crate::look::CONTROL_HEIGHT, "{name}: caps {} tall", caps.height());
        for (row, drawn) in rows {
            assert!(row.contains_rect(drawn), "{name}: caps {drawn:?} outside the row {row:?}");
        }
    }
}

const ALT_K: Shortcut = keys("alt-k", &[chord(Key::K, Mods::Alt)]);
const ALT_SHIFT_K: Shortcut = keys("alt-shift-k", &[chord(Key::K, Mods::AltShift)]);
const NOTE: Shortcut = keys("note", &[plain(Key::N)]);
const ALTS: &[Group] = &[Group { title: "alts", editor: None, page: false, shortcuts: &[&ALT_K, &ALT_SHIFT_K, &NOTE] }];

/// Acceptance: Alt+Shift+K is recorded, kept, read back, written and shown in caps as itself.
#[test]
fn alt_shift_round_trips_through_recording_name_text_and_caps() {
    let chord = recorded(Key::K, &(Modifiers::ALT | Modifiers::SHIFT));
    assert_eq!(chord, super::chord(Key::K, Mods::AltShift));
    let name = chord_name(&chord);
    assert_eq!(name, "Alt+Shift+K");
    assert_eq!(parse_chord(&name), Some(chord));
    let text = chord_text(&chord);
    assert_eq!(text, "Alt+Shift+K");
    let ctx = themed(false);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        keycaps(ui, &text);
    });
    assert_eq!(crate::testing::texts(&output.shapes), ["Alt", "+", "Shift", "+", "K"]);
    assert_eq!(parse_chord("Alt+K"), Some(super::chord(Key::K, Mods::Alt)), "a binding kept before still loads");
}

/// Acceptance: every chord's modifiers against what may be held; only Plain and Any are not
/// exact (Plain takes Alt, Any takes anything).
#[test]
fn each_chord_matches_exactly_the_modifiers_it_needs() {
    let held = [
        ("none", Modifiers::NONE),
        ("Alt", Modifiers::ALT),
        ("Shift", Modifiers::SHIFT),
        ("Alt+Shift", Modifiers::ALT | Modifiers::SHIFT),
        ("Ctrl+Alt", Modifiers::COMMAND | Modifiers::ALT),
        ("Ctrl+Shift", Modifiers::COMMAND | Modifiers::SHIFT),
    ];
    let table = [
        (Mods::Plain, [true, true, false, false, false, false]),
        (Mods::Shift, [false, false, true, false, false, false]),
        (Mods::Command, [false; 6]),
        (Mods::CommandShift, [false, false, false, false, false, true]),
        (Mods::CommandAlt, [false, false, false, false, true, false]),
        (Mods::Alt, [false, true, false, false, false, false]),
        (Mods::AltShift, [false, false, false, true, false, false]),
        (Mods::Any, [true; 6]),
    ];
    for (mods, expected) in table {
        for ((name, modifiers), expected) in held.iter().zip(expected) {
            assert_eq!(mods.matches(modifiers), expected, "{mods:?} with {name} held");
        }
    }
}

/// Acceptance: a group that binds both Alt+K and Alt+Shift+K fires one of them for each
/// press, never both.
#[test]
fn alt_k_and_alt_shift_k_each_fire_alone() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    let ctx = themed(false);
    let both = |modifiers| {
        let mut fired = (false, false);
        frame_ctx(&ctx, vec![press(Key::K, modifiers, false)], |ui| fired = (hit(ui, &ALT_K), hit(ui, &ALT_SHIFT_K)));
        fired
    };
    assert_eq!(both(Modifiers::ALT), (true, false));
    assert_eq!(both(Modifiers::ALT | Modifiers::SHIFT), (false, true));
    assert_eq!(both(Modifiers::NONE), (false, false));
    assert_eq!(both(Modifiers::COMMAND | Modifiers::ALT), (false, false));
    let none = BTreeMap::new();
    assert_eq!(conflict_in(ALTS, &none, NOTE.action, &chord(Key::K, Mods::AltShift)), Some(ALT_SHIFT_K.action));
    assert_eq!(conflict_in(ALTS, &none, NOTE.action, &chord(Key::K, Mods::Alt)), Some(ALT_K.action));
    let mut moved = BTreeMap::new();
    moved.insert(ALT_SHIFT_K.action.to_string(), chord(Key::J, Mods::AltShift));
    assert_eq!(conflict_in(ALTS, &moved, NOTE.action, &chord(Key::K, Mods::AltShift)), None, "Alt+K is another chord");
    assert_eq!(conflict_in(ALTS, &moved, NOTE.action, &chord(Key::J, Mods::Alt)), None, "Alt+Shift+J is another chord");
}

/// Acceptance: the table binds Alt+Shift and refuses one already taken; the binding, in use,
/// fires on Alt+Shift alone.
#[test]
fn the_table_binds_alt_shift_and_the_binding_fires_on_it_alone() {
    let _turn = TURN.lock().expect("no test panics while holding the turn");
    use_overrides(&BTreeMap::new());
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, (rebinding, saved): &mut (Rebinding, Option<BTreeMap<String, Chord>>)| {
            if let Some(changed) = bindings_table(ui, ALTS, said, rebinding) {
                *saved = Some(changed);
            }
        },
        (Rebinding::default(), None),
    );
    harness.run();
    let alt_shift = Modifiers::ALT | Modifiers::SHIFT;
    harness.get_by_label(&chord_text(&plain(Key::N))).click();
    harness.run();
    harness.key_press_modifiers(alt_shift, Key::K);
    harness.run();
    assert!(harness.state().1.is_none(), "Alt+Shift+K is taken");
    harness.get_by_label(&chord_text(&plain(Key::N))).click();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::J);
    harness.run();
    let saved = harness.state().1.clone().expect("Alt+J is free");
    assert_eq!(saved.get(NOTE.action), Some(&chord(Key::J, Mods::Alt)));
    // The program puts the bindings saved in use.
    use_overrides(&saved);
    harness.state_mut().1 = None;
    harness.run();
    harness.get_by_label(&chord_text(&chord(Key::K, Mods::Alt))).click();
    harness.run();
    harness.key_press_modifiers(alt_shift, Key::J);
    harness.run();
    let saved = harness.state().1.clone().expect("Alt+Shift+J is not Alt+J");
    assert_eq!(saved.get(ALT_K.action), Some(&chord(Key::J, Mods::AltShift)));
    assert_eq!(saved.get(NOTE.action), Some(&chord(Key::J, Mods::Alt)));
    use_overrides(&saved);
    let ctx = themed(false);
    let fired = |modifiers, key| {
        let mut fired = Vec::new();
        frame_ctx(&ctx, vec![press(key, modifiers, false)], |ui| {
            fired = [&ALT_K, &ALT_SHIFT_K, &NOTE].into_iter().filter(|it| hit(ui, it)).map(|it| it.action).collect();
        });
        fired
    };
    assert_eq!(fired(alt_shift, Key::J), [ALT_K.action]);
    assert_eq!(fired(Modifiers::ALT, Key::J), [NOTE.action]);
    assert_eq!(fired(alt_shift, Key::K), [ALT_SHIFT_K.action]);
    assert_eq!(fired(Modifiers::ALT, Key::K), Vec::<&str>::new(), "Alt+K moved away");
    use_overrides(&BTreeMap::new());
}
