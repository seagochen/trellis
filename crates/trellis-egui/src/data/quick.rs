//! Quick pick, as VS Code's: a box over the top middle of an area, a field
//! and the rows that match what is typed. ↑ ↓ choose (round the list), Enter takes the row
//! chosen, Esc or a click elsewhere closes the box; these keys are the box's only while they
//! reach it ([`crate::input::keys_reach_popup`]), never under a modal. The program makes the
//! rows for what is typed ([`fuzzy_score`] ranks them) and draws each with
//! [`crate::nav::quick_row`]; the box, its keys and the choosing are here.
//!
//! [`QuickPick::show_with`] places the box by a target or at a point instead (a field, a
//! shape), can end the rows with one that creates what is typed (the program gives that row's
//! words, says when it is offered and makes what is created), can stay open when the target
//! beside it is clicked, and draws the program's own part under the rows (another field, a
//! note, its buttons).

use egui::{Id, Key, Pos2, Rect, Response, RichText, Ui, Vec2};

use crate::controls;
use crate::icons::Icon;
use crate::input;
use crate::layout::popup_scroll;
use crate::look::{
    Density, Ink, POPUP_MARGIN, Palette, QUICK_MIN_WIDTH, QUICK_ROWS, QUICK_WIDTH, SPACE_S, SPACE_XS, SPACE_XXL,
};
use crate::nav;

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

/// Where a quick pick's box goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum QuickPlacement {
    /// Over the top middle of the popup's area, as [`QuickPick::show`] places it.
    #[default]
    Top,
    /// Below a target (above it, where below is too short for the box and above has more
    /// room), its left edge at the target's, as wide as the target within the quick pick's
    /// widths, kept inside the window.
    Below(Rect),
    /// Its top left corner at a point the program works out (beside a shape it asks about),
    /// [`QUICK_MIN_WIDTH`] wide, moved inward where the box would leave the window.
    At(Pos2),
}

/// How a quick pick shown with [`QuickPick::show_with`] is placed and what it offers past
/// its rows. The default is [`QuickPick::show`]'s box: over the top middle of the area, rows
/// only, [`QUICK_ROWS`] high, closed by a click outside it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QuickPickOptions<'a> {
    /// Where the box goes.
    pub placement: QuickPlacement,
    /// The words of a last row that creates what is typed, in the program's language, the
    /// program saying when it is offered (not for an empty name, nor one it has); `None`: no
    /// such row.
    pub create: Option<&'a str>,
    /// How many rows show before the list scrolls; `None`: [`QUICK_ROWS`].
    pub rows: Option<usize>,
    /// A click outside the box leaves it open, so what it sits by can still be worked on (a
    /// selection being adjusted); Esc still closes it.
    pub keep_open_on_click_outside: bool,
}

/// What became of a quick pick shown with [`QuickPick::show_with`] this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickPicked {
    /// Still open.
    Open,
    /// Closed with Esc, or a click elsewhere unless
    /// [`QuickPickOptions::keep_open_on_click_outside`].
    Closed,
    /// The row chosen (among those that can be), with Enter or a click.
    Chosen(usize),
    /// The create row ([`QuickPickOptions::create`]), with Enter or a click: never a row's
    /// index.
    Create,
}

/// What Enter or a click took in the box: a row or the create row.
#[derive(Clone, Copy)]
enum Taken {
    Row(usize),
    Create,
}

/// Where a box anchored to a target goes: pinned at `at` by its `pivot`, with `room` high
/// for it on that side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    pivot: egui::Align2,
    at: Pos2,
    room: f32,
}

/// The place of a box `size` big (its frame included) anchored to `anchor` in `window`:
/// below the anchor, or above it where below is too short for the box and above has more
/// room; its left edge at the anchor's, moved inward so the box stays inside the window.
fn anchored(anchor: Rect, window: Rect, size: Vec2) -> Placement {
    let inside = window.shrink(SPACE_S);
    let x = anchor.left().min(inside.right() - size.x).max(inside.left());
    let below = (anchor.bottom() + SPACE_XS).max(inside.top());
    let above = (anchor.top() - SPACE_XS).min(inside.bottom());
    let (room_below, room_above) = (inside.bottom() - below, above - inside.top());
    if room_below >= size.y || room_below >= room_above {
        Placement { pivot: egui::Align2::LEFT_TOP, at: egui::pos2(x, below), room: room_below }
    } else {
        Placement { pivot: egui::Align2::LEFT_BOTTOM, at: egui::pos2(x, above), room: room_above }
    }
}

/// Where a quick pick's box goes this frame: `width` inside its frame, its `pivot` pinned
/// `at`, its rows `rows_height` high at most.
struct BoxPlace {
    width: f32,
    pivot: egui::Align2,
    at: Pos2,
    rows_height: f32,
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
    /// When the field takes the keyboard, its text is all selected, so what is typed
    /// replaces it and Enter keeps it (a value offered again).
    pub select_text: bool,
}

impl QuickPick {
    /// A box open with `text` typed, its field taking the keyboard.
    pub fn with_text(text: &str) -> Self {
        Self { text: text.to_string(), selected: 0, focus: true, select_text: false }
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
        match self.show_with(ui, popup, QuickPickOptions::default(), count, list, |_, _| {}) {
            QuickPicked::Open | QuickPicked::Create => QuickAnswer::Open,
            QuickPicked::Closed => QuickAnswer::Closed,
            QuickPicked::Chosen(at) => QuickAnswer::Chosen(at),
        }
    }

