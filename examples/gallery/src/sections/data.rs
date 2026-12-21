//! Data: a hundred thousand rows drawn only where in view, the data table with its marks, and
//! quick pick with its fuzzy match, over a box or by a target with a row that creates what is
//! typed.

use egui::{Rect, RichText, ScrollArea, Sense, Ui};
use trellis::egui::controls;
use trellis::egui::data::{
    self, QuickAnswer, QuickPick, QuickPickOptions, QuickPicked, QuickPlacement, QuickPopup, RowMark, TableAction,
    TableModel, TableState,
};
use trellis::egui::icons::Icon;
use trellis::egui::look::{self as tokens, Ink, Palette};
use trellis::egui::nav;

use super::{boxed, caption, group};

/// How many rows the long list has.
const ROWS: usize = 100_000;

/// What quick pick offers: (icon, name, where, keys).
const COMMANDS: [(Icon, &str, &str, Option<&str>); 8] = [
    (Icon::File, "main.rs", "src", None),
    (Icon::File, "lib.rs", "crates/trellis/src", None),
    (Icon::Settings, "Preferences", "Command", Some("Ctrl+,")),
    (Icon::Search, "Find in files", "Command", Some("Ctrl+Shift+F")),
    (Icon::Terminal, "New terminal", "Command", Some("Ctrl+`")),
    (Icon::Branch, "Switch branch", "Command", None),
    (Icon::Keyboard, "Keyboard shortcuts", "Command", Some("Ctrl+K Ctrl+S")),
    (Icon::FileText, "markdown.rs", "examples/gallery/src/sections", None),
];

/// The table's rows: a class, its count, its colour, a note.
struct Classes {
    cells: Vec<[String; 4]>,
    version: u64,
}

impl Default for Classes {
    fn default() -> Self {
        let row = |name: &str, count: &str, colour: &str, note: &str| [name, count, colour, note].map(str::to_string);
        Self {
            cells: vec![
                row("car", "4210", "#2563EB", "includes vans"),
                row("person", "3982", "#16A34A", ""),
                row("bicycle", "611", "#D97706", "with or without rider"),
                row("traffic light", "1290", "#DC2626", ""),
                row("bus", "204", "#7C3AED", "added this session"),
                row("truck", "388", "#0891B2", "to be removed"),
            ],
            version: 1,
        }
    }
}

impl TableModel for Classes {
    fn rows(&self) -> usize {
        self.cells.len()
    }
    fn columns(&self) -> usize {
        4
    }
    fn cell(&self, row: usize, column: usize) -> &str {
        self.cells.get(row).and_then(|cells| cells.get(column)).map_or("", String::as_str)
    }
    fn title(&self, column: usize) -> String {
        ["name", "count", "colour", "note"].get(column).copied().unwrap_or_default().to_string()
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn key(&self, column: usize) -> bool {
        column == 0
    }
    fn detail(&self, column: usize) -> Option<String> {
        ["text", "integer", "text", "text"].get(column).map(|kind| kind.to_string())
    }
    fn is_null(&self, row: usize, column: usize) -> bool {
        column == 3 && self.cell(row, column).is_empty()
    }
    fn row_mark(&self, row: usize) -> RowMark {
        match row {
            4 => RowMark::Added,
            5 => RowMark::Removed,
            _ => RowMark::Same,
        }
    }
    fn changed(&self, row: usize, column: usize) -> bool {
        row == 0 && column == 1
    }
}

/// What the page keeps: the list's row chosen, the table and its state, quick pick, and the
/// class picker by its button with the classes it has made.
pub struct State {
    chosen: usize,
    shown: std::ops::Range<usize>,
    table: Classes,
    table_state: TableState,
    quick: Option<QuickPick>,
    picked: String,
    classes: Vec<String>,
    class_pick: Option<QuickPick>,
    class: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            chosen: 3,
            shown: 0..0,
            table: Classes::default(),
            table_state: TableState::default(),
            quick: None,
            picked: String::new(),
            classes: ["car", "cat", "dog", "person"].map(String::from).to_vec(),
            class_pick: None,
            class: String::new(),
        }
    }
}

impl State {
    /// As a PNG shows it: both quick picks open with something typed, the class picker
    /// offering to create it.
    pub fn for_shot() -> Self {
        Self {
            quick: Some(QuickPick::with_text("re")),
            class_pick: Some(QuickPick::with_text("ca")),
            ..Self::default()
        }
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Rows drawn only where in view", |ui| {
        caption(
            ui,
            &format!("virtual_rows over {ROWS} rows; drawn now: {:?}. Click a row; list_row fills it.", state.shown),
        );
        boxed(ui, 200.0, |ui| {
            let area = ScrollArea::vertical().id_salt("gallery-rows").auto_shrink([false, false]);
            let palette = Palette::of(ui);
            state.shown = data::virtual_rows(ui, area, tokens::ROW_HEIGHT, ROWS, |ui, row| {
                let response = data::list_row(ui, tokens::ROW_HEIGHT, Sense::click(), state.chosen == row, true);
                let text = format!("Row {row:>6} · image_{row:06}.jpg");
                let at = response.rect.left_center() + egui::vec2(tokens::SPACE_S, 0.0);
                let font = egui::TextStyle::Body.resolve(ui.style());
                ui.painter().text(at, egui::Align2::LEFT_CENTER, text, font, palette.text);
                if response.clicked() {
                    state.chosen = row;
                }
            });
        });
    });
    group(ui, "Data table", |ui| {
        caption(
            ui,
            "Click a title to sort; double-click a cell to edit. The key column, a NULL, an added row, a removed row and a changed cell are marked.",
        );
        boxed(ui, 200.0, |ui| {
            let actions =
                data::table(ui, "gallery-table", &state.table, &mut state.table_state, Some(Icon::Key.into()));
            for action in actions {
                let TableAction::Edit { row, column, text } = action;
                if let Some(cell) = state.table.cells.get_mut(row).and_then(|cells| cells.get_mut(column)) {
                    *cell = text;
                    state.table.version += 1;
                }
            }
        });
    });
    group(ui, "Quick pick", |ui| quick(ui, state));
    group(ui, "Quick pick by a target", |ui| class_pick(ui, state));
}

