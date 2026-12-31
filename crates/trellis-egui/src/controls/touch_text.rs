//! Text pressed with a finger ([`Density::Touch`]): egui's text
//! edit takes every drag for a selection, which a finger means as scrolling. Here a drag scrolls
//! what the text is in, a tap places the caret, a double tap or a long press selects a word (a
//! triple tap the line), two handles move the selection's ends, and a small menu cuts, copies,
//! pastes and selects all. With a pointer the text edit is egui's own, untouched.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::{TextEditOutput, TextEditState};
use egui::{Event, Id, ImeEvent, Pos2, Rect, Response, Sense, TextEdit, Ui, Vec2, ViewportCommand};

use super::Button;
use crate::look::{Density, LINE_WIDTH, Palette, SPACE_S, SPACE_XS, TOUCH_SIZE};

/// What a text edit is for, which decides what its touch menu offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextUse {
    /// Read and changed.
    #[default]
    Edited,
    /// Only read: nothing is cut or pasted.
    ReadOnly,
    /// A password: pasted, never copied.
    Secret,
}

/// Show `edit` as [`TextEdit::show`] does, its id `id`; where the look is laid out for touch it
/// answers a finger as this module says. Every text edit a program makes itself (its code, its
/// console) is shown so; [`text_field`](super::text_field) and its kin already are.
pub fn show_text(ui: &mut Ui, id: impl Into<Id>, edit: TextEdit<'_>, used: TextUse) -> TextEditOutput {
    let id = id.into();
    let edit = edit.id(id);
    if !Density::of(ui).is_touch() {
        return edit.show(ui);
    }
    let ids = Ids::of(id);
    let mut touched = ui.data(|data| data.get_temp::<Touched>(ids.state)).unwrap_or_default();
    let chosen = touched.menu && ui.memory(|memory| memory.has_focus(id));
    let chosen = chosen.then(|| menu_ui(ui, &ids, &touched, used)).flatten();
    if let Some(choice) = chosen {
        touched.menu = choice == Choice::All;
        choice.act(ui, id, touched.length);
    }
    // A tap on what lies over the text edit is a tap on the text: it keeps the keyboard, which
    // would otherwise go down and come up again.
    let ours = [ids.text, ids.start, ids.end];
    let tapped = ours.iter().any(|id| ui.ctx().read_response(*id).is_some_and(|response| response.clicked()));
    let mut output = if chosen.is_some() || tapped {
        let kept = ui.ctx().options(|options| options.input_options.surrender_focus_on);
        let surrender = |ui: &Ui, on| ui.ctx().options_mut(|options| options.input_options.surrender_focus_on = on);
        surrender(ui, egui::SurrenderFocusOn::Never);
        let output = edit.show(ui);
        surrender(ui, kept);
        output
    } else {
        edit.show(ui)
    };
    touched.follow(ui, &mut output, &ids, used);
    ui.data_mut(|data| data.insert_temp(ids.state, touched));
    output
}

/// The ids of what lies over a text edit, made from its own.
struct Ids {
    edit: Id,
    state: Id,
    text: Id,
    start: Id,
    end: Id,
    menu: Id,
}

impl Ids {
    fn of(edit: Id) -> Self {
        Self {
            edit,
            state: edit.with("trellis-touched"),
            text: edit.with("trellis-touch"),
            start: edit.with("trellis-touch-start"),
            end: edit.with("trellis-touch-end"),
            menu: edit.with("trellis-touch-menu"),
        }
    }
}

/// What the finger on the text is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    #[default]
    Idle,
    /// Scrolling, along the axes that are 1.
    Scroll(Vec2),
    /// Selecting from the word (chars from, to) long pressed.
    Extend(usize, usize),
    /// Moving one end of the selection, `fixed` the other; `offset` from the finger to the text
    /// it moves over, which it would hide.
    Handle { fixed: usize, offset: Vec2 },
}

/// What is kept of the touches on one text edit between frames.
#[derive(Clone, Copy, Debug)]
struct Touched {
    gesture: Gesture,
    /// How fast the text still scrolls once let go, in points a second.
    velocity: Vec2,
    menu: bool,
    /// Where the selection was drawn, and how much of it is in sight.
    anchor: Rect,
    /// Its chars, first and last, and how many chars the text has.
    selected: (usize, usize),
    length: usize,
    /// The height of what is in sight: a keyboard coming up takes from it.
    sight: f32,
    /// It had the focus.
    focused: bool,
    /// An input method is composing.
    composing: bool,
}

