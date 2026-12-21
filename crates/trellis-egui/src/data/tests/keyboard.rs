//! The table's keys are its own only while it holds the keyboard: of two tables only the one
//! holding focus follows the arrows, none behind a modal answers any key, and an edit's
//! Escape is taken by the edit, not the dialog around it; the keys over the values an edit
//! offers stay where they are under a modal or while a popup is open.

use egui::Id;

use super::*;
use crate::dialog::Dialog;

/// The middle of cell (0, 0) of a table whose top left is `origin`.
fn first_cell(origin: Pos2) -> Pos2 {
    origin + egui::vec2(TABLE_NUMBER_WIDTH + SPACE, ROW_HEIGHT * 1.5)
}

/// Room into the first column.
const SPACE: f32 = 10.0;

/// Two tables side by side, each over its own model and state and under an id of its own;
/// their top lefts.
fn two_tables(
    ctx: &egui::Context,
    events: Vec<Event>,
    models: (&Cells, &Cells),
    states: (&mut TableState, &mut TableState),
) -> (Pos2, Pos2) {
    let mut origins = (Pos2::ZERO, Pos2::ZERO);
    frame_ctx(ctx, events, |ui| {
        ui.columns(2, |columns| {
            origins = (columns[0].max_rect().min, columns[1].max_rect().min);
            table(&mut columns[0], "left", models.0, states.0, None);
            table(&mut columns[1], "right", models.1, states.1, None);
        });
    });
    origins
}

#[test]
fn of_two_tables_only_the_one_holding_focus_follows_the_arrows() {
    let ctx = themed(false);
    let (left, right) = (Cells::sized(10, 2), Cells::sized(10, 2));
    let (mut on_left, mut on_right) = (TableState::default(), TableState::default());
    on_right.selected = Some((0, 0));
    let frame = |events, l: &mut TableState, r: &mut TableState| two_tables(&ctx, events, (&left, &right), (l, r));
    let (origin, other) = frame(Vec::new(), &mut on_left, &mut on_right);
    for event in click(first_cell(origin)) {
        frame(vec![event], &mut on_left, &mut on_right);
    }
    assert_eq!(on_left.selected, Some((0, 0)));
    frame(vec![key(Key::ArrowDown)], &mut on_left, &mut on_right);
    assert_eq!((on_left.selected, on_right.selected), (Some((1, 0)), Some((0, 0))), "the left one holds focus");
    // The pointer resting on the right one does not take the keys from the left one.
    frame(vec![Event::PointerMoved(first_cell(other))], &mut on_left, &mut on_right);
    frame(vec![key(Key::ArrowDown)], &mut on_left, &mut on_right);
    assert_eq!((on_left.selected, on_right.selected), (Some((2, 0)), Some((0, 0))));
}

#[test]
fn a_table_behind_a_modal_answers_no_key() {
    let ctx = themed(false);
    let model = Cells::sized(10, 2);
    let mut state = TableState::default();
    let origin = table_origin(&ctx);
    table_frame(&ctx, &model, &mut state, Vec::new());
    for event in click(first_cell(origin)) {
        table_frame(&ctx, &model, &mut state, vec![event]);
    }
    table_frame(&ctx, &model, &mut state, vec![key(Key::ArrowDown)]);
    assert_eq!(state.selected, Some((1, 0)), "holding focus, it follows the arrows");
    let behind = |events: Vec<Event>, state: &mut TableState| {
        frame_ctx(&ctx, events, |ui| {
            table(ui, "table", &model, state, None);
            Dialog::new(Id::new("over"), "Over").show(ui.ctx(), |dialog| dialog.body(|ui| ui.label("x")));
        });
    };
    behind(Vec::new(), &mut state);
    behind(Vec::new(), &mut state);
    for pressed in [Key::ArrowDown, Key::ArrowUp, Key::ArrowRight, Key::Enter, Key::F2] {
        behind(vec![key(pressed)], &mut state);
        assert_eq!((state.selected, state.editing()), (Some((1, 0)), false), "{pressed:?} under the modal");
    }
}

