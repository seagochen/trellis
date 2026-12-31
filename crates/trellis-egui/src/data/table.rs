//! A table of text cells: what a CSV file shows as, and a SQL query's answer. It knows nothing of where its cells come from: a [`TableModel`] gives them,
//! and what the user does comes back as [`TableAction`]s for the owner to apply. Only the
//! rows in view are drawn, so a table of a hundred thousand rows scrolls as one of ten.
//!
//! Sorting by a column only changes the order shown, never the model.
//!
//! A CSV file and a database table share it: a model may say which columns are
//! the rows' key and what each holds, which cells are empty (SQL's NULL), what changed since
//! it was read, and whether it can be edited at all. While a cell is edited, the column's
//! other values that begin with what is typed are offered (↑ ↓ to choose, Tab or a click to
//! take one).
//!
//! The model may change between frames (a new answer, rows removed, an edit applied): when
//! its [`TableModel::version`] changes, an edit going on is given up, as its row may now be
//! another or gone; and at every frame the selection is held within the model's rows and
//! columns, or cleared when it has none, and a sort by a column it no longer has is dropped. A program that wants to keep an edit's draft over a
//! change takes it with [`TableState::pending_edit`] before it changes the model.

use egui::{Align2, FontId, ImageSource, Rect, Sense, Ui, Vec2};

use crate::icons;
use crate::input;
use crate::look::{
    BODY_SIZE, Density, DisabledStyle, ICON_SIZE, Ink, LABEL_SIZE, MENU_MIN_WIDTH, POPUP_MARGIN, Palette, SPACE_S,
    SPACE_XS, SPACE_XXS, TABLE_COLUMN_MAX_WIDTH, TABLE_COLUMN_MIN_WIDTH, TABLE_NUMBER_WIDTH, Tone, VEIL_STRIPE,
};

/// Where a table's cells come from.
pub trait TableModel {
    /// How many rows (the header row aside).
    fn rows(&self) -> usize;
    /// How many columns.
    fn columns(&self) -> usize;
    /// The text of a cell; empty past a short row's end.
    fn cell(&self, row: usize, column: usize) -> &str;
    /// A column's title.
    fn title(&self, column: usize) -> String;
    /// Changes whenever any cell, row or column does: what the table keeps (its sorted
    /// order, its column widths) is worked out again then, and an edit going on is given up.
    fn version(&self) -> u64;
    /// Whether its cells can be edited.
    fn editable(&self) -> bool {
        true
    }
    /// Whether a column is (part of) the rows' key, marked in its title.
    fn key(&self, column: usize) -> bool {
        let _ = column;
        false
    }
    /// What a column holds (its type), faint after its title.
    fn detail(&self, column: usize) -> Option<String> {
        let _ = column;
        None
    }
    /// Whether a cell holds no value at all (SQL's NULL), shown as such.
    fn is_null(&self, row: usize, column: usize) -> bool {
        let _ = (row, column);
        false
    }
    /// How a row stands against what was read.
    fn row_mark(&self, row: usize) -> RowMark {
        let _ = row;
        RowMark::Same
    }
    /// Whether a cell differs from what was read.
    fn changed(&self, row: usize, column: usize) -> bool {
        let _ = (row, column);
        false
    }
}

/// How a row stands against what was read: the same, added, or to be removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowMark {
    /// As read.
    #[default]
    Same,
    /// Added since.
    Added,
    /// To be removed.
    Removed,
}

/// How many of a column's values are offered while a cell is edited.
const SUGGESTED: usize = 8;
/// How many rows are looked at for them.
const SUGGESTED_FROM: usize = 10_000;

