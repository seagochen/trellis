//! Data shown a row at a time: quick pick's matching and keys, the table's sort, selection
//! and editing, long lists drawn only where in view; in both themes, sized from the look.

use egui::{Event, Key, Modifiers, Pos2, Rect, Sense};

use super::table::{Sort, next_sort, one_line, refresh_for_tests, sort_key};
use super::*;
use crate::look::{ROW_HEIGHT, TABLE_NUMBER_WIDTH};
use crate::testing::{click, fills, frame_ctx, key, screen, texts, themed};

mod keyboard;
mod picking;
mod sequences;

#[test]
fn a_name_matches_its_chars_in_order_and_runs_count_more() {
    assert!(fuzzy_score("main.py", "mp").is_some());
    assert!(fuzzy_score("main.py", "pm").is_none());
    let run = fuzzy_score("model_utils.py", "model").unwrap_or_default();
    let scattered = fuzzy_score("my_old_editor.py", "model").unwrap_or_default();
    assert!(run > scattered, "{run} {scattered}");
    assert_eq!(fuzzy_score("anything", ""), Some(0));
    assert!(fuzzy_score("README.md", "readme").is_some(), "case is ignored");
    assert!(fuzzy_score("ab", "abc").is_none(), "more than the candidate has");
}

#[test]
fn the_arrows_go_round_the_list_and_never_past_it() {
    assert_eq!(moved(0, 3, false, true), 1);
    assert_eq!(moved(2, 3, false, true), 0, "round the end");
    assert_eq!(moved(0, 3, true, false), 2, "round the start");
    assert_eq!(moved(5, 3, false, false), 2, "held within the list");
    assert_eq!(moved(4, 0, true, true), 4, "no rows: nothing moves");
}

/// A model of cells, editable or not, its second row added; it counts the cells it was asked
/// for that it does not have.
struct Cells {
    cells: Vec<Vec<String>>,
    editable: bool,
    version: u64,
    asked_past: std::cell::Cell<usize>,
}

impl Cells {
    fn of(cells: &[&[&str]]) -> Self {
        let cells = cells.iter().map(|row| row.iter().map(|cell| cell.to_string()).collect()).collect();
        Self { cells, editable: true, version: 0, asked_past: Default::default() }
    }

    /// `rows` rows of `columns` cells, each saying where it is.
    fn sized(rows: usize, columns: usize) -> Self {
        let cells = (0..rows).map(|row| (0..columns).map(|column| format!("r{row}c{column}")).collect()).collect();
        Self { cells, editable: true, version: 0, asked_past: Default::default() }
    }

    /// Keep the first `rows` rows and `columns` columns, as a new answer would: a new version.
    fn shrink(&mut self, rows: usize, columns: usize) {
        self.cells.truncate(rows);
        self.cells.iter_mut().for_each(|cells| cells.truncate(columns));
        self.version += 1;
    }
}