#[test]
fn escape_in_an_edit_inside_a_dialog_drops_the_edit_and_keeps_the_dialog() {
    let ctx = themed(false);
    let model = Cells::of(&[&["alpha"], &["beta"]]);
    let mut state = TableState::default();
    let mut origin = Pos2::ZERO;
    let run = |events: Vec<Event>, state: &mut TableState, origin: &mut Pos2| {
        let mut cancelled = false;
        frame_ctx(&ctx, events, |ui| {
            let shown = Dialog::new(Id::new("dialog"), "Table").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    ui.set_min_size(egui::vec2(400.0, 200.0));
                    *origin = ui.max_rect().min;
                    table(ui, "table", &model, state, None)
                })
            });
            cancelled = shown.cancelled;
        });
        cancelled
    };
    for _ in 0..3 {
        run(Vec::new(), &mut state, &mut origin);
    }
    for event in click(first_cell(origin)) {
        run(vec![event], &mut state, &mut origin);
    }
    assert_eq!(state.selected, Some((0, 0)));
    assert!(!run(vec![key(Key::F2)], &mut state, &mut origin));
    run(Vec::new(), &mut state, &mut origin);
    run(vec![Event::Text("b".into())], &mut state, &mut origin);
    assert!(state.editing(), "editing in the dialog");
    let cancelled = run(vec![key(Key::Escape)], &mut state, &mut origin);
    assert!(!state.editing(), "Escape dropped the edit");
    assert!(!cancelled, "and left the dialog open");
    run(Vec::new(), &mut state, &mut origin);
    assert!(run(vec![key(Key::Escape)], &mut state, &mut origin), "the next Escape is the dialog's");
}

/// What is over a table being edited in [`edit_under`]: nothing, a modal or an open popup.
#[derive(Clone, Copy, Debug)]
enum Over {
    Nothing,
    Modal,
    Popup,
}

/// A frame of a table being edited with `events`, `over` drawn over it: what it gave back,
/// and which of ↓, ↑ and Tab were still there after it.
fn edit_under(
    ctx: &egui::Context,
    model: &Cells,
    state: &mut TableState,
    over: Over,
    events: Vec<Event>,
) -> (Vec<TableAction>, [bool; 3]) {
    let mut actions = Vec::new();
    let mut left = [false; 3];
    frame_ctx(ctx, events, |ui| {
        if let Over::Popup = over {
            egui::Popup::open_id(ui.ctx(), Id::new("a-popup"));
        }
        actions = table(ui, "table", model, state, None);
        left = [Key::ArrowDown, Key::ArrowUp, Key::Tab].map(|key| ui.input(|input| input.key_pressed(key)));
        if let Over::Modal = over {
            egui::Modal::new(Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
        }
    });
    (actions, left)
}

/// A table over `model` whose last cell is being edited, "P" typed into it.
fn editing_p(ctx: &egui::Context, model: &Cells) -> TableState {
    let mut state = TableState::default();
    state.selected = Some((2, 0));
    table_frame(ctx, model, &mut state, Vec::new());
    table_frame(ctx, model, &mut state, over_table(Key::F2));
    table_frame(ctx, model, &mut state, Vec::new());
    table_frame(ctx, model, &mut state, vec![Event::Text("P".into())]);
    state
}

/// An edit offering values takes ↓, ↑ and Tab over them only while keys reach the table:
/// under a modal or while a popup is open they are left where they are, and Tab chooses
/// no value.
#[test]
fn an_edit_under_a_modal_or_a_popup_leaves_the_offered_keys() {
    for over in [Over::Modal, Over::Popup] {
        let ctx = themed(false);
        let model = Cells::of(&[&["Paris"], &["Pau"], &["x"]]);
        let mut state = editing_p(&ctx, &model);
        assert_eq!(state.pending_edit(&model), Some((2, 0, "P")));
        for _ in 0..2 {
            edit_under(&ctx, &model, &mut state, over, Vec::new());
        }
        for (at, pressed) in [Key::ArrowDown, Key::ArrowUp].into_iter().enumerate() {
            let (actions, left) = edit_under(&ctx, &model, &mut state, over, vec![key(pressed)]);
            assert!(left[at], "{over:?}: {pressed:?} left");
            assert!(actions.is_empty(), "{over:?}: {pressed:?} chose {actions:?}");
            assert_eq!(state.pending_edit(&model), Some((2, 0, "P")), "{over:?}: {pressed:?}");
        }
        // Tab left alone may still move the focus on, which ends the edit as typed.
        let (actions, left) = edit_under(&ctx, &model, &mut state, over, vec![key(Key::Tab)]);
        assert!(left[2], "{over:?}: Tab left");
        let offered = |action: &TableAction| matches!(action, TableAction::Edit { text, .. } if text != "P");
        assert!(!actions.iter().any(offered), "{over:?}: Tab chose {actions:?}");
    }
    // With nothing over it, Tab takes the first value offered.
    let ctx = themed(false);
    let model = Cells::of(&[&["Paris"], &["Pau"], &["x"]]);
    let mut state = editing_p(&ctx, &model);
    let (actions, left) = edit_under(&ctx, &model, &mut state, Over::Nothing, vec![key(Key::Tab)]);
    assert!(!left[2], "Tab taken");
    assert_eq!(actions, [TableAction::Edit { row: 2, column: 0, text: "Paris".into() }]);
}
