use std::ops::Range;

use egui::{Context, Event, Modifiers, OutputCommand, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase};

use super::*;
use crate::testing::{pointer, themed};

/// A text edit of many lines in a scroll area, pressed with a finger, its frames 1/60 s apart.
struct Stage {
    ctx: Context,
    text: String,
    used: TextUse,
    height: f32,
    time: f64,
    /// What the last frame showed: the text's place, the caret's, the scroll offset.
    origin: Pos2,
    chosen: Range<usize>,
    primary: usize,
    offset: f32,
    commands: Vec<OutputCommand>,
    asked: Vec<ViewportCommand>,
    caret: Rect,
}

const FRAME: f64 = 1.0 / 60.0;

impl Stage {
    fn new(density: Density) -> Self {
        let ctx = themed(false);
        density.install(&ctx);
        let text: String = (0..100).map(|line| format!("line {line} of the text\n")).collect();
        let mut stage = Self {
            ctx,
            text,
            used: TextUse::Edited,
            height: 400.0,
            time: 0.0,
            origin: Pos2::ZERO,
            chosen: 0..0,
            primary: 0,
            offset: 0.0,
            commands: Vec::new(),
            asked: Vec::new(),
            caret: Rect::NOTHING,
        };
        stage.frame(Vec::new());
        stage.frame(Vec::new());
        stage
    }

    fn id() -> Id {
        Id::new("touched text")
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += FRAME;
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, self.height));
        let input = RawInput { screen_rect: Some(screen), time: Some(self.time), events, ..Default::default() };
        let (text, used) = (&mut self.text, self.used);
        let mut shown = None;
        let mut offset = 0.0;
        let mut output = self.ctx.run_ui(input, |ui| {
            let area = egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let edit = TextEdit::multiline(text).desired_width(f32::INFINITY);
                show_text(ui, Self::id(), edit, used)
            });
            offset = area.state.offset.y;
            shown = Some(area.inner);
        });
        output.textures_delta.clear();
        let shown = shown.unwrap();
        self.offset = offset;
        self.origin = shown.galley_pos;
        if let Some(range) = shown.state.cursor.char_range() {
            let chars = range.as_sorted_char_range();
            self.chosen = chars.start.0..chars.end.0;
            self.primary = range.primary.index.0;
            self.caret = caret_rect(&shown, self.primary);
        }
        self.commands.extend(output.platform_output.commands);
        self.asked.extend(output.viewport_output.into_values().flat_map(|viewport| viewport.commands));
    }

    /// Where char `index` is now.
    fn place(&self, index: usize) -> Pos2 {
        let mut place = Pos2::ZERO;
        let galley = self.ctx.fonts_mut(|fonts| {
            fonts.layout_no_wrap(
                self.text.clone(),
                egui::FontId::proportional(crate::look::BODY_SIZE),
                egui::Color32::PLACEHOLDER,
            )
        });
        let row = galley.pos_from_cursor(CCursor::new(index));
        place += row.center().to_vec2();
        place + self.origin.to_vec2()
    }

    fn touch(&mut self, phase: TouchPhase, at: Pos2) {
        let touch = Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos: at, force: None };
        // As egui-winit sends a finger: the touch, then a pointer that follows it.
        let events = match phase {
            TouchPhase::Start => vec![touch, Event::PointerMoved(at), pointer(at, true)],
            TouchPhase::Move => vec![touch, Event::PointerMoved(at)],
            _ => vec![touch, pointer(at, false), Event::PointerGone],
        };
        self.frame(events);
    }

    fn tap(&mut self, at: Pos2) {
        self.touch(TouchPhase::Start, at);
        self.touch(TouchPhase::End, at);
    }

    /// Long enough that the next tap is no double tap of the last.
    fn rest(&mut self) {
        for _ in 0..60 {
            self.frame(Vec::new());
        }
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.touch(TouchPhase::Start, from);
        for step in 1..=10 {
            self.touch(TouchPhase::Move, from + (to - from) * step as f32 / 10.0);
        }
        self.touch(TouchPhase::End, to);
    }

    fn focused(&self) -> bool {
        self.ctx.memory(|memory| memory.has_focus(Self::id()))
    }

    fn selected(&self) -> &str {
        let at = |char: usize| self.text.char_indices().nth(char).map_or(self.text.len(), |(at, _)| at);
        &self.text[at(self.chosen.start)..at(self.chosen.end)]
    }

    /// Tap the menu's button for `choice`.
    fn choose(&mut self, choice: Choice) {
        self.frame(Vec::new());
        self.frame(Vec::new());
        let at = self.button(choice).expect("the menu offers it").center();
        self.tap(at);
        self.frame(Vec::new());
    }

    /// Where the menu's button for `choice` is, if the menu shows it: its words as painted.
    fn button(&mut self, choice: Choice) -> Option<Rect> {
        let words = crate::words().text(choice.key());
        self.time += FRAME;
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, self.height));
        let input = RawInput { screen_rect: Some(screen), time: Some(self.time), ..Default::default() };
        let (text, used) = (&mut self.text, self.used);
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                show_text(ui, Self::id(), TextEdit::multiline(text).desired_width(f32::INFINITY), used);
            });
        });
        output.textures_delta.clear();
        crate::testing::shapes(&output.shapes).into_iter().find_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == words => Some(text.visual_bounding_rect()),
            _ => None,
        })
    }
}