/// The values of `column` in `model` that begin with `typed` (any case), each once, `typed`
/// itself aside: what editing a cell offers.
pub fn suggestions(model: &dyn TableModel, column: usize, typed: &str) -> Vec<String> {
    if typed.is_empty() {
        return Vec::new();
    }
    let lower = typed.to_lowercase();
    let mut found: Vec<String> = Vec::new();
    for row in 0..model.rows().min(SUGGESTED_FROM) {
        if model.is_null(row, column) {
            continue;
        }
        let cell = model.cell(row, column);
        if cell != typed && cell.to_lowercase().starts_with(&lower) && !found.iter().any(|seen| seen == cell) {
            found.push(cell.to_string());
            if found.len() == SUGGESTED {
                break;
            }
        }
    }
    found
}

/// What the user did to a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableAction {
    /// A cell was edited to `text`.
    Edit {
        /// The cell's row in the model.
        row: usize,
        /// The cell's column.
        column: usize,
        /// Its new text.
        text: String,
    },
}

/// What a table keeps between frames: the selected cell, the cell being edited, the sort
/// and what was worked out for the model's version. It clones, so it can be kept in egui's
/// memory (a chart's table view keeps it there).
#[derive(Clone, Default)]
pub struct TableState {
    /// The selected cell (row and column in the model): held within the model's rows and
    /// columns at every frame, none when it has none.
    pub selected: Option<(usize, usize)>,
    /// The model version last seen: an edit going on began on it.
    version: Option<u64>,
    /// The cell being edited and its text so far.
    editing: Option<(usize, usize, String)>,
    /// The value offered while editing that ↑ ↓ chose, if any.
    suggestion: Option<usize>,
    /// For how many more frames the edit's text is selected whole, so typing replaces it,
    /// as in a spreadsheet: a few, as the click that began it may still move the cursor in
    /// the field just placed.
    fresh_edit: u8,
    /// The column sorted by and which way: dropped at a frame whose model has no such column.
    pub sort: Option<Sort>,
    /// The order rows are shown in, and the model version and sort it is for.
    order: Option<Order>,
    /// Each column's width, for a model version.
    widths: Option<(u64, Vec<f32>)>,
}

/// The rows of a table in the order shown: for which model version and sort, and the
/// model's row of each one shown.
type Order = (u64, Option<Sort>, Vec<usize>);

/// For how many frames a new edit keeps its text selected.
const SELECTED_FOR: u8 = 3;
/// How many rows are looked at to size the columns.
const SIZED_FROM: usize = 200;
/// Room either side of a cell's text.
const PADDING: f32 = SPACE_S;
/// The characters a key column's mark takes in its title's width.
const KEY_MARK_CHARS: usize = 3;

impl TableState {
    /// The active cell's changed draft, still owned by this table state. Callers can
    /// protect it before an operation takes the field's focus.
    pub fn pending_edit(&self, model: &dyn TableModel) -> Option<(usize, usize, &str)> {
        let (row, column, text) = self.editing.as_ref()?;
        if !cell_editable(model, *row, *column) {
            return None;
        }
        (text != model.cell(*row, *column) || model.is_null(*row, *column)).then_some((*row, *column, text))
    }