impl TableModel for Cells {
    fn rows(&self) -> usize {
        self.cells.len()
    }
    fn columns(&self) -> usize {
        self.cells.iter().map(Vec::len).max().unwrap_or(0)
    }
    fn cell(&self, row: usize, column: usize) -> &str {
        let cell = self.cells.get(row).and_then(|cells| cells.get(column));
        if cell.is_none() {
            self.asked_past.set(self.asked_past.get() + 1);
        }
        cell.map_or("", String::as_str)
    }
    fn title(&self, column: usize) -> String {
        format!("c{column}")
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn editable(&self) -> bool {
        self.editable
    }
    fn row_mark(&self, row: usize) -> RowMark {
        if row == 1 { RowMark::Added } else { RowMark::Same }
    }
}

#[test]
fn sorting_orders_what_is_shown_numbers_as_numbers() {
    let model = Cells::of(&[&["b", "10"], &["a", "9"], &["c", "x"]]);
    let ctx = egui::Context::default();
    let mut state = TableState::default();
    state.sort = Some(Sort { column: 1, ascending: true });
    frame_ctx(&ctx, Vec::new(), |ui| refresh_for_tests(&mut state, &model, ui));
    let shown: Vec<usize> = (0..3).map(|at| state.model_row(at)).collect();
    assert_eq!(shown, [1, 0, 2], "9 before 10, text after numbers");
    assert_eq!(one_line("a\nb\r\nc"), "a⏎b⏎c");
}

#[test]
fn sorting_is_a_total_order() {
    let cells = ["-3", "0", "1.5", "10", "9", "5x", "1a", "", " ", "ab", "AB", "NaN", "inf", "-inf"];
    for a in cells {
        for b in cells {
            let (ka, kb) = (sort_key(a), sort_key(b));
            assert_eq!(ka.cmp(&kb), kb.cmp(&ka).reverse(), "antisymmetric: {a:?} {b:?}");
            for c in cells {
                let kc = sort_key(c);
                if ka <= kb && kb <= kc {
                    assert!(ka <= kc, "transitive: {a:?} {b:?} {c:?}");
                }
            }
        }
    }
    // These three made a cycle under a partial order.
    let mut mixed = ["10", "5x", "9"];
    mixed.sort_by_key(|cell| sort_key(cell));
    assert_eq!(mixed, ["9", "10", "5x"]);
}

#[test]
fn a_title_clicked_sorts_up_then_down_then_not() {
    let sort = |column, ascending| Some(Sort { column, ascending });
    assert_eq!(next_sort(None, 1), sort(1, true));
    assert_eq!(next_sort(sort(1, true), 1), sort(1, false));
    assert_eq!(next_sort(sort(1, false), 1), None);
    assert_eq!(next_sort(sort(0, false), 1), sort(1, true), "another column starts up");
}

#[test]
fn editing_offers_the_column_s_values_that_begin_with_what_is_typed() {
    let model = Cells::of(&[&["Paris"], &["paris"], &["Prague"], &["Paris"], &["Pa"]]);
    assert_eq!(suggestions(&model, 0, "pa"), ["Paris", "paris", "Pa"]);
    assert_eq!(suggestions(&model, 0, "Pa"), ["Paris", "paris"], "what is typed itself aside");
    assert!(suggestions(&model, 0, "").is_empty());
}

/// Typing one character a frame into a fresh edit, from the very frame after the key that
/// began it or after idle frames, keeps every character: only the first replaces the
/// selected text.
#[test]
fn characters_typed_a_frame_apart_into_a_fresh_edit_are_all_kept() {
    for idle in 0..4 {
        let ctx = themed(false);
        let model = Cells::of(&[&["alpha"]]);
        let mut state = TableState::default();
        state.selected = Some((0, 0));
        table_frame(&ctx, &model, &mut state, Vec::new());
        table_frame(&ctx, &model, &mut state, over_table(Key::F2));
        for _ in 0..idle {
            table_frame(&ctx, &model, &mut state, Vec::new());
        }
        table_frame(&ctx, &model, &mut state, vec![Event::Text("x".into())]);
        table_frame(&ctx, &model, &mut state, vec![Event::Text("y".into())]);
        assert_eq!(state.pending_edit(&model), Some((0, 0, "xy")), "{idle} idle frames first");
    }
}

/// An edit begun by a double click, Enter or F2 places its field in the frame it begins, so
/// the keyboard never goes to a widget that is not there: with AccessKit on (as a screen
/// reader turns it on), focus on a missing node is refused. The field holds the keyboard,
/// and what is typed next is kept.
#[test]
fn an_edit_begun_any_way_gives_the_keyboard_only_to_a_field_that_is_there() {
    type Kept = (Cells, TableState, Pos2);
    // One event a frame, a fiftieth of a second apart, so two clicks make a double click.
    let send = |harness: &mut egui_kittest::Harness<'_, Kept>, events: Vec<Event>| {
        for event in events {
            harness.input_mut().events.push(event);
            harness.step();
        }
        harness.run_steps(2);
    };
    for begin in ["double click", "Enter", "F2"] {
        let model = Cells::of(&[&["alpha", "1"], &["beta", "2"]]);
        let mut harness =
            egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 200.0)).with_step_dt(0.02).build_ui_state(
                |ui, (model, state, origin): &mut Kept| {
                    *origin = ui.max_rect().min;
                    table(ui, "table", model, state, None);
                },
                (model, TableState::default(), Pos2::ZERO),
            );
        harness.step();
        let at = cell_at(harness.state().2, 0, 64.0);
        send(&mut harness, click(at));
        let events = match begin {
            "double click" => click(at).into_iter().skip(1).collect(),
            "Enter" => vec![key(Key::Enter)],
            _ => vec![key(Key::F2)],
        };
        send(&mut harness, events);
        assert!(harness.state().1.editing(), "{begin}");
        send(&mut harness, vec![Event::Text("x".into())]);
        let (model, state, _) = harness.state();
        assert_eq!(state.pending_edit(model), Some((0, 0, "x")), "{begin}");
    }
}