    /// [`QuickPick::show`] placed and extended by `options` (see [`QuickPickOptions`]), with
    /// `footer` drawn under the rows, given what is typed: the program's own part of the box
    /// (another field, a note, its buttons), whose clicks are the box's. ↑ ↓ go round the
    /// rows and the create row, the last; Enter on it or a click on it answers
    /// [`QuickPicked::Create`]. With no rows the create row is the one chosen. Enter is the
    /// box's even while a field of the footer has the keyboard.
    pub fn show_with(
        &mut self,
        ui: &Ui,
        popup: QuickPopup<'_>,
        options: QuickPickOptions<'_>,
        count: usize,
        list: impl FnOnce(&mut Ui, usize, bool) -> Option<usize>,
        footer: impl FnOnce(&mut Ui, &str),
    ) -> QuickPicked {
        let focus = std::mem::take(&mut self.focus);
        let select_text = focus && std::mem::take(&mut self.select_text);
        let create = options.create;
        let positions = count + usize::from(create.is_some());
        let frame = egui::Frame::popup(ui.style()).inner_margin(POPUP_MARGIN);
        let rows = options.rows.map_or(QUICK_ROWS, |rows| rows as f32);
        let BoxPlace { width, pivot, at, rows_height } = Self::place(ui, &popup, &frame, options.placement, rows);
        let (mut taken, mut escape) = (None, false);
        let area = egui::Area::new(popup.id)
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(at)
            .constrain_to(ui.ctx().content_rect().shrink(SPACE_S));
        let shown = area.show(ui.ctx(), |ui| {
            // Taken before the field sees them, while keys reach the box.
            let [up, down, enter, esc] =
                [Key::ArrowUp, Key::ArrowDown, Key::Enter, Key::Escape].map(|key| input::take_popup_key(ui, key));
            self.selected = moved(self.selected, positions, up, down);
            taken = enter.then(|| Self::taken(self.selected, count, create.is_some())).flatten();
            escape = esc;
            frame.show(ui, |ui| {
                ui.set_width(width);
                let field = ui.add(controls::text_field(&mut self.text).desired_width(width).hint_text(popup.hint));
                if focus {
                    field.request_focus();
                }
                if select_text {
                    controls::field::select_chars(ui.ctx(), field.id, 0..self.text.chars().count());
                }
                if field.changed() {
                    self.selected = 0;
                }
                ui.add_space(SPACE_XS);
                let clicked = popup_scroll(ui, rows_height, |ui| {
                    let row = list(ui, self.selected, up || down).map(Taken::Row);
                    let create = create.and_then(|words| {
                        let lit = self.selected == count;
                        let response =
                            nav::quick_row(ui, Some((Icon::Add.into(), Ink::Accent)), words, None, None, lit);
                        if lit && (up || down) {
                            response.scroll_to_me(None);
                        }
                        response.clicked().then_some(Taken::Create)
                    });
                    row.or(create)
                });
                if clicked.is_some() {
                    taken = clicked;
                }
                footer(ui, &self.text);
            });
        });
        let clicked_outside = !options.keep_open_on_click_outside
            && ui.input(|input| input.pointer.any_pressed())
            && ui.input(|input| input.pointer.interact_pos()).is_some_and(|at| !shown.response.rect.contains(at));
        match taken {
            _ if escape || clicked_outside => QuickPicked::Closed,
            Some(Taken::Row(at)) if at < count => QuickPicked::Chosen(at),
            Some(Taken::Create) => QuickPicked::Create,
            _ => QuickPicked::Open,
        }
    }

    /// Where the box for `popup` goes, framed by `frame`, at `placement`, `rows` high at most:
    /// its width, the point its `pivot` is pinned at and the rows' height.
    fn place(ui: &Ui, popup: &QuickPopup<'_>, frame: &egui::Frame, placement: QuickPlacement, rows: f32) -> BoxPlace {
        let density = Density::of(ui);
        let rows_height = density.row_height() * rows;
        let window = ui.ctx().content_rect();
        let chrome = frame.total_margin().sum();
        let fit = |width: f32| width.min(window.width() - 2.0 * SPACE_S - chrome.x).max(0.0);
        match placement {
            QuickPlacement::Top => BoxPlace {
                width: QUICK_WIDTH.min(popup.area.width() - SPACE_XXL).max(QUICK_MIN_WIDTH),
                pivot: egui::Align2::CENTER_TOP,
                at: egui::pos2(popup.area.center().x, popup.area.top() + SPACE_S),
                rows_height,
            },
            QuickPlacement::Below(anchor) => {
                let width = fit(anchor.width().clamp(QUICK_MIN_WIDTH, QUICK_WIDTH));
                let field = ui.text_style_height(&egui::TextStyle::Body) + density.field_margin().sum().y;
                let fixed = chrome.y + field.max(ui.spacing().interact_size.y) + SPACE_XS;
                let placed = anchored(anchor, window, egui::vec2(width + chrome.x, fixed + rows_height));
                let rows_height = rows_height.min(placed.room - fixed).max(density.row_height());
                BoxPlace { width, pivot: placed.pivot, at: placed.at, rows_height }
            }
            QuickPlacement::At(at) => {
                BoxPlace { width: fit(QUICK_MIN_WIDTH), pivot: egui::Align2::LEFT_TOP, at, rows_height }
            }
        }
    }

    /// What Enter takes with `selected` chosen among `count` rows and the create row after
    /// them when `create`: that row, else nothing.
    fn taken(selected: usize, count: usize, create: bool) -> Option<Taken> {
        match selected {
            at if at < count => Some(Taken::Row(at)),
            at if at == count && create => Some(Taken::Create),
            _ => None,
        }
    }
}