    /// End the active editor so its draft cannot later apply to another page's row.
    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.suggestion = None;
        self.fresh_edit = 0;
    }

    /// Whether a cell is being edited.
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// Begin editing cell (`row`, `column`) of `model`.
    fn edit(&mut self, model: &dyn TableModel, row: usize, column: usize) {
        if !model.editable() || !cell_editable(model, row, column) {
            return;
        }
        self.suggestion = None;
        let text = if model.is_null(row, column) { String::new() } else { model.cell(row, column).to_string() };
        self.editing = Some((row, column, text));
        self.fresh_edit = SELECTED_FOR;
    }

    /// Row `shown` of the table as the model counts it.
    pub fn model_row(&self, shown: usize) -> usize {
        self.order.as_ref().and_then(|(_, _, order)| order.get(shown).copied()).unwrap_or(shown)
    }

    /// Keep up with `model` as it is now: an edit begun on another version of it given up,
    /// the selection held within its rows and columns, a sort by a column it no longer has
    /// dropped.
    fn follow(&mut self, model: &dyn TableModel) {
        let version = model.version();
        if self.version != Some(version) {
            self.cancel_edit();
            self.version = Some(version);
        }
        self.sort = self.sort.filter(|sort| sort.column < model.columns());
        let last = model.rows().checked_sub(1).zip(model.columns().checked_sub(1));
        self.selected = self
            .selected
            .zip(last)
            .map(|((row, column), (last_row, last_column))| (row.min(last_row), column.min(last_column)));
    }

    /// Work out the order and widths again if the model or sort changed.
    fn refresh(&mut self, model: &dyn TableModel, font: &FontId, ui: &Ui) {
        let version = model.version();
        if self.order.as_ref().is_none_or(|(of, sort, _)| *of != version || *sort != self.sort) {
            let mut order: Vec<usize> = (0..model.rows()).collect();
            if let Some(Sort { column, ascending }) = self.sort {
                order.sort_by(|a, b| {
                    let ordered = sort_key(model.cell(*a, column)).cmp(&sort_key(model.cell(*b, column)));
                    if ascending { ordered } else { ordered.reverse() }
                });
            }
            self.order = Some((version, self.sort, order));
        }
        if self.widths.as_ref().is_none_or(|(of, _)| *of != version) {
            let char_width = ui.fonts_mut(|fonts| fonts.glyph_width(font, '0'));
            let widths = (0..model.columns()).map(|column| column_width(model, column, char_width)).collect();
            self.widths = Some((version, widths));
        }
    }
}

/// Whether cell (`row`, `column`) is one `model` has, its row not to be removed.
fn cell_editable(model: &dyn TableModel, row: usize, column: usize) -> bool {
    row < model.rows() && column < model.columns() && model.row_mark(row) != RowMark::Removed
}

/// How wide `column` starts: its longest text among its title (with its detail and the key's
/// mark) and its first rows, held between the narrowest and widest a column starts.
fn column_width(model: &dyn TableModel, column: usize, char_width: f32) -> f32 {
    let detail = model.detail(column).map_or(0, |detail| detail.chars().count() + 1);
    let key = if model.key(column) { KEY_MARK_CHARS } else { 0 };
    let title = model.title(column).chars().count() + detail + key;
    let longest = std::iter::once(title)
        .chain((0..model.rows().min(SIZED_FROM)).map(|row| model.cell(row, column).chars().count()))
        .max()
        .unwrap_or(0);
    (longest as f32 * char_width + 2.0 * PADDING + ICON_SIZE).clamp(TABLE_COLUMN_MIN_WIDTH, TABLE_COLUMN_MAX_WIDTH)
}

/// The column a table is sorted by, and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    /// The model's column.
    pub column: usize,
    /// Smallest first; otherwise largest first.
    pub ascending: bool,
}

/// Where a cell sorts ([`sort_key`]): numbers first, by value, then text, by its chars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortKey<'a> {
    /// A cell that reads as a number.
    Number(Number),
    /// Any other cell, as it is written.
    Text(&'a str),
}

/// How a cell sorts: numbers first, by value, then text, by its chars: a total order,
/// whatever the column mixes (a partial order made sorting loop on mixed columns).
pub fn sort_key(cell: &str) -> SortKey<'_> {
    match cell.trim().parse::<f64>() {
        Ok(value) => SortKey::Number(Number(value)),
        Err(_) => SortKey::Text(cell),
    }
}

/// A number ordered as [`f64::total_cmp`] orders it.
#[derive(Clone, Copy, Debug)]
pub struct Number(f64);

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0).is_eq()
    }
}

impl Eq for Number {}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// A cell's text on one line: line breaks shown as `⏎`.
pub fn one_line(text: &str) -> String {
    text.replace("\r\n", "⏎").replace('\n', "⏎")
}