impl Default for Touched {
    fn default() -> Self {
        Self {
            gesture: Gesture::Idle,
            velocity: Vec2::ZERO,
            menu: false,
            anchor: Rect::NOTHING,
            selected: (0, 0),
            length: 0,
            sight: f32::INFINITY,
            focused: false,
            composing: false,
        }
    }
}

/// How fast a flick slows down, in points a second each second, and the speed it ends at: as
/// egui's scroll areas.
const FRICTION: f32 = 1000.0;
const STILL: f32 = 20.0;

/// How much faster the text scrolls under a selection for each point its end is dragged past
/// the edge, each second.
const EDGE_PULL: f32 = 12.0;

impl Touched {
    /// Do what the touches this frame ask of the text just shown.
    fn follow(&mut self, ui: &mut Ui, output: &mut TextEditOutput, ids: &Ids, used: TextUse) {
        self.compose(ui);
        if output.response.response.changed() {
            self.menu = false;
        }
        let rect = output.response.response.rect;
        // Not focusable: the keyboard belongs to the text edit under it.
        let mut touch = ui.interact(rect, ids.text, Sense::CLICK | Sense::DRAG);
        self.scroll(ui, &touch);
        self.select(ui, output, &touch);
        self.tap(ui, output, &touch);
        self.handles(ui, output, ids);
        // The long press is answered here: it is no secondary click of the text's too.
        touch.flags.remove(egui::response::Flags::LONG_TOUCHED);
        output.response.response = output.response.response.union(touch);
        self.keep_in_sight(ui, output);
        if used != TextUse::ReadOnly {
            keep_keyboard(ui, output, used);
        }
        self.remember(ui, output);
        if ui.input(|input| input.pointer.any_released()) {
            self.gesture = Gesture::Idle;
        }
    }

    /// Whether an input method is composing after this frame's events.
    fn compose(&mut self, ui: &Ui) {
        ui.input(|input| {
            for event in &input.events {
                match event {
                    Event::Ime(ImeEvent::Preedit { text, .. }) => self.composing = !text.is_empty(),
                    Event::Ime(_) => self.composing = false,
                    _ => {}
                }
            }
        });
    }

    /// A drag scrolls what the text is in, mostly along one axis; let go, it runs on and slows.
    fn scroll(&mut self, ui: &Ui, touch: &Response) {
        if ui.input(|input| input.pointer.any_pressed()) {
            self.velocity = Vec2::ZERO;
        }
        if touch.drag_started() {
            let moved = ui.input(|input| input.pointer.total_drag_delta()).unwrap_or_default().abs();
            let along = if moved.y >= moved.x { Vec2::DOWN } else { Vec2::RIGHT };
            self.gesture = Gesture::Scroll(along);
            self.menu = false;
        }
        let none = egui::style::ScrollAnimation::none();
        if let Gesture::Scroll(along) = self.gesture {
            if touch.dragged() {
                ui.scroll_with_delta_animation(touch.drag_delta() * along, none);
                self.velocity = ui.input(|input| input.pointer.velocity()) * along;
            }
        } else if self.velocity != Vec2::ZERO {
            let step = ui.input(|input| input.stable_dt).min(0.1);
            ui.scroll_with_delta_animation(self.velocity * step, none);
            let speed = self.velocity.length() - FRICTION * step;
            self.velocity = if speed > STILL { self.velocity.normalized() * speed } else { Vec2::ZERO };
            ui.ctx().request_repaint();
        }
    }

    /// A long press selects the word under it, and moving on from there more of the text.
    fn select(&mut self, ui: &Ui, output: &mut TextEditOutput, touch: &Response) {
        if touch.long_touched()
            && let Some(at) = touch.interact_pointer_pos()
        {
            let (start, end) = word_at(output.galley.text(), char_at(output, at));
            self.gesture = Gesture::Extend(start, end);
            self.menu = false;
            self.choose(ui, output, (start, end));
            ui.memory_mut(|memory| memory.request_focus(output.response.response.id));
            return;
        }
        let Gesture::Extend(start, end) = self.gesture else { return };
        if ui.input(|input| input.pointer.any_released()) {
            self.menu = true;
            return;
        }
        // egui lets go of a widget long pressed: the finger is followed here.
        let Some(at) = ui.input(|input| input.pointer.latest_pos()) else { return };
        if ui.input(|input| input.pointer.delta()) != Vec2::ZERO {
            let to = char_at(output, at);
            let range = match to {
                _ if start == end => (to, to),
                _ if to < start => (end, to),
                _ => (start, to.max(end)),
            };
            self.choose(ui, output, range);
        }
        pull(ui, at);
    }