/// Two tables in one `ui`, told apart by their salts, have ids of their own: egui finds no
/// clash, which it does find when both have the same salt.
#[test]
fn two_tables_in_one_ui_have_ids_of_their_own() {
    let clashes = |salts: [&str; 2]| {
        let ctx = themed(false);
        let (first, second) = (Cells::sized(5, 2), Cells::sized(5, 2));
        let (mut first_state, mut second_state) = (TableState::default(), TableState::default());
        let mut said = Vec::new();
        for _ in 0..3 {
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                table(ui, salts[0], &first, &mut first_state, None);
                table(ui, salts[1], &second, &mut second_state, None);
            });
            said = texts(&output.shapes).into_iter().filter(|text| text.contains("ID")).collect();
        }
        said
    };
    assert!(!clashes(["same", "same"]).is_empty(), "egui finds a clash");
    assert_eq!(clashes(["first", "second"]), Vec::<String>::new());
}

/// Where the table's top left is in a frame.
fn table_origin(ctx: &egui::Context) -> Pos2 {
    let mut origin = Pos2::ZERO;
    frame_ctx(ctx, Vec::new(), |ui| origin = ui.max_rect().min);
    origin
}

/// The middle of cell (`row`, `column`) in a table whose columns start `first` wide.
fn cell_at(origin: Pos2, row: usize, first: f32) -> Pos2 {
    origin + egui::vec2(TABLE_NUMBER_WIDTH + first / 2.0, ROW_HEIGHT * (row as f32 + 1.5))
}

/// Run a table frame of `model` with `events`; what it gave back and its output.
fn table_frame(
    ctx: &egui::Context,
    model: &Cells,
    state: &mut TableState,
    events: Vec<Event>,
) -> (Vec<TableAction>, egui::FullOutput) {
    let mut actions = Vec::new();
    let output = frame_ctx(ctx, events, |ui| actions = table(ui, "table", model, state, None));
    (actions, output)
}

/// `pressed` with the pointer resting on the table (it fills the screen): its keys while no
/// widget holds the keyboard.
fn over_table(pressed: Key) -> Vec<Event> {
    vec![Event::PointerMoved(screen().center()), key(pressed)]
}

#[test]
fn a_cell_clicked_is_selected_and_enter_edits_it_until_enter_keeps_it() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let model = Cells::of(&[&["alpha", "1"], &["beta", "2"]]);
        let mut state = TableState::default();
        let origin = table_origin(&ctx);
        table_frame(&ctx, &model, &mut state, Vec::new());
        for event in click(cell_at(origin, 0, 64.0)) {
            table_frame(&ctx, &model, &mut state, vec![event]);
        }
        assert_eq!(state.selected, Some((0, 0)));
        table_frame(&ctx, &model, &mut state, vec![key(Key::ArrowDown)]);
        assert_eq!(state.selected, Some((1, 0)), "the arrows move");
        table_frame(&ctx, &model, &mut state, vec![key(Key::Enter)]);
        assert!(state.editing());
        table_frame(&ctx, &model, &mut state, Vec::new());
        table_frame(&ctx, &model, &mut state, vec![Event::Text("gamma".into())]);
        let (actions, _) = table_frame(&ctx, &model, &mut state, vec![key(Key::Enter)]);
        assert_eq!(actions, [TableAction::Edit { row: 1, column: 0, text: "gamma".into() }], "dark: {dark}");
        assert!(!state.editing());
    }
}