/// Draw `model` in `ui` with `state`; what the user did. Click a cell to select it;
/// double-click, Enter or F2 edits it, its text selected so typing replaces it (Enter keeps
/// the edit, Escape drops it); click a column's title to sort by it, again to sort the other
/// way, a third time to stop. A key column's title shows `key_icon` (the program's). `id_salt`
/// tells the table from others in the same `ui` (its scrolling, cells and edit). Disabled
/// with the `Ui` ([`layout::enabled`](crate::layout::enabled)), it reads as ever but neither
/// selects, sorts nor edits; where the look has a [`DisabledStyle`] its view is
/// edged in dashes.
pub fn table(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    model: &dyn TableModel,
    state: &mut TableState,
    key_icon: Option<ImageSource<'_>>,
) -> Vec<TableAction> {
    let font = FontId::proportional(BODY_SIZE);
    let row_height = Density::of(ui).row_height();
    state.follow(model);
    state.refresh(model, &font, ui);
    let widths = state.widths.as_ref().map(|(_, widths)| widths.clone()).unwrap_or_default();
    let total_width = TABLE_NUMBER_WIDTH + widths.iter().sum::<f32>();
    let rows = model.rows();
    let mut actions = Vec::new();
    let mut sort_clicked = None;
    let was_editing = state.editing();
    let palette = Palette::of(ui);
    let id = ui.make_persistent_id(("trellis-table", id_salt));
    let scrolled =
        egui::ScrollArea::both().id_salt(id).auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
            ui.set_min_size(Vec2::new(total_width, row_height * (rows + 1) as f32));
            let grid = Grid {
                id,
                origin: ui.min_rect().min,
                row_height,
                viewport,
                widths: &widths,
                total_width,
                font: &font,
                painter: ui.painter().clone(),
                palette: &palette,
                key_icon: key_icon.clone(),
            };
            let holder = ui.interact(ui.clip_rect(), id.with("keys"), Sense::focusable_noninteractive());
            // Before the rows, so an edit the keys begin has its field placed this frame.
            keys(ui, model, state, &holder);
            let first = ((viewport.min.y / row_height).floor() as usize).saturating_sub(1);
            let last = ((viewport.max.y / row_height).ceil() as usize).min(rows);
            // The rows in view (the header takes the first row's place).
            for shown in first..last {
                row_ui(ui, &grid, model, state, shown, &mut actions);
            }
            sort_clicked = header_ui(ui, &grid, model, state);
            hold_keys(ui, &holder, was_editing, state.editing());
        });
    if let Some(style) = DisabledStyle::of(ui) {
        style.paint_outline(ui.painter(), scrolled.inner_rect, 0.0);
    }
    if let Some(column) = sort_clicked {
        state.sort = next_sort(state.sort, column);
    }
    actions
}

/// The id of cell (`row`, `column`) of the table `table`.
fn cell_id(table: egui::Id, row: usize, column: usize) -> egui::Id {
    table.with(("cell", row, column))
}

/// The id of the field that edits the cell `cell`.
fn edit_id(cell: egui::Id) -> egui::Id {
    cell.with("edit")
}

/// The table's hold on the keyboard (`holder`, over its view in `ui`): a click on it while no
/// cell is being edited (`editing`) gives it focus, as does an edit that just ended
/// (`was_editing`) while no other widget took the keyboard; holding focus, the arrows stay with
/// it rather than moving focus on. Reached with Tab too.
fn hold_keys(ui: &Ui, holder: &egui::Response, was_editing: bool, editing: bool) {
    let view = holder.rect;
    // The click, not the press: the release of a press elsewhere takes focus from it.
    let clicked = ui.is_enabled() && !editing && input::clicked_in(ui, view).is_some();
    let ended = was_editing && !editing && input::nobody_focused(ui.ctx());
    if clicked || ended {
        holder.request_focus();
    }
    if holder.has_focus() {
        let keep = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(holder.id, keep));
    }
}

/// Where the table is laid out in its view, and how it is drawn.
struct Grid<'a> {
    /// The table's id, which its cells' and titles' are made from.
    id: egui::Id,
    /// The table's top left corner.
    origin: egui::Pos2,
    /// The height of its header and of each row.
    row_height: f32,
    /// The part of the table in view.
    viewport: Rect,
    widths: &'a [f32],
    total_width: f32,
    font: &'a FontId,
    painter: egui::Painter,
    palette: &'a Palette,
    key_icon: Option<ImageSource<'a>>,
}