    /// A tap places the caret; one on the selection, or where the caret already is, opens or
    /// closes the menu; two select the word there, three the line.
    fn tap(&mut self, ui: &Ui, output: &mut TextEditOutput, touch: &Response) {
        let Some(at) = touch.interact_pointer_pos().filter(|_| touch.clicked() && !touch.long_touched()) else {
            return;
        };
        let id = output.response.response.id;
        let index = char_at(output, at);
        let focused = ui.memory(|memory| memory.has_focus(id));
        let (start, end) = self.selected;
        let again = focused && if start == end { index == start } else { (start..=end).contains(&index) };
        if touch.triple_clicked() {
            self.choose(ui, output, line_at(output.galley.text(), index));
            self.menu = true;
        } else if touch.double_clicked() {
            self.choose(ui, output, word_at(output.galley.text(), index));
            self.menu = true;
        } else if again {
            self.menu = !self.menu;
        } else {
            self.choose(ui, output, (index, index));
            self.menu = false;
        }
        // Again even with the focus: it brings back a keyboard put away, and ends a composition.
        ui.memory_mut(|memory| memory.request_focus(id));
    }

    /// The two ends of a selection, each with a handle to drag; what an input method composes is
    /// none, though egui keeps it as one.
    fn handles(&mut self, ui: &Ui, output: &mut TextEditOutput, ids: &Ids) {
        let focused = !self.composing && ui.memory(|memory| memory.has_focus(ids.edit));
        let range = output.state.cursor.range(&output.galley).filter(|range| focused && !range.is_empty());
        let Some(range) = range else { return };
        let chars = range.as_sorted_char_range();
        let clip = ui.clip_rect();
        let ink = Palette::of(ui).accent_ink;
        for (id, index, fixed, first) in
            [(ids.start, chars.start.0, chars.end.0, true), (ids.end, chars.end.0, chars.start.0, false)]
        {
            let caret = caret_rect(output, index);
            let knob = if first { caret.center_top() - KNOB_OUT } else { caret.center_bottom() + KNOB_OUT };
            if clip.intersects(caret) {
                let line = [caret.center_top(), caret.center_bottom()];
                ui.painter().line_segment(line, egui::Stroke::new(2.0 * LINE_WIDTH, ink));
                // In a field a line high, over its frame.
                let painter = ui.painter().with_clip_rect(clip.expand(SPACE_S));
                painter.circle_filled(knob, SPACE_S - SPACE_XS / 2.0, ink);
            }
            let handle = ui.interact(Rect::from_center_size(knob, Vec2::splat(TOUCH_SIZE)), id, Sense::DRAG);
            let Some(at) = handle.interact_pointer_pos() else { continue };
            if handle.drag_started() {
                let from = ui.input(|input| input.pointer.press_origin()).unwrap_or(at);
                self.gesture = Gesture::Handle { fixed, offset: caret.center() - from };
                self.menu = false;
            }
            if handle.drag_stopped() {
                self.menu = true;
            } else if let Gesture::Handle { fixed, offset } = self.gesture
                && handle.dragged()
            {
                if handle.drag_delta() != Vec2::ZERO {
                    let to = char_at(output, at + offset);
                    // Never empty: an end meets the other a char short of it.
                    if to != fixed {
                        self.choose(ui, output, (fixed, to));
                    }
                }
                pull(ui, at + offset);
            }
        }
    }

    /// Select from char `from` to `to`, where the caret is then, in the text just shown.
    fn choose(&mut self, ui: &Ui, output: &mut TextEditOutput, (from, to): (usize, usize)) {
        if self.composing {
            // A composition left behind: what is chosen now is a selection, not its text.
            let undoer = output.state.undoer();
            output.state = TextEditState::default();
            output.state.set_undoer(undoer);
            self.composing = false;
        }
        let range = CCursorRange::two(CCursor::new(from), CCursor::new(to));
        output.state.cursor.set_char_range(Some(range));
        output.cursor_range = Some(range);
        output.state.clone().store(ui.ctx(), output.response.response.id);
        ui.ctx().request_repaint();
    }