/// Disabled, a table reads as ever but a click on a cell or a title selects or sorts nothing
/// and a double click edits nothing; under high contrast its view is edged in the look's
/// disabled colour in dashes.
#[test]
fn a_disabled_table_selects_sorts_and_edits_nothing() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let model = Cells::of(&[&["alpha", "1"], &["beta", "2"]]);
        let mut state = TableState::default();
        let origin = table_origin(&ctx);
        let frame = |state: &mut TableState, events: Vec<Event>| {
            frame_ctx(&ctx, events, |ui| {
                crate::layout::enabled(ui, false, |ui| table(ui, "table", &model, state, None));
            })
        };
        let output = frame(&mut state, Vec::new());
        let title = origin + egui::vec2(TABLE_NUMBER_WIDTH + 20.0, ROW_HEIGHT / 2.0);
        for at in [cell_at(origin, 0, 64.0), title] {
            for event in click(at).into_iter().chain(click(at)) {
                frame(&mut state, vec![event]);
            }
        }
        assert_eq!((state.selected, state.sort, state.editing()), (None, None, false), "{}", theme.label());
        assert!(texts(&output.shapes).iter().any(|text| text == "alpha"), "{}: it reads", theme.label());
        let style = theme.palette().disabled_style();
        let dashes = crate::testing::shapes(&output.shapes)
            .into_iter()
            .filter(|shape| {
                matches!(shape, egui::Shape::LineSegment { stroke, .. }
                    if style.is_some_and(|style| stroke.color == style.border))
            })
            .count();
        assert_eq!(dashes > 8, style.is_some(), "{}: {dashes} dashes", theme.label());
    }
}

#[test]
fn escape_drops_an_edit_and_a_table_that_cannot_be_edited_is_not() {
    let ctx = themed(false);
    let mut model = Cells::of(&[&["alpha"]]);
    let mut state = TableState::default();
    state.selected = Some((0, 0));
    table_frame(&ctx, &model, &mut state, Vec::new());
    table_frame(&ctx, &model, &mut state, over_table(Key::F2));
    table_frame(&ctx, &model, &mut state, Vec::new());
    table_frame(&ctx, &model, &mut state, vec![Event::Text("beta".into())]);
    assert_eq!(state.pending_edit(&model), Some((0, 0, "beta")));
    let (actions, _) = table_frame(&ctx, &model, &mut state, vec![key(Key::Escape)]);
    assert!(actions.is_empty() && !state.editing());
    model.editable = false;
    table_frame(&ctx, &model, &mut state, over_table(Key::Enter));
    assert!(!state.editing(), "disabled: no edit begins");
}

#[test]
fn rows_are_a_row_high_and_marked_in_the_theme_s_colours() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let model = Cells::of(&[&["a"], &["b"], &["c"]]);
        let mut state = TableState::default();
        let origin = table_origin(&ctx);
        let (_, output) = table_frame(&ctx, &model, &mut state, Vec::new());
        let added =
            fills(&output.shapes).into_iter().find(|(_, fill)| *fill == palette.success_soft).expect("added row");
        assert_eq!(added.0.height(), ROW_HEIGHT);
        assert_eq!(added.0.top(), origin.y + 2.0 * ROW_HEIGHT, "under the header and the first row");
        let header = fills(&output.shapes).into_iter().find(|(_, fill)| *fill == palette.surface).expect("header");
        assert_eq!(header.0.height(), ROW_HEIGHT);
        assert!(texts(&output.shapes).iter().any(|text| text == "c0"));
    }
}