#[test]
fn a_drag_scrolls_and_neither_selects_nor_moves_the_caret() {
    let mut stage = Stage::new(Density::Touch);
    // Without the keyboard, then with it.
    for focused in [false, true] {
        if focused {
            stage.tap(egui::pos2(60.0, 200.0));
            stage.rest();
        }
        assert_eq!(stage.focused(), focused);
        let (chosen, before) = (stage.chosen.clone(), stage.offset);
        stage.drag(egui::pos2(100.0, 300.0), egui::pos2(104.0, 100.0));
        assert!(stage.offset > before + 150.0, "scrolled: {before} to {}", stage.offset);
        assert_eq!(stage.chosen, chosen, "nothing selected, the caret where it was");
        assert_eq!(stage.focused(), focused, "and the keyboard as it was");
        let let_go = stage.offset;
        stage.rest();
        stage.rest();
        assert!(stage.offset > let_go, "it runs on after a flick");
        let still = stage.offset;
        stage.rest();
        assert_eq!(stage.offset, still, "and comes to rest");
    }
}

#[test]
fn a_tap_places_the_caret_and_takes_the_keyboard() {
    let mut stage = Stage::new(Density::Touch);
    for line in ["line 3 ", "line 7 "] {
        let index = stage.text.find(line).unwrap() + 5;
        let at = stage.place(index);
        stage.tap(at);
        stage.frame(Vec::new());
        assert!(stage.focused());
        assert_eq!(stage.chosen, index..index, "{line}");
        stage.rest();
    }
    // With the keyboard, a tap elsewhere in the text keeps it throughout.
    let at = stage.place(2);
    stage.touch(TouchPhase::Start, at);
    assert!(stage.focused());
    stage.touch(TouchPhase::End, at);
    assert!(stage.focused());
}

#[test]
fn a_double_tap_selects_a_word_which_the_handles_extend() {
    let mut stage = Stage::new(Density::Touch);
    let index = stage.text.find("line 9 of").unwrap();
    let at = stage.place(index + 2);
    stage.tap(at);
    stage.tap(at);
    stage.frame(Vec::new());
    assert_eq!(stage.selected(), "line");
    stage.rest();
    // The end's handle, just under the text, to the end of the next word but one.
    let end = stage.place(index + 4) + Vec2::new(0.0, 16.0);
    let to = stage.place(index + 9) + Vec2::new(0.0, 16.0);
    stage.drag(end, to);
    stage.frame(Vec::new());
    assert_eq!(stage.selected(), "line 9 of");
    // Then past the start, which stays: the ends change places.
    let end = stage.place(index + 9) + Vec2::new(0.0, 16.0);
    let to = stage.place(index - 5) + Vec2::new(0.0, 16.0);
    stage.drag(end, to);
    stage.frame(Vec::new());
    assert_eq!(stage.chosen, index - 5..index);
}

#[test]
fn a_long_press_selects_a_word_and_opens_the_menu() {
    let mut stage = Stage::new(Density::Touch);
    let index = stage.text.find("line 9 of the").unwrap() + "line 9 of ".len();
    let at = stage.place(index + 1);
    stage.touch(TouchPhase::Start, at);
    stage.rest();
    stage.frame(Vec::new());
    assert_eq!(stage.selected(), "the");
    assert!(stage.button(Choice::Copy).is_none(), "not while the finger is down");
    stage.touch(TouchPhase::End, at);
    stage.frame(Vec::new());
    assert_eq!(stage.selected(), "the");
    stage.frame(Vec::new());
    assert!(stage.button(Choice::Copy).is_some());
}