/// The sort after a click on `column`'s title: up, then down, then none.
pub fn next_sort(sort: Option<Sort>, column: usize) -> Option<Sort> {
    match sort {
        Some(Sort { column: sorted, ascending: true }) if sorted == column => Some(Sort { column, ascending: false }),
        Some(Sort { column: sorted, ascending: false }) if sorted == column => None,
        _ => Some(Sort { column, ascending: true }),
    }
}

/// Row `shown` (in the sorted order): its number, then its cells.
fn row_ui(
    ui: &mut Ui,
    grid: &Grid<'_>,
    model: &dyn TableModel,
    state: &mut TableState,
    shown: usize,
    actions: &mut Vec<TableAction>,
) {
    let row = state.model_row(shown);
    let top = grid.origin.y + grid.row_height * (shown + 1) as f32;
    let row_rect = Rect::from_min_size(egui::pos2(grid.origin.x, top), Vec2::new(grid.total_width, grid.row_height));
    let fill = match model.row_mark(row) {
        RowMark::Added => Some(grid.palette.success_soft),
        RowMark::Removed => Some(grid.palette.danger_soft),
        RowMark::Same if shown % 2 == 1 => Some(grid.palette.veil(VEIL_STRIPE)),
        RowMark::Same => None,
    };
    if let Some(fill) = fill {
        grid.painter.rect_filled(row_rect, 0.0, fill);
    }
    let number = Rect::from_min_size(row_rect.min, Vec2::new(TABLE_NUMBER_WIDTH, grid.row_height));
    // Under high contrast an added or removed row says so by a sign, not by its fill alone.
    let sign = match model.row_mark(row) {
        RowMark::Added if grid.palette.is_high_contrast() => "+ ",
        RowMark::Removed if grid.palette.is_high_contrast() => "− ",
        _ => "",
    };
    grid.painter.text(
        number.right_center() - Vec2::new(PADDING, 0.0),
        Align2::RIGHT_CENTER,
        format!("{sign}{}", row + 1),
        grid.font.clone(),
        grid.palette.text_muted,
    );
    let mut left = grid.origin.x + TABLE_NUMBER_WIDTH;
    for (column, width) in grid.widths.iter().enumerate() {
        let rect = Rect::from_min_size(egui::pos2(left, top), Vec2::new(*width, grid.row_height));
        left += width;
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let id = cell_id(grid.id, row, column);
        let editing = |state: &TableState| state.editing.as_ref().is_some_and(|(r, c, _)| (*r, *c) == (row, column));
        if !editing(state) {
            cell_input(ui, model, state, (rect, id), (row, column));
        }
        // An edit begun by a double click has its field placed at once, where the cell was.
        if editing(state) {
            edit_ui(ui, grid, model, state, (rect, id), actions);
        } else {
            paint_cell(grid, model, state, rect, (row, column));
        }
    }
}

/// The keys over what editing offers, taken before the field sees them: ↓, ↑ and Tab. Left
/// alone under a modal or while a popup is open ([`input::take_key`]).
fn offered_keys(ui: &Ui, offered: usize) -> (bool, bool, bool) {
    if offered == 0 {
        return (false, false, false);
    }
    let [down, up, tab] =
        [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::Tab].map(|key| input::take_key(ui, key));
    (down, up, tab)
}

/// Select the edit's whole text in the field `edit_id` while the edit is fresh, until text is
/// typed into it: the frame the field takes typing in selects it a last time, so the first
/// character replaces it, and the next ones follow it.
fn select_fresh(ui: &Ui, state: &mut TableState, edit_id: egui::Id) {
    if state.fresh_edit == 0 {
        return;
    }
    let typed = ui.memory(|memory| memory.has_focus(edit_id))
        && ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Ime(egui::ImeEvent::Commit(_))
                )
            })
        });
    state.fresh_edit = if typed { 0 } else { state.fresh_edit - 1 };
    ui.ctx().request_repaint();
    let chars = state.editing.as_ref().map_or(0, |(_, _, text)| text.chars().count());
    crate::controls::field::select_chars(ui.ctx(), edit_id, 0..chars);
}