#[test]
fn a_long_list_lays_out_only_the_rows_in_view() {
    let ctx = themed(false);
    let mut drawn = Vec::new();
    let mut range = 0..0;
    frame_ctx(&ctx, Vec::new(), |ui| {
        let area = egui::ScrollArea::vertical().max_height(10.0 * ROW_HEIGHT);
        range = virtual_rows(ui, area, ROW_HEIGHT, 100_000, |ui, index| {
            drawn.push(index);
            list_row(ui, ROW_HEIGHT, Sense::click(), false, true);
        });
    });
    assert_eq!(range.start, 0);
    assert!(range.end < 20, "{range:?}");
    assert_eq!(drawn, range.clone().collect::<Vec<_>>());
}

#[test]
fn a_list_row_is_lit_with_the_keyboard_and_muted_without() {
    for theme in crate::look::Theme::ALL {
        let (dark, palette) = (theme.dark, theme.palette());
        let ctx = crate::testing::in_theme(theme);
        for (focused, fill) in [(true, palette.accent_soft), (false, palette.muted)] {
            let mut rect = Rect::NOTHING;
            let output =
                frame_ctx(&ctx, Vec::new(), |ui| rect = list_row(ui, ROW_HEIGHT, Sense::click(), true, focused).rect);
            assert_eq!(rect.height(), ROW_HEIGHT);
            assert!(
                fills(&output.shapes).iter().any(|(at, painted)| *at == rect && *painted == fill),
                "dark {dark} focused {focused}"
            );
        }
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            list_row(ui, ROW_HEIGHT, Sense::click(), false, true);
        });
        assert!(fills(&output.shapes).is_empty(), "nothing behind a row at rest");
    }
}

/// One frame of a quick pick over the screen with rows `rows` (`None` a note); its answer.
fn quick_frame(ctx: &egui::Context, pick: &mut QuickPick, rows: &[Option<&str>], events: Vec<Event>) -> QuickAnswer {
    let mut answer = QuickAnswer::Open;
    let count = rows.iter().flatten().count();
    frame_ctx(ctx, events, |ui| {
        let popup = QuickPopup { id: egui::Id::new("quick"), area: screen(), hint: "Search" };
        answer = pick.show(ui, popup, count, |ui, selected, moved| {
            pick_rows(ui, rows, selected, moved, "Nothing", |ui, row, lit| {
                row.map(|text| crate::nav::quick_row(ui, None, text, None, None, lit))
            })
        });
    });
    answer
}

#[test]
fn quick_pick_chooses_with_the_arrows_and_enter_and_closes_with_escape() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let rows = [Some("one"), None, Some("two"), Some("three")];
        let mut pick = QuickPick::with_text("");
        assert_eq!(quick_frame(&ctx, &mut pick, &rows, Vec::new()), QuickAnswer::Open);
        quick_frame(&ctx, &mut pick, &rows, vec![key(Key::ArrowDown)]);
        assert_eq!(pick.selected, 1, "the note is passed over");
        assert_eq!(quick_frame(&ctx, &mut pick, &rows, vec![key(Key::Enter)]), QuickAnswer::Chosen(1));
        assert_eq!(quick_frame(&ctx, &mut pick, &rows, vec![key(Key::Escape)]), QuickAnswer::Closed);
        let mut empty = QuickPick::with_text("zzz");
        assert_eq!(quick_frame(&ctx, &mut empty, &[], vec![key(Key::Enter)]), QuickAnswer::Open, "nothing to take");
    }
}