    /// When a keyboard comes up over the text, what is typed at stays in sight: a field whole, of
    /// a longer text the caret. A field given the focus while the keyboard is up (by Tab, or by the
    /// program) comes into sight too; a longer text stays where it was scrolled to.
    fn keep_in_sight(&mut self, ui: &Ui, output: &TextEditOutput) {
        let clip = ui.clip_rect();
        let raised = clip.height() < self.sight - 0.5;
        self.sight = clip.height();
        let focused = ui.memory(|memory| memory.has_focus(output.response.response.id));
        let entered = !std::mem::replace(&mut self.focused, focused) && focused;
        let field = output.response.response.rect;
        let whole = field.height() <= clip.height();
        if !focused || !(raised || entered && whole) {
            return;
        }
        // One reached by Tab has no caret yet.
        let caret = output.state.cursor.range(&output.galley);
        let caret = caret.map(|range| caret_rect(output, range.primary.index.0).expand(SPACE_XS));
        let typed = match caret {
            Some(caret) if whole => Some(Rect::from_x_y_ranges(caret.x_range(), field.y_range())),
            None if whole => Some(field),
            caret => caret,
        };
        if let Some(typed) = typed {
            let none = egui::style::ScrollAnimation::none();
            ui.scroll_to_rect_animation(typed, None, none);
            ui.ctx().request_repaint();
        }
    }

    /// Keep where the selection is for the menu over it.
    fn remember(&mut self, ui: &Ui, output: &TextEditOutput) {
        self.length = output.galley.text().chars().count();
        let Some(range) = output.state.cursor.range(&output.galley) else { return };
        let chars = range.as_sorted_char_range();
        self.selected = (chars.start.0, chars.end.0);
        let whole = caret_rect(output, chars.start.0).union(caret_rect(output, chars.end.0));
        self.anchor = whole.intersect(ui.clip_rect());
    }
}

/// Ask for the keyboard on the screen also while the text is scrolled out of sight, where egui
/// asks for none itself: put away, it would give back the room it took, bring the text into sight and
/// come up again.
fn keep_keyboard(ui: &Ui, output: &TextEditOutput, used: TextUse) {
    let id = output.response.response.id;
    let rect = output.response.response.rect;
    let typed = output.response.response.enabled() && ui.memory(|memory| memory.has_focus(id));
    if !typed {
        return;
    }
    let purpose = if used == TextUse::Secret { egui::IMEPurpose::Password } else { egui::IMEPurpose::Normal };
    let caret =
        output.state.cursor.range(&output.galley).map_or(rect, |range| caret_rect(output, range.primary.index.0));
    let ime = egui::output::IMEOutput { purpose, rect, cursor_rect: caret, should_interrupt_composition: false };
    ui.output_mut(|output| {
        output.ime.get_or_insert(ime);
    });
}

/// How far outside the text a handle's knob is.
const KNOB_OUT: Vec2 = Vec2::new(0.0, SPACE_XS);

/// The char of the text in `output` nearest to the screen's `at`.
fn char_at(output: &TextEditOutput, at: Pos2) -> usize {
    output.galley.cursor_from_pos(at - output.galley_pos).index.0
}

/// Where the caret before char `index` is on the screen.
fn caret_rect(output: &TextEditOutput, index: usize) -> Rect {
    output.galley.pos_from_cursor(CCursor::new(index)).translate(output.galley_pos.to_vec2())
}