/// The commands matching what is typed, best first, as indexes of [`COMMANDS`].
fn matches(typed: &str) -> Vec<usize> {
    let mut scored: Vec<(i64, usize)> = COMMANDS
        .iter()
        .enumerate()
        .filter_map(|(at, (_, name, _, _))| data::fuzzy_score(name, typed).map(|score| (score, at)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, at)| at).collect()
}

/// Quick pick over a box of the page: its field, the rows that match, the one chosen.
fn quick(ui: &mut Ui, state: &mut State) {
    caption(ui, "fuzzy_score orders the rows; ↑ ↓ choose, Enter or a click picks, Esc or a click elsewhere closes.");
    ui.horizontal(|ui| {
        if controls::secondary_button(ui, "Open quick pick").clicked() {
            state.quick = Some(QuickPick::with_text(""));
        }
        if !state.picked.is_empty() {
            ui.label(RichText::new(format!("Picked: {}", state.picked)).color(Palette::of(ui).text_muted));
        }
    });
    let mut area = Rect::NOTHING;
    boxed(ui, 300.0, |ui| area = ui.max_rect());
    let Some(pick) = &mut state.quick else { return };
    let shown = matches(&pick.text);
    let tint = Ink::Muted;
    let popup = QuickPopup { id: ui.id().with("gallery-quick"), area, hint: "Type a file or a command" };
    let answer = pick.show(ui, popup, shown.len(), |ui, selected, moved| {
        data::pick_rows(ui, &shown, selected, moved, "Nothing matches", |ui, at, chosen| {
            let (icon, name, place, keys) = COMMANDS.get(*at)?;
            Some(nav::quick_row(ui, Some(((*icon).into(), tint)), name, Some(place), *keys, chosen))
        })
    });
    match answer {
        QuickAnswer::Open => {}
        QuickAnswer::Closed => state.quick = None,
        QuickAnswer::Chosen(at) => {
            state.picked =
                shown.get(at).and_then(|at| COMMANDS.get(*at)).map(|command| command.1.to_string()).unwrap_or_default();
            state.quick = None;
        }
    }
}

/// A class picker under its button: the classes matching what is typed, then a row that
/// creates a class of that name when the name is new.
fn class_pick(ui: &mut Ui, state: &mut State) {
    caption(
        ui,
        "show_with: the box opens below its target (above where there is no room) with the last class selected, ends in a create row the program words and offers, stays open when clicked beside, and ends in the program's own part.",
    );
    let button = ui.horizontal(|ui| {
        let button = controls::secondary_button(ui, "Choose a class");
        if button.clicked() {
            state.class_pick = Some(QuickPick { select_text: true, ..QuickPick::with_text(&state.class) });
        }
        if !state.class.is_empty() {
            ui.label(RichText::new(format!("Class: {}", state.class)).color(Palette::of(ui).text_muted));
        }
        button.rect
    });
    // Room below the button for the box at its tallest, so it opens below.
    boxed(ui, 400.0, |_| {});
    let Some(pick) = &mut state.class_pick else { return };
    let typed = pick.text.trim().to_string();
    let shown: Vec<usize> = (0..state.classes.len())
        .filter(|at| state.classes.get(*at).is_some_and(|name| data::fuzzy_score(name, &typed).is_some()))
        .collect();
    let new = !typed.is_empty() && !state.classes.iter().any(|name| name.eq_ignore_ascii_case(&typed));
    let create = format!("Create class \u{201c}{typed}\u{201d}");
    let options = QuickPickOptions {
        placement: QuickPlacement::Below(button.inner),
        create: new.then_some(create.as_str()),
        rows: Some(6),
        keep_open_on_click_outside: true,
    };
    let popup = QuickPopup { id: ui.id().with("gallery-class"), area: ui.max_rect(), hint: "Class name" };
    let mut cancelled = false;
    let answer = pick.show_with(
        ui,
        popup,
        options,
        shown.len(),
        |ui, selected, moved| {
            data::pick_rows(ui, &shown, selected, moved, "", |ui, at, chosen| {
                let name = state.classes.get(*at)?;
                Some(nav::quick_row(ui, Some((Icon::Tag.into(), Ink::Muted)), name, None, None, chosen))
            })
        },
        |ui, _| {
            ui.separator();
            cancelled = controls::Button::new("Cancel").compact().show(ui).clicked();
        },
    );
    if cancelled {
        state.class_pick = None;
        return;
    }
    match answer {
        QuickPicked::Open => {}
        QuickPicked::Closed => state.class_pick = None,
        QuickPicked::Chosen(at) => {
            state.class = shown.get(at).and_then(|at| state.classes.get(*at)).cloned().unwrap_or_default();
            state.class_pick = None;
        }
        QuickPicked::Create => {
            state.classes.push(typed.clone());
            state.class = typed;
            state.class_pick = None;
        }
    }
}