/// Under a modal the quick pick answers no key, though its field keeps the focus: ↓ chooses
/// nothing, Enter takes nothing and Esc is left to the modal. With the modal gone, they work.
#[test]
fn quick_pick_under_a_modal_answers_no_key() {
    let ctx = themed(false);
    let rows = [Some("one"), Some("two")];
    let mut pick = QuickPick::with_text("");
    let frame = |pick: &mut QuickPick, events: Vec<Event>, modal: bool| {
        let mut answer = QuickAnswer::Open;
        let mut escape = false;
        frame_ctx(&ctx, events, |ui| {
            let popup = QuickPopup { id: egui::Id::new("quick"), area: screen(), hint: "Search" };
            answer = pick.show(ui, popup, 2, |ui, selected, moved| {
                pick_rows(ui, &rows, selected, moved, "Nothing", |ui, row, lit| {
                    row.map(|text| crate::nav::quick_row(ui, None, text, None, None, lit))
                })
            });
            if modal {
                egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
                escape = ui.input(|input| input.key_pressed(Key::Escape));
            }
        });
        (answer, escape)
    };
    frame(&mut pick, Vec::new(), false);
    frame(&mut pick, Vec::new(), true);
    frame(&mut pick, Vec::new(), true);
    for pressed in [Key::ArrowDown, Key::Enter] {
        assert_eq!(frame(&mut pick, vec![key(pressed)], true).0, QuickAnswer::Open, "{pressed:?}");
        assert_eq!(pick.selected, 0, "{pressed:?}");
    }
    assert_eq!(frame(&mut pick, vec![key(Key::Escape)], true), (QuickAnswer::Open, true), "Esc is the modal's");
    frame(&mut pick, Vec::new(), false);
    frame(&mut pick, vec![key(Key::ArrowDown)], false);
    assert_eq!(pick.selected, 1, "the modal gone, ↓ chooses");
    assert_eq!(frame(&mut pick, vec![key(Key::Escape)], false).0, QuickAnswer::Closed);
}

#[test]
fn quick_pick_takes_a_row_clicked_and_closes_on_a_click_elsewhere() {
    let ctx = themed(false);
    let rows = [Some("one"), Some("two")];
    let mut pick = QuickPick::with_text("");
    quick_frame(&ctx, &mut pick, &rows, Vec::new());
    let area = ctx.memory(|memory| memory.area_rect(egui::Id::new("quick"))).expect("the box");
    // The second row: under the field, the list's rows a row high.
    let row = egui::pos2(area.center().x, area.bottom() - crate::look::POPUP_MARGIN.bottom as f32 - ROW_HEIGHT / 2.0);
    let mut answers = Vec::new();
    for event in click(row) {
        answers.push(quick_frame(&ctx, &mut pick, &rows, vec![event]));
    }
    assert!(answers.contains(&QuickAnswer::Chosen(1)), "{answers:?}");
    let outside = egui::pos2(area.center().x, area.bottom() + 100.0);
    let mut answers = Vec::new();
    for event in click(outside) {
        answers.push(quick_frame(&ctx, &mut pick, &rows, vec![event]));
    }
    assert!(answers.contains(&QuickAnswer::Closed), "{answers:?}");
    let _ = Modifiers::NONE;
}

/// The box's height comes from its rows and the look's cap, not from the size the box had
/// before: filtered down to one row and back, or closed and opened again, it is as tall as
/// when first opened, and its last row is inside it and can be taken.
#[test]
fn quick_pick_box_grows_back_with_its_rows_and_after_reopening() {
    let ctx = themed(false);
    let seven = ["one", "two", "three", "four", "five", "six", "seven"].map(Some);
    let height = |ctx: &egui::Context| ctx.memory(|memory| memory.area_rect(egui::Id::new("quick"))).expect("the box");
    let mut pick = QuickPick::with_text("");
    quick_frame(&ctx, &mut pick, &seven, Vec::new());
    let opened = height(&ctx);
    quick_frame(&ctx, &mut pick, &seven[..1], Vec::new());
    assert!(height(&ctx).height() < opened.height(), "one row: the box shrinks");
    quick_frame(&ctx, &mut pick, &seven, Vec::new());
    assert_eq!(height(&ctx), opened, "the rows back: as tall as when opened");
    quick_frame(&ctx, &mut pick, &seven[..1], Vec::new());
    frame_ctx(&ctx, Vec::new(), |_| {});
    let mut pick = QuickPick::with_text("");
    quick_frame(&ctx, &mut pick, &seven, Vec::new());
    assert_eq!(height(&ctx), opened, "opened again after closing small: as tall as at first");
    let last =
        egui::pos2(opened.center().x, opened.bottom() - crate::look::POPUP_MARGIN.bottom as f32 - ROW_HEIGHT / 2.0);
    let mut answers = Vec::new();
    for event in click(last) {
        answers.push(quick_frame(&ctx, &mut pick, &seven, vec![event]));
    }
    assert!(answers.contains(&QuickAnswer::Chosen(6)), "the last row is inside the box: {answers:?}");
}