/// Scroll on while a selection's end is dragged past the edge of what is in sight.
fn pull(ui: &Ui, at: Pos2) {
    let sight = ui.clip_rect().shrink(SPACE_S);
    let past = sight.clamp(at) - at;
    if past != Vec2::ZERO {
        let step = ui.input(|input| input.stable_dt).min(0.1);
        ui.scroll_with_delta_animation(past * EDGE_PULL * step, egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// The line of `text` char `index` is on, its end of line left out.
fn line_at(text: &str, index: usize) -> (usize, usize) {
    let start = text.chars().take(index).collect::<Vec<_>>().iter().rposition(|c| *c == '\n').map_or(0, |at| at + 1);
    let length = text.chars().skip(start).take_while(|c| *c != '\n').count();
    (start, start + length)
}

/// The word of `text` at char `index`, or ending there, else the mark there; no chars at a
/// blank. A name's parts are apart: `user.name` is two words.
fn word_at(text: &str, index: usize) -> (usize, usize) {
    use unicode_segmentation::UnicodeSegmentation;
    let (start, end) = line_at(text, index);
    let line: String = text.chars().skip(start).take(end - start).collect();
    let mut at = start;
    let (mut before, mut mark) = (None, None);
    let number = |piece: &str| piece.starts_with(|c: char| c.is_ascii_digit());
    let parts = |piece: &'_ str| -> Vec<String> {
        if number(piece) || piece.len() == 1 {
            return vec![piece.to_string()];
        }
        let mut parts = vec![String::new()];
        for c in piece.chars() {
            if c == '.' {
                parts.extend([".".to_string(), String::new()]);
            } else if let Some(part) = parts.last_mut() {
                part.push(c);
            }
        }
        parts
    };
    for piece in line.split_word_bounds().flat_map(parts) {
        let to = at + piece.chars().count();
        let word = piece.contains(|c: char| c.is_alphanumeric() || c == '_');
        if (at..to).contains(&index) {
            if word {
                return (at, to);
            }
            mark = (!piece.chars().all(char::is_whitespace)).then_some((at, to));
        }
        if word && to == index {
            before = Some((at, to));
        }
        at = to;
    }
    before.or(mark).unwrap_or((index, index))
}

/// What the touch menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Cut,
    Copy,
    Paste,
    All,
}

impl Choice {
    /// Its message in Trellis's words.
    fn key(self) -> &'static str {
        match self {
            Self::Cut => "trellis-cut",
            Self::Copy => "trellis-copy",
            Self::Paste => "trellis-paste",
            Self::All => "trellis-select-all",
        }
    }

    /// Whether it is offered for a text used as `used`, touched as `touched` says.
    fn offered(self, used: TextUse, touched: &Touched) -> bool {
        let (start, end) = touched.selected;
        match self {
            Self::Cut => used == TextUse::Edited && start < end,
            Self::Copy => used != TextUse::Secret && start < end,
            Self::Paste => used != TextUse::ReadOnly,
            Self::All => touched.length > 0 && end - start < touched.length,
        }
    }

    /// Ask it of the text edit `id`, not shown yet this frame, with `length` chars: as the keys
    /// for it would.
    fn act(self, ui: &Ui, id: Id, length: usize) {
        match self {
            Self::Cut => ui.input_mut(|input| input.events.push(Event::Cut)),
            Self::Copy => ui.input_mut(|input| input.events.push(Event::Copy)),
            Self::Paste => ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste),
            Self::All => {
                let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
                let all = CCursorRange::two(CCursor::new(0), CCursor::new(length));
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), id);
            }
        }
    }
}

/// The menu over the selection, or under it where there is no room above; what was chosen.
fn menu_ui(ui: &Ui, ids: &Ids, touched: &Touched, used: TextUse) -> Option<Choice> {
    let offered = [Choice::Cut, Choice::Copy, Choice::Paste, Choice::All];
    let offered: Vec<Choice> = offered.into_iter().filter(|choice| choice.offered(used, touched)).collect();
    // Nothing to offer, or the selection scrolled out of sight.
    if offered.is_empty() || touched.anchor.is_negative() {
        return None;
    }
    let window = ui.ctx().content_rect();
    let clear = SPACE_S + 2.0 * KNOB_OUT.y;
    let above = touched.anchor.top() - clear - (TOUCH_SIZE + 2.0 * SPACE_S) >= window.top();
    let (pivot, at) = if above {
        (egui::Align2::CENTER_BOTTOM, touched.anchor.center_top() - Vec2::new(0.0, clear))
    } else {
        (egui::Align2::CENTER_TOP, touched.anchor.center_bottom() + Vec2::new(0.0, clear))
    };
    let mut chosen = None;
    egui::Area::new(ids.menu).order(egui::Order::Foreground).pivot(pivot).fixed_pos(at).constrain_to(window).show(
        ui.ctx(),
        |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(window.width() - 4.0 * SPACE_S);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(SPACE_XS);
                    for choice in offered {
                        if Button::new(crate::words().text(choice.key())).show(ui).clicked() {
                            chosen = Some(choice);
                        }
                    }
                });
            });
        },
    );
    chosen
}

#[cfg(test)]
#[path = "touch_text_tests.rs"]
mod tests;