/// The cell being edited, its text selected the first frames so typing replaces it: Enter
/// or leaving it keeps the edit, Escape drops it. The column's values that begin with what
/// is typed are offered under it.
fn edit_ui(
    ui: &mut Ui,
    grid: &Grid<'_>,
    model: &dyn TableModel,
    state: &mut TableState,
    (rect, id): (Rect, egui::Id),
    actions: &mut Vec<TableAction>,
) {
    let Some((_, column, text)) = state.editing.as_ref() else { return };
    let offered = suggestions(model, *column, text);
    if state.suggestion.is_some_and(|at| at >= offered.len()) {
        state.suggestion = None;
    }
    let (down, up, tab) = offered_keys(ui, offered.len());
    if down {
        state.suggestion = Some(state.suggestion.map_or(0, |at| (at + 1).min(offered.len() - 1)));
    }
    if up {
        state.suggestion = state.suggestion.and_then(|at| at.checked_sub(1));
    }
    let edit_id = edit_id(id);
    select_fresh(ui, state, edit_id);
    let Some((_, _, text)) = state.editing.as_mut() else { return };
    let margin = Vec2::new(SPACE_XS, SPACE_XXS);
    let edit = ui.put(rect.shrink(1.0), |ui: &mut Ui| {
        let edit = egui::TextEdit::singleline(&mut *text).font(grid.font.clone()).margin(margin);
        crate::controls::show_text(ui, edit_id, edit, crate::controls::TextUse::Edited).response.response
    });
    if !edit.has_focus() {
        // Only then: asking for it again ends what an input method is composing.
        edit.request_focus();
    }
    let taken = suggestions_ui(ui, (rect, id), &offered, state.suggestion);
    // Taken, so a dialog around the table neither closes nor answers with them.
    let (enter, escape) = (input::take_key(ui, egui::Key::Enter), input::take_key(ui, egui::Key::Escape));
    let clicked = taken.is_some();
    let at = match (tab, enter) {
        (true, _) => Some(state.suggestion.unwrap_or(0)),
        (false, true) => state.suggestion,
        _ => None,
    };
    let chosen = taken.or_else(|| at.and_then(|at| offered.get(at).cloned()));
    if let (Some(chosen), Some((_, _, text))) = (chosen, state.editing.as_mut()) {
        *text = chosen;
    }
    let keep = enter || tab || clicked || (edit.lost_focus() && !over_offered(ui, id));
    finish_edit(model, state, escape, keep, actions);
}

/// Drop the edit on Escape, or keep it when `keep` and it changed the cell.
fn finish_edit(
    model: &dyn TableModel,
    state: &mut TableState,
    escape: bool,
    keep: bool,
    actions: &mut Vec<TableAction>,
) {
    if escape {
        state.editing = None;
    } else if keep
        && let Some((row, column, text)) = state.editing.take()
        && (text != model.cell(row, column) || model.is_null(row, column))
    {
        actions.push(TableAction::Edit { row, column, text });
    }
}

/// Whether the pointer is over the values offered under the cell being edited: pressing
/// one takes the field's focus, but not the edit.
fn over_offered(ui: &Ui, id: egui::Id) -> bool {
    let area = ui.ctx().memory(|memory| memory.area_rect(id.with("offered")));
    let pointer = ui.input(|input| input.pointer.interact_pos());
    matches!((area, pointer), (Some(area), Some(pointer)) if area.contains(pointer))
}

