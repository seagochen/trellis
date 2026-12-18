//! Quick pick, as VS Code's: a box over the top middle of an area, a field
//! and the rows that match what is typed. ↑ ↓ choose (round the list), Enter takes the row
//! chosen, Esc or a click elsewhere closes the box. The program makes the rows for what is
//! typed ([`fuzzy_score`] ranks them) and draws each with [`crate::nav::quick_row`]; the box,
//! its keys and the choosing are here.

use egui::{Id, Rect, Response, RichText, Ui};

use crate::controls;
use crate::look::{
    POPUP_MARGIN, Palette, QUICK_MIN_WIDTH, QUICK_ROWS, QUICK_WIDTH, ROW_HEIGHT, SPACE_S, SPACE_XS, SPACE_XXL,
};

/// How well `query` matches `candidate`, its chars in order (case ignored): higher is
/// better; none when it does not. Runs of chars and a start at a word's start count more.
pub fn fuzzy_score(candidate: &str, query: &str) -> Option<i64> {
    if query.is_empty() {
        return Some(0);
    }
    let candidate: Vec<char> = candidate.chars().flat_map(char::to_lowercase).collect();
    let mut score = 0i64;
    let mut at = 0usize;
    let mut previous: Option<usize> = None;
    for wanted in query.chars().flat_map(char::to_lowercase) {
        let found = candidate.get(at..)?.iter().position(|c| *c == wanted)? + at;
        let starts_word = found == 0 || matches!(candidate.get(found - 1), Some('/' | '_' | '-' | '.' | ' '));
        score += 10;
        if starts_word {
            score += 8;
        }
        match previous {
            Some(last) if last + 1 == found => score += 6,
            Some(last) => score -= (found - last) as i64,
            None => score -= found as i64,
        }
        previous = Some(found);
        at = found + 1;
    }
    Some(score)
}

/// The selected row after ↑/↓, among `count`: round the list, never past it.
pub fn moved(selected: usize, count: usize, up: bool, down: bool) -> usize {
    if count == 0 {
        return selected;
    }
    let mut selected = selected;
    if down {
        selected = (selected + 1) % count;
    }
    if up {
        selected = (selected + count - 1) % count;
    }
    selected.min(count - 1)
}

/// The rows of a quick pick, the `selected` one (counting only those that can be chosen)
/// brought into sight when the keys `moved` it; `none` said when there are no rows. `row`
/// draws one, lit when selected, and gives `None` for a note that cannot be chosen. The
/// index (among those that can be chosen) of the one clicked.
pub fn pick_rows<T>(
    ui: &mut Ui,
    rows: &[T],
    selected: usize,
    moved: bool,
    none: &str,
    mut row: impl FnMut(&mut Ui, &T, bool) -> Option<Response>,
) -> Option<usize> {
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let mut clicked = None;
    let mut index = 0;
    for item in rows {
        let Some(response) = row(ui, item, index == selected) else { continue };
        if index == selected && moved {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            clicked = Some(index);
        }
        index += 1;
    }
    if rows.is_empty() {
        ui.label(RichText::new(none).color(Palette::of(ui).text_muted));
    }
    clicked
}

/// Where a quick pick's box goes and what its field says while empty.
pub struct QuickPopup<'a> {
    /// The box's id, unique in the window.
    pub id: Id,
    /// The area the box sits over the top middle of (an editing area).
    pub area: Rect,
    /// What the field says while empty.
    pub hint: &'a str,
}

/// What became of a quick pick this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAnswer {
    /// Still open.
    Open,
    /// Closed with Esc or a click elsewhere.
    Closed,
    /// The row chosen (among those that can be), with Enter or a click.
    Chosen(usize),
}

/// A quick pick while it is open: what is typed, the row chosen with ↑ ↓, and whether the
/// field takes the keyboard at the next frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickPick {
    /// What is typed.
    pub text: String,
    /// The row chosen with ↑ and ↓, among those that can be chosen.
    pub selected: usize,
    /// The field takes the keyboard at the next frame.
    pub focus: bool,
}

impl QuickPick {
    /// A box open with `text` typed, its field taking the keyboard.
    pub fn with(text: &str) -> Self {
        Self { text: text.to_string(), selected: 0, focus: true }
    }

    /// The box over `popup`'s area: the field, then the list `list` draws (given the row
    /// selected and whether the keys moved it; the row clicked, as [`pick_rows`] gives it),
    /// `count` rows of which can be chosen. Typing chooses the first row again.
    pub fn show(
        &mut self,
        ui: &Ui,
        popup: QuickPopup<'_>,
        count: usize,
        list: impl FnOnce(&mut Ui, usize, bool) -> Option<usize>,
    ) -> QuickAnswer {
        let focus = std::mem::take(&mut self.focus);
        let (up, down, enter, escape) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        self.selected = moved(self.selected, count, up, down);
        let width = QUICK_WIDTH.min(popup.area.width() - SPACE_XXL).max(QUICK_MIN_WIDTH);
        let mut chosen = enter.then_some(self.selected);
        let shown = egui::Area::new(popup.id)
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(popup.area.center().x, popup.area.top() + SPACE_S))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).inner_margin(POPUP_MARGIN).show(ui, |ui| {
                    ui.set_width(width);
                    let field = ui.add(controls::text_field(&mut self.text).desired_width(width).hint_text(popup.hint));
                    if focus {
                        field.request_focus();
                    }
                    if field.changed() {
                        self.selected = 0;
                    }
                    ui.add_space(SPACE_XS);
                    let height = ROW_HEIGHT * QUICK_ROWS;
                    egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
                        if let Some(clicked) = list(ui, self.selected, up || down) {
                            chosen = Some(clicked);
                        }
                    });
                });
            });
        let clicked_outside = ui.input(|input| input.pointer.any_pressed())
            && ui.input(|input| input.pointer.interact_pos()).is_some_and(|at| !shown.response.rect.contains(at));
        match chosen {
            _ if escape || clicked_outside => QuickAnswer::Closed,
            Some(at) if at < count => QuickAnswer::Chosen(at),
            _ => QuickAnswer::Open,
        }
    }
}