#[test]
fn the_menu_copies_cuts_pastes_and_selects_all() {
    let mut stage = Stage::new(Density::Touch);
    let index = stage.text.find("line 9 of").unwrap();
    let select = |stage: &mut Stage| {
        stage.rest();
        let at = stage.place(index + 2);
        stage.tap(at);
        stage.tap(at);
    };
    let copied = |stage: &Stage, text: &str| {
        let copied = OutputCommand::CopyText(text.to_string());
        assert_eq!(stage.commands.last(), Some(&copied));
    };
    select(&mut stage);
    stage.choose(Choice::Copy);
    copied(&stage, "line");
    assert!(stage.focused(), "the text keeps the keyboard");
    assert_eq!(stage.selected(), "line");
    select(&mut stage);
    stage.choose(Choice::Paste);
    assert!(stage.asked.contains(&ViewportCommand::RequestPaste));
    select(&mut stage);
    stage.choose(Choice::Cut);
    copied(&stage, "line");
    assert!(stage.text.contains("\n 9 of the text\n"));
    select(&mut stage);
    stage.choose(Choice::All);
    assert_eq!(stage.chosen, 0..stage.text.chars().count());
    stage.choose(Choice::Copy);
    let all = stage.text.clone();
    copied(&stage, &all);
}

/// What cannot be done to a text is not offered.
#[test]
fn a_password_is_never_copied_and_a_read_only_text_never_cut() {
    for (used, offered) in [
        (TextUse::Edited, [true, true, true, true]),
        (TextUse::ReadOnly, [false, true, false, true]),
        (TextUse::Secret, [false, false, true, true]),
    ] {
        let touched = Touched { selected: (0, 2), length: 5, ..Default::default() };
        let choices = [Choice::Cut, Choice::Copy, Choice::Paste, Choice::All];
        assert_eq!(choices.map(|choice| choice.offered(used, &touched)), offered, "{used:?}");
    }
}

/// A keyboard coming up over the caret scrolls it back into sight.
#[test]
fn the_caret_stays_in_sight_when_the_keyboard_comes_up() {
    let mut stage = Stage::new(Density::Touch);
    let row = stage.place(stage.text.find("line 1 ").unwrap()).y - stage.place(0).y;
    let index = stage.text.find(&format!("line {} ", (350.0 / row) as usize)).unwrap();
    let at = stage.place(index);
    stage.tap(at);
    stage.frame(Vec::new());
    assert!(stage.caret.bottom() > 200.0);
    stage.height = 200.0;
    for _ in 0..4 {
        stage.frame(Vec::new());
    }
    assert!(stage.caret.bottom() <= 200.0 && stage.caret.top() >= 0.0, "{:?}", stage.caret);
    assert_eq!(stage.chosen, index..index);
}

/// The id of the form's field `index`.
fn field(index: usize) -> Id {
    Id::new(("field", index))
}

/// A form of six fields in a room for two, as a keyboard on the screen leaves it: each field's
/// place, and what can be seen.
fn form(ctx: &Context, texts: &mut [String; 6], events: Vec<Event>) -> ([Rect; 6], Rect) {
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 120.0));
    let input = RawInput { screen_rect: Some(screen), events, ..Default::default() };
    let mut shown = ([Rect::NOTHING; 6], Rect::NOTHING);
    let mut output = ctx.run_ui(input, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            shown.1 = ui.clip_rect();
            for (index, (text, place)) in texts.iter_mut().zip(&mut shown.0).enumerate() {
                let edit = TextEdit::singleline(text);
                *place = show_text(ui, field(index), edit, TextUse::Edited).response.response.rect;
            }
        });
    });
    output.textures_delta.clear();
    shown
}