/// Under high contrast an added row's number says `+`, so it shows by more than its fill; in
/// the other looks the number stands alone.
#[test]
fn an_added_row_is_signed_under_high_contrast() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let model = Cells::of(&[&["a"], &["b"]]);
        let mut state = TableState::default();
        table_frame(&ctx, &model, &mut state, Vec::new());
        let (_, output) = table_frame(&ctx, &model, &mut state, Vec::new());
        let said = texts(&output.shapes);
        let signed = said.iter().any(|text| text == "+ 2");
        assert_eq!(signed, theme.palette().is_high_contrast(), "{said:?}");
    }
}

#[test]
fn a_selection_past_a_shrunk_model_is_held_within_it() {
    for pressed in [Key::Enter, Key::F2, Key::ArrowUp, Key::ArrowDown, Key::ArrowRight] {
        let ctx = themed(false);
        let mut model = Cells::sized(30, 3);
        let mut state = TableState::default();
        table_frame(&ctx, &model, &mut state, Vec::new());
        state.selected = Some((9, 2));
        state.sort = Some(Sort { column: 2, ascending: true });
        // A new answer of three rows and two columns.
        model.shrink(3, 2);
        table_frame(&ctx, &model, &mut state, over_table(pressed));
        let selected = state.selected.unwrap_or((usize::MAX, usize::MAX));
        assert!(selected.0 < 3 && selected.1 < 2, "{pressed:?}: {selected:?}");
        assert_eq!(state.sort, None, "sorted by a column gone");
        table_frame(&ctx, &model, &mut state, Vec::new());
        table_frame(&ctx, &model, &mut state, vec![Event::Text("X".into())]);
        let (actions, _) = table_frame(&ctx, &model, &mut state, vec![key(Key::Enter)]);
        for TableAction::Edit { row, column, .. } in &actions {
            assert!(*row < 3 && *column < 2, "{pressed:?}: {actions:?}");
        }
        assert_eq!(model.asked_past.get(), 0, "{pressed:?}: cells asked for past the model");
    }
    // Nothing left: nothing selected.
    let ctx = themed(false);
    let mut model = Cells::sized(5, 2);
    let mut state = TableState::default();
    state.selected = Some((4, 1));
    model.shrink(0, 2);
    table_frame(&ctx, &model, &mut state, over_table(Key::Enter));
    assert_eq!((state.selected, state.editing()), (None, false));
}

#[test]
fn an_edit_going_on_is_given_up_when_the_model_changes() {
    let ctx = themed(false);
    let mut model = Cells::sized(10, 2);
    let mut state = TableState::default();
    state.selected = Some((8, 1));
    table_frame(&ctx, &model, &mut state, Vec::new());
    table_frame(&ctx, &model, &mut state, over_table(Key::F2));
    table_frame(&ctx, &model, &mut state, Vec::new());
    table_frame(&ctx, &model, &mut state, vec![Event::Text("draft".into())]);
    assert_eq!(state.pending_edit(&model), Some((8, 1, "draft")));
    // The program changed the model under the edit: row 8 is gone.
    model.shrink(4, 2);
    let (actions, _) = table_frame(&ctx, &model, &mut state, vec![key(Key::Enter)]);
    assert!(actions.is_empty() && !state.editing(), "{actions:?}");
    assert_eq!(state.pending_edit(&model), None);
    assert_eq!(model.asked_past.get(), 0);
}