/// The values offered under the cell being edited, `chosen` lit; the one clicked.
fn suggestions_ui(ui: &Ui, (rect, id): (Rect, egui::Id), offered: &[String], chosen: Option<usize>) -> Option<String> {
    if offered.is_empty() {
        return None;
    }
    let mut taken = None;
    let popup = |ui: &mut Ui| {
        egui::Frame::popup(ui.style()).inner_margin(POPUP_MARGIN).show(ui, |ui| {
            ui.set_min_width(rect.width().max(MENU_MIN_WIDTH));
            ui.spacing_mut().item_spacing.y = 0.0;
            for (at, value) in offered.iter().enumerate() {
                let row = crate::nav::quick_row(ui, None, &one_line(value), None, None, chosen == Some(at));
                if row.clicked() {
                    taken = Some(value.clone());
                }
            }
        });
    };
    egui::Area::new(id.with("offered"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom())
        .show(ui.ctx(), popup);
    taken
}

/// A cell not being edited (`id`, over `rect`): a click selects it, a double click edits it.
fn cell_input(
    ui: &Ui,
    model: &dyn TableModel,
    state: &mut TableState,
    (rect, id): (Rect, egui::Id),
    (row, column): (usize, usize),
) {
    let response = ui.interact(rect, id, Sense::click());
    if response.clicked() {
        state.selected = Some((row, column));
    }
    if response.double_clicked() {
        state.edit(model, row, column);
    }
}

/// A cell not being edited: its text on one line (NULL faint), lit when selected, tinted
/// when changed.
fn paint_cell(grid: &Grid<'_>, model: &dyn TableModel, state: &TableState, rect: Rect, (row, column): (usize, usize)) {
    let (painter, palette) = (&grid.painter, grid.palette);
    let mark = model.row_mark(row);
    if mark == RowMark::Same && model.changed(row, column) {
        painter.rect_filled(rect, 0.0, palette.warning_soft);
        if palette.is_high_contrast() {
            // A corner mark, so a changed cell shows by a shape too.
            let corner = rect.left_top();
            let side = PADDING;
            let points = vec![corner, corner + Vec2::new(side, 0.0), corner + Vec2::new(0.0, side)];
            painter.add(egui::Shape::convex_polygon(points, palette.warning, egui::Stroke::NONE));
        }
    }
    if state.selected == Some((row, column)) {
        painter.rect_filled(rect, 0.0, palette.accent_soft);
        painter.rect_stroke(rect, 0.0, palette.line(palette.accent_ink), egui::StrokeKind::Inside);
    }
    let null = model.is_null(row, column);
    let text = if null { NULL.to_string() } else { one_line(model.cell(row, column)) };
    let ink = if null || mark == RowMark::Removed { palette.text_muted } else { palette.text };
    let galley = painter.layout(text, grid.font.clone(), ink, f32::INFINITY);
    let clip = painter.with_clip_rect(
        rect.shrink2(Vec2::new(PADDING, 0.0)).intersect(grid.viewport.translate(grid.origin.to_vec2())),
    );
    let width = galley.size().x;
    clip.galley(egui::pos2(rect.left() + PADDING, rect.center().y - galley.size().y / 2.0), galley, ink);
    if mark == RowMark::Removed {
        let y = rect.center().y;
        let line = (rect.left() + PADDING)..=(rect.left() + PADDING + width).min(rect.right() - PADDING);
        clip.hline(line, y, palette.line(palette.danger));
    }
    painter.vline(rect.right(), rect.y_range(), palette.line(palette.border));
}

/// How a cell with no value at all is shown.
const NULL: &str = "NULL";

/// The arrow after the title of the column sorted by.
fn sort_arrow(sort: Option<Sort>, column: usize) -> &'static str {
    match sort {
        Some(Sort { column: sorted, ascending: true }) if sorted == column => " ↑",
        Some(Sort { column: sorted, ascending: false }) if sorted == column => " ↓",
        _ => "",
    }
}