/// A field reached with Tab while the keyboard is up comes into sight whole, on and back.
#[test]
fn a_field_reached_with_tab_comes_into_sight() {
    let ctx = themed(false);
    Density::Touch.install(&ctx);
    let mut texts = std::array::from_fn(|index| format!("text {index}"));
    form(&ctx, &mut texts, Vec::new());
    ctx.memory_mut(|memory| memory.request_focus(field(0)));
    form(&ctx, &mut texts, Vec::new());
    let onward = [(1, Modifiers::NONE), (2, Modifiers::NONE), (3, Modifiers::NONE), (4, Modifiers::NONE)];
    let back = [(3, Modifiers::SHIFT), (2, Modifiers::SHIFT), (1, Modifiers::SHIFT), (0, Modifiers::SHIFT)];
    for (index, modifiers) in onward.into_iter().chain(back) {
        let key = Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers };
        form(&ctx, &mut texts, vec![key]);
        for _ in 0..3 {
            form(&ctx, &mut texts, Vec::new());
        }
        assert!(ctx.memory(|memory| memory.has_focus(field(index))), "the focus is on {index}");
        let (places, sight) = form(&ctx, &mut texts, Vec::new());
        assert!(sight.expand(0.5).contains_rect(places[index]), "{index}: {:?} in {sight:?}", places[index]);
    }
}

/// A text longer than the room stays where it was scrolled to when it is given the focus.
#[test]
fn a_long_text_given_the_focus_does_not_move() {
    let mut stage = Stage::new(Density::Touch);
    let at = stage.place(0);
    stage.tap(at);
    stage.ctx.memory_mut(|memory| memory.surrender_focus(Stage::id()));
    stage.frame(vec![Event::PointerMoved(at)]);
    stage.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -600.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    }]);
    for _ in 0..60 {
        stage.frame(Vec::new());
    }
    let scrolled = stage.offset;
    assert!(scrolled > 100.0, "{scrolled}");
    stage.ctx.memory_mut(|memory| memory.request_focus(Stage::id()));
    for _ in 0..4 {
        stage.frame(Vec::new());
    }
    assert_eq!(stage.offset, scrolled);
}

/// With a pointer the text edit is egui's own: a drag selects.
#[test]
fn with_a_pointer_a_drag_selects_as_ever() {
    let mut stage = Stage::new(Density::Pointer);
    let (from, to) = (stage.place(0), stage.place(6));
    stage.frame(vec![Event::PointerMoved(from)]);
    for event in [pointer(from, true), Event::PointerMoved(to), pointer(to, false)] {
        stage.frame(vec![event]);
    }
    assert_eq!(stage.chosen, 0..6);
    assert_eq!(stage.offset, 0.0);
}

#[test]
fn a_word_is_what_a_tap_is_on() {
    let text = "let user.name = 3.14;\n\n  好的 end";
    let word = |index: usize| {
        let (from, to) = word_at(text, index);
        text.chars().skip(from).take(to - from).collect::<String>()
    };
    for (index, said) in [
        (0, "let"),
        (3, "let"),
        (5, "user"),
        (8, "user"),
        (10, "name"),
        (17, "3.14"),
        (22, ""),
        (23, ""),
        (text.chars().count(), "end"),
    ] {
        assert_eq!(word(index), said, "at {index}");
    }
    assert_eq!(line_at(text, 5), (0, 21));
    assert_eq!(line_at(text, 22), (22, 22));
}

/// Commits and cuts leave the modifiers alone: a menu's cut is the keys' own event.
#[test]
fn nothing_is_asked_of_a_text_without_the_keyboard() {
    let mut stage = Stage::new(Density::Touch);
    let before = stage.text.clone();
    stage.frame(vec![Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }]);
    assert!(stage.button(Choice::Copy).is_none());
    assert_eq!(stage.text, before);
}

/// What an input method composes has no handles; chosen text has.
#[test]
fn a_composition_has_no_handles() {
    let mut stage = Stage::new(Density::Touch);
    stage.tap(stage.place(20));
    stage.rest();
    let handle = |stage: &Stage| stage.ctx.read_response(Ids::of(Stage::id()).end).is_some();
    for composed in ["n", "ni", "👩‍👩‍👧"] {
        let preedit = egui::ImeEvent::Preedit { text: composed.into(), active_range_chars: Some(1..1) };
        stage.frame(vec![Event::Ime(preedit)]);
        stage.frame(Vec::new());
        assert!(!handle(&stage), "{composed}");
    }
    stage.frame(vec![Event::Ime(egui::ImeEvent::Commit("你好".into()))]);
    assert!(stage.text.contains("你好"));
    stage.tap(stage.place(22));
    stage.tap(stage.place(22));
    stage.frame(Vec::new());
    assert!(handle(&stage), "two taps choose a word");
}
