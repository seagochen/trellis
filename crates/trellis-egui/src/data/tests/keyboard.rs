//! The table's keys are its own only while it holds the keyboard: of two tables only the one
//! holding focus follows the arrows, none behind a modal answers any key, and an edit's
//! Escape is taken by the edit, not the dialog around it.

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
            columns[0].push_id("left", |ui| table_ui(ui, models.0, states.0, None));
            columns[1].push_id("right", |ui| table_ui(ui, models.1, states.1, None));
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
            table_ui(ui, &model, state, None);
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
                    table_ui(ui, &model, state, None)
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