/// The header, kept at the top of the view: each column's title, with ↑ or ↓ on the one
/// sorted by. The column whose title was clicked.
fn header_ui(ui: &mut Ui, grid: &Grid<'_>, model: &dyn TableModel, state: &TableState) -> Option<usize> {
    let (painter, palette) = (&grid.painter, grid.palette);
    let top = grid.origin.y + grid.viewport.min.y;
    let header = Rect::from_min_size(egui::pos2(grid.origin.x, top), Vec2::new(grid.total_width, grid.row_height));
    painter.rect_filled(header, 0.0, palette.surface);
    painter.hline(header.x_range(), header.bottom(), palette.line(palette.border_strong));
    let mut clicked = None;
    let mut left = grid.origin.x + TABLE_NUMBER_WIDTH;
    for (column, width) in grid.widths.iter().enumerate() {
        let rect = Rect::from_min_size(egui::pos2(left, top), Vec2::new(*width, grid.row_height));
        left += width;
        let response = ui.interact(rect, grid.id.with(("title", column)), Sense::click());
        title_ui(ui, grid, model, state, column, rect);
        if response.clicked() {
            clicked = Some(column);
        }
    }
    clicked
}

/// A column's title in `rect`: the key's mark, its name and sort arrow, its detail faint.
fn title_ui(ui: &Ui, grid: &Grid<'_>, model: &dyn TableModel, state: &TableState, column: usize, rect: Rect) {
    let (painter, palette) = (&grid.painter, grid.palette);
    let mut job = egui::text::LayoutJob::default();
    let title = format!("{}{}", one_line(&model.title(column)), sort_arrow(state.sort, column));
    job.append(&title, 0.0, egui::text::TextFormat::simple(grid.font.clone(), palette.text));
    if let Some(detail) = model.detail(column).filter(|detail| !detail.is_empty()) {
        let small = FontId::proportional(LABEL_SIZE);
        job.append(&detail, SPACE_XS, egui::text::TextFormat::simple(small, palette.text_muted));
    }
    let galley = painter.layout_job(job);
    let mut text_left = rect.left() + PADDING;
    let clip = painter.with_clip_rect(rect.shrink2(Vec2::new(PADDING, 0.0)));
    if model.key(column)
        && let Some(icon) = grid.key_icon.clone()
    {
        let at =
            Rect::from_center_size(egui::pos2(text_left + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
        icons::paint(ui.painter(), at, icon, Ink::Tone(Tone::Warning));
        text_left += ICON_SIZE + SPACE_XS;
    }
    clip.galley(egui::pos2(text_left, rect.center().y - galley.size().y / 2.0), galley, palette.text);
    painter.vline(rect.right(), rect.y_range(), palette.line(palette.border));
}

/// The keys over a selected cell, while the table holds the keyboard (`holder`, as
/// [`input::holds_keys`] decides): arrows move, Enter or F2 edits; each taken.
fn keys(ui: &Ui, model: &dyn TableModel, state: &mut TableState, holder: &egui::Response) {
    if state.editing.is_some() || !input::holds_keys(holder) {
        return;
    }
    let Some((row, column)) = state.selected else { return };
    let shown = state.order.as_ref().and_then(|(_, _, order)| order.iter().position(|r| *r == row)).unwrap_or(row);
    let [up, down, left, right, enter, f2] = [
        egui::Key::ArrowUp,
        egui::Key::ArrowDown,
        egui::Key::ArrowLeft,
        egui::Key::ArrowRight,
        egui::Key::Enter,
        egui::Key::F2,
    ]
    .map(|key| input::take_key(ui, key));
    let edit = enter || f2;
    if edit {
        state.edit(model, row, column);
        return;
    }
    let shown = step(shown, up, down, model.rows());
    let column = step(column, left, right, model.columns());
    state.selected = Some((state.model_row(shown), column));
}

/// `at` a step back or on among `count`, held within them.
fn step(at: usize, back: bool, on: bool, count: usize) -> usize {
    match (back, on) {
        (true, _) => at.saturating_sub(1),
        (_, true) => (at + 1).min(count.saturating_sub(1)),
        _ => at,
    }
}

#[cfg(test)]
pub(super) fn refresh_for_tests(state: &mut TableState, model: &dyn TableModel, ui: &Ui) {
    state.refresh(model, &FontId::proportional(BODY_SIZE), ui);
}
