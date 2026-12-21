//! A quick pick placed by a target or at a point and ending in a create row: the box stays
//! inside the window near every edge and in a narrow one, the create row is the last stop of
//! the arrows and is taken alike by Enter and a click, and it is never a row's index. It may
//! stay open when clicked beside, hold its list to a few rows, offer its text selected and
//! draw the program's part under its rows.

use super::*;
use crate::look::{POPUP_MARGIN, QUICK_MIN_WIDTH, SPACE_S, Theme};

use super::super::quick::QuickPlacement;

/// The id of the box in these tests.
fn id() -> egui::Id {
    egui::Id::new("picking")
}

/// One frame over a window `window` with `events`; `add` draws it.
fn frame_in(ctx: &egui::Context, window: Rect, events: Vec<Event>, add: impl FnMut(&mut egui::Ui)) {
    let input = egui::RawInput { screen_rect: Some(window), events, ..Default::default() };
    ctx.run_ui(input, add).textures_delta.clear();
}

/// One frame of `pick` over the screen with the rows `rows`, shown with `options`; its answer.
fn picked(
    ctx: &egui::Context,
    pick: &mut QuickPick,
    rows: &[&str],
    options: QuickPickOptions<'_>,
    events: Vec<Event>,
) -> QuickPicked {
    picked_in(ctx, screen(), pick, rows, options, events)
}

/// [`picked`] in a window `window`.
fn picked_in(
    ctx: &egui::Context,
    window: Rect,
    pick: &mut QuickPick,
    rows: &[&str],
    options: QuickPickOptions<'_>,
    events: Vec<Event>,
) -> QuickPicked {
    let mut answer = QuickPicked::Open;
    frame_in(ctx, window, events, |ui| {
        let popup = QuickPopup { id: id(), area: window, hint: "Class" };
        answer = pick.show_with(
            ui,
            popup,
            options,
            rows.len(),
            |ui, selected, moved| {
                pick_rows(ui, rows, selected, moved, "", |ui, row, lit| {
                    Some(crate::nav::quick_row(ui, None, row, None, None, lit))
                })
            },
            |_, _| {},
        );
    });
    answer
}

/// The box's place on screen after the last frame.
fn shown(ctx: &egui::Context) -> Rect {
    ctx.memory(|memory| memory.area_rect(id())).expect("the box")
}

/// Options with a create row saying `Create`, below `anchor` when given.
fn creating(anchor: Option<Rect>) -> QuickPickOptions<'static> {
    let placement = anchor.map_or(QuickPlacement::Top, QuickPlacement::Below);
    QuickPickOptions { placement, create: Some("Create"), ..Default::default() }
}

/// A program's quick pick as written before `show_with`: the popup a struct literal, the
/// answer matched arm by arm. Both still compile and answer as they did.
#[test]
fn a_quick_pick_written_for_show_still_compiles_and_answers() {
    let ctx = themed(false);
    let mut pick = QuickPick::with_text("");
    let rows = ["one", "two"];
    let mut said = Vec::new();
    for events in [Vec::new(), vec![key(Key::ArrowDown)], vec![key(Key::Enter)]] {
        frame_ctx(&ctx, events, |ui| {
            let popup = QuickPopup { id: id(), area: screen(), hint: "Search" };
            let answer = pick.show(ui, popup, rows.len(), |ui, selected, moved| {
                pick_rows(ui, &rows, selected, moved, "Nothing", |ui, row, lit| {
                    Some(crate::nav::quick_row(ui, None, row, None, None, lit))
                })
            });
            said.push(match answer {
                QuickAnswer::Open => "open".to_string(),
                QuickAnswer::Closed => "closed".to_string(),
                QuickAnswer::Chosen(at) => format!("chosen {at}"),
            });
        });
    }
    assert_eq!(said, ["open", "open", "chosen 1"]);
    let at = shown(&ctx);
    assert!((at.center().x - screen().center().x).abs() < 1.0, "over the top middle: {at:?}");
    assert!((at.top() - (screen().top() + SPACE_S)).abs() < 1.0, "{at:?}");
}

/// The default options are `show`'s box: centred over the area, no create row.
#[test]
fn the_default_options_are_the_centred_box() {
    let ctx = themed(false);
    let mut pick = QuickPick::with_text("");
    for _ in 0..2 {
        picked(&ctx, &mut pick, &["one"], QuickPickOptions::default(), Vec::new());
    }
    let at = shown(&ctx);
    assert!((at.center().x - screen().center().x).abs() < 1.0, "{at:?}");
    let mut empty = QuickPick::with_text("zzz");
    let answer = picked(&ctx, &mut empty, &[], QuickPickOptions::default(), vec![key(Key::Enter)]);
    assert_eq!(answer, QuickPicked::Open, "no rows and no create row: nothing to take");
}

/// The arrows go round the rows and then the create row, the last stop; Enter on it creates.
#[test]
fn the_create_row_is_the_last_stop_of_the_arrows() {
    for theme in Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let rows = ["cat", "car"];
        let mut pick = QuickPick::with_text("ca");
        let options = creating(None);
        assert_eq!(picked(&ctx, &mut pick, &rows, options, Vec::new()), QuickPicked::Open);
        picked(&ctx, &mut pick, &rows, options, vec![key(Key::ArrowUp)]);
        assert_eq!(pick.selected, 2, "↑ from the first row: round to the create row");
        picked(&ctx, &mut pick, &rows, options, vec![key(Key::ArrowDown)]);
        assert_eq!(pick.selected, 0, "↓ from the create row: round to the first row");
        picked(&ctx, &mut pick, &rows, options, vec![key(Key::ArrowDown)]);
        picked(&ctx, &mut pick, &rows, options, vec![key(Key::ArrowDown)]);
        assert_eq!(picked(&ctx, &mut pick, &rows, options, vec![key(Key::Enter)]), QuickPicked::Create, "{theme:?}");
        pick.selected = 1;
        assert_eq!(picked(&ctx, &mut pick, &rows, options, vec![key(Key::Enter)]), QuickPicked::Chosen(1));
    }
}

/// With nothing typed every row is offered and the first is chosen; with nothing matching the
/// create row is the one chosen, and the arrows stay on it.
#[test]
fn an_empty_query_chooses_the_first_row_and_no_match_the_create_row() {
    let ctx = themed(true);
    let mut pick = QuickPick::with_text("");
    let rows = ["cat", "dog"];
    assert_eq!(picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::Enter)]), QuickPicked::Chosen(0));
    let mut pick = QuickPick::with_text("zebra");
    for pressed in [Key::ArrowDown, Key::ArrowUp] {
        picked(&ctx, &mut pick, &[], creating(None), vec![key(pressed)]);
        assert_eq!(pick.selected, 0, "{pressed:?}");
    }
    assert_eq!(picked(&ctx, &mut pick, &[], creating(None), vec![key(Key::Enter)]), QuickPicked::Create);
}

/// Without a create row (the program offers none: an empty name, or one it has) Enter takes
/// nothing when no row matches, and the arrows go round the rows only.
#[test]
fn without_a_create_row_nothing_is_created() {
    let ctx = themed(false);
    let none = QuickPickOptions::default();
    let mut pick = QuickPick::with_text("cat");
    let rows = ["cat"];
    picked(&ctx, &mut pick, &rows, none, vec![key(Key::ArrowDown)]);
    assert_eq!(pick.selected, 0, "one row: round to itself");
    assert_eq!(picked(&ctx, &mut pick, &rows, none, vec![key(Key::Enter)]), QuickPicked::Chosen(0));
    let mut pick = QuickPick::with_text("");
    assert_eq!(picked(&ctx, &mut pick, &[], none, vec![key(Key::Enter)]), QuickPicked::Open);
}

/// Rows of the same name are told apart by their index, never taken for the create row; and
/// typing (the filter changed) chooses the first row again.
#[test]
fn rows_of_one_name_keep_their_index_and_typing_chooses_the_first_again() {
    let ctx = themed(false);
    let rows = ["cat", "cat", "cat"];
    let mut pick = QuickPick::with_text("cat");
    // Two frames: the field holds the keyboard before the arrows come.
    for _ in 0..2 {
        picked(&ctx, &mut pick, &rows, creating(None), Vec::new());
    }
    for _ in 0..2 {
        picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::ArrowDown)]);
    }
    assert_eq!(picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::Enter)]), QuickPicked::Chosen(2));
    picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::ArrowDown)]);
    assert_eq!(pick.selected, 3, "the create row");
    picked(&ctx, &mut pick, &rows[..1], creating(None), vec![Event::Text("s".into())]);
    assert_eq!(pick.text, "cats");
    assert_eq!(pick.selected, 0, "typing chooses the first row again");
    let fewer = &rows[..1];
    let mut pick = QuickPick { selected: 3, ..QuickPick::with_text("cat") };
    picked(&ctx, &mut pick, fewer, creating(None), Vec::new());
    assert_eq!(pick.selected, 1, "fewer rows: held within them and the create row");
}

/// A click on the create row and Enter on it give the same answer; so do a click on a row and
/// Enter on it.
#[test]
fn a_click_and_enter_agree() {
    let ctx = themed(false);
    let rows = ["cat", "car"];
    let mut pick = QuickPick::with_text("ca");
    for _ in 0..2 {
        picked(&ctx, &mut pick, &rows, creating(None), Vec::new());
    }
    let at = shown(&ctx);
    let bottom = at.bottom() - POPUP_MARGIN.bottom as f32;
    let row = |from_bottom: f32| egui::pos2(at.center().x, bottom - ROW_HEIGHT * (from_bottom + 0.5));
    let mut clicked = Vec::new();
    for event in click(row(0.0)) {
        clicked.push(picked(&ctx, &mut pick, &rows, creating(None), vec![event]));
    }
    assert!(clicked.contains(&QuickPicked::Create), "{clicked:?}");
    assert!(!clicked.iter().any(|it| matches!(it, QuickPicked::Chosen(_))), "{clicked:?}");
    pick.selected = 2;
    assert_eq!(picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::Enter)]), QuickPicked::Create);
    let mut clicked = Vec::new();
    for event in click(row(1.0)) {
        clicked.push(picked(&ctx, &mut pick, &rows, creating(None), vec![event]));
    }
    assert!(clicked.contains(&QuickPicked::Chosen(1)), "{clicked:?}");
    pick.selected = 1;
    assert_eq!(picked(&ctx, &mut pick, &rows, creating(None), vec![key(Key::Enter)]), QuickPicked::Chosen(1));
}

/// Esc and a click elsewhere close the box, the create row offered or not.
#[test]
fn escape_and_a_click_elsewhere_close_it() {
    let ctx = themed(false);
    let anchor = Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(120.0, 24.0));
    let mut pick = QuickPick::with_text("new");
    picked(&ctx, &mut pick, &[], creating(Some(anchor)), Vec::new());
    assert_eq!(picked(&ctx, &mut pick, &[], creating(Some(anchor)), vec![key(Key::Escape)]), QuickPicked::Closed);
    let mut answers = Vec::new();
    for event in click(egui::pos2(900.0, 650.0)) {
        answers.push(picked(&ctx, &mut pick, &[], creating(Some(anchor)), vec![event]));
    }
    assert!(answers.contains(&QuickPicked::Closed), "{answers:?}");
    assert!(!answers.contains(&QuickPicked::Create), "{answers:?}");
}

/// Under a modal the box answers no key: Enter creates nothing, ↓ moves nothing, Esc is
/// the modal's.
#[test]
fn under_a_modal_no_key_reaches_it() {
    let ctx = themed(false);
    let mut pick = QuickPick::with_text("new");
    let rows = ["newt"];
    let frame = |pick: &mut QuickPick, events: Vec<Event>| {
        let mut answer = QuickPicked::Open;
        frame_ctx(&ctx, events, |ui| {
            let popup = QuickPopup { id: id(), area: screen(), hint: "Class" };
            answer = pick.show_with(
                ui,
                popup,
                creating(None),
                rows.len(),
                |ui, selected, moved| {
                    pick_rows(ui, &rows, selected, moved, "", |ui, row, lit| {
                        Some(crate::nav::quick_row(ui, None, row, None, None, lit))
                    })
                },
                |_, _| {},
            );
            egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| ui.label("Over"));
        });
        answer
    };
    for _ in 0..3 {
        frame(&mut pick, Vec::new());
    }
    for pressed in [Key::ArrowDown, Key::Enter, Key::Escape] {
        assert_eq!(frame(&mut pick, vec![key(pressed)]), QuickPicked::Open, "{pressed:?}");
        assert_eq!(pick.selected, 0, "{pressed:?}");
    }
}

/// By a target the box opens below it, its left edge at the target's, and stays inside the
/// window near each edge: above a target near the bottom, moved left of one near the right.
#[test]
fn an_anchored_box_stays_inside_the_window_near_every_edge() {
    let window = screen();
    let target = egui::vec2(80.0, 24.0);
    let cases = [
        ("top left", egui::pos2(0.0, 0.0)),
        ("top right", egui::pos2(window.right() - target.x, 0.0)),
        ("bottom left", egui::pos2(0.0, window.bottom() - target.y)),
        ("bottom right", egui::pos2(window.right() - target.x, window.bottom() - target.y)),
        ("middle", egui::pos2(400.0, 200.0)),
    ];
    for (name, at) in cases {
        let ctx = themed(false);
        let anchor = Rect::from_min_size(at, target);
        let mut pick = QuickPick::with_text("");
        let rows = ["one", "two", "three"];
        for _ in 0..3 {
            picked_in(&ctx, window, &mut pick, &rows, creating(Some(anchor)), Vec::new());
        }
        let shown = shown(&ctx);
        assert!(window.contains_rect(shown), "{name}: {shown:?}");
        assert!(!shown.intersects(anchor.shrink(1.0)), "{name}: the target stays in sight: {shown:?}");
        assert!((shown.width() - QUICK_MIN_WIDTH - POPUP_MARGIN.sum().x).abs() < 4.0, "{name}: {shown:?}");
        if at.y < window.center().y {
            assert!(shown.top() >= anchor.bottom(), "{name}: below the target");
        } else {
            assert!(shown.bottom() <= anchor.top(), "{name}: above the target");
        }
        if at.x < window.center().x {
            assert!((shown.left() - anchor.left().max(SPACE_S)).abs() < 1.0, "{name}: at the target's left");
        }
    }
}

/// In a window narrower and lower than the box would be, it narrows and its list shortens to
/// stay inside, and its create row can still be taken.
#[test]
fn an_anchored_box_fits_a_narrow_window() {
    let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 260.0));
    let ctx = themed(false);
    let anchor = Rect::from_min_size(egui::pos2(150.0, 20.0), egui::vec2(40.0, 20.0));
    let rows: Vec<String> = (0..20).map(|at| format!("row {at}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut pick = QuickPick::with_text("");
    for _ in 0..3 {
        picked_in(&ctx, window, &mut pick, &rows, creating(Some(anchor)), Vec::new());
    }
    let shown = shown(&ctx);
    assert!(window.contains_rect(shown), "{shown:?}");
    assert!(shown.top() >= anchor.bottom(), "{shown:?}");
    picked_in(&ctx, window, &mut pick, &rows, creating(Some(anchor)), vec![key(Key::ArrowUp)]);
    assert_eq!(pick.selected, rows.len(), "the create row");
    let answer = picked_in(&ctx, window, &mut pick, &rows, creating(Some(anchor)), vec![key(Key::Enter)]);
    assert_eq!(answer, QuickPicked::Create);
}

/// Kept open on a click outside, the box stays open while what it sits by is clicked, and Esc
/// still closes it.
#[test]
fn kept_open_a_click_outside_leaves_it_open_and_esc_closes_it() {
    let ctx = themed(false);
    let options = QuickPickOptions { keep_open_on_click_outside: true, ..creating(None) };
    let mut pick = QuickPick::with_text("new");
    picked(&ctx, &mut pick, &[], options, Vec::new());
    let mut answers = Vec::new();
    for event in click(egui::pos2(900.0, 650.0)) {
        answers.push(picked(&ctx, &mut pick, &[], options, vec![event]));
    }
    assert!(answers.iter().all(|answer| *answer == QuickPicked::Open), "{answers:?}");
    assert_eq!(picked(&ctx, &mut pick, &[], options, vec![key(Key::Escape)]), QuickPicked::Closed);
}

/// At a point the box's top left corner is there, [`QUICK_MIN_WIDTH`] wide inside its frame;
/// near an edge of the window it is moved inward so all of it shows.
#[test]
fn a_box_at_a_point_starts_there_and_stays_inside_the_window() {
    let window = screen();
    let cases = [
        ("middle", egui::pos2(300.0, 200.0), true),
        ("right edge", egui::pos2(window.right() - 20.0, 200.0), false),
        ("bottom edge", egui::pos2(300.0, window.bottom() - 20.0), false),
    ];
    for (name, at, there) in cases {
        let ctx = themed(false);
        let options = QuickPickOptions { placement: QuickPlacement::At(at), ..creating(None) };
        let mut pick = QuickPick::with_text("");
        for _ in 0..3 {
            picked(&ctx, &mut pick, &["one", "two", "three"], options, Vec::new());
        }
        let shown = shown(&ctx);
        assert!(window.shrink(SPACE_S - 0.5).contains_rect(shown), "{name}: {shown:?}");
        assert!((shown.width() - QUICK_MIN_WIDTH - POPUP_MARGIN.sum().x).abs() < 4.0, "{name}: {shown:?}");
        if there {
            assert!((shown.min - at).length() < 1.0, "{name}: at the point: {shown:?}");
        }
    }
}

/// Held to a few rows, the list scrolls past them: the box is shorter than with the default.
#[test]
fn the_rows_shown_can_be_fewer() {
    let rows: Vec<String> = (0..20).map(|at| format!("row {at}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let height = |shown_rows: Option<usize>| {
        let ctx = themed(false);
        let options = QuickPickOptions { rows: shown_rows, ..creating(None) };
        let mut pick = QuickPick::with_text("");
        for _ in 0..3 {
            picked(&ctx, &mut pick, &rows, options, Vec::new());
        }
        shown(&ctx).height()
    };
    let (few, default) = (height(Some(4)), height(None));
    assert!(default - few > ROW_HEIGHT * 9.0, "four rows {few}, the default {default}");
}

/// Offered with its text selected, the first key typed replaces the text and Enter keeps it;
/// not selected, typing goes after it.
#[test]
fn text_offered_selected_is_replaced_by_typing() {
    for (select_text, typed) in [(true, "x"), (false, "carx")] {
        let ctx = themed(false);
        let mut pick = QuickPick { select_text, ..QuickPick::with_text("car") };
        for _ in 0..2 {
            picked(&ctx, &mut pick, &[], creating(None), Vec::new());
        }
        picked(&ctx, &mut pick, &[], creating(None), vec![Event::Text("x".into())]);
        assert_eq!(pick.text, typed, "selected {select_text}");
    }
}

/// The program's part under the rows is given what is typed; a click on it is not a click
/// outside; Enter in a field of it is still the box's.
#[test]
fn the_footer_gets_the_text_and_its_clicks_and_enter_belong_to_the_box() {
    /// What the footer saw and drew: the text it was given, its button, its own field.
    struct Footer {
        seen: String,
        button: Rect,
        second: String,
    }
    /// One frame of `pick` with a footer of a field (given the keyboard when `focus`) and a
    /// button.
    fn frame(
        ctx: &egui::Context,
        pick: &mut QuickPick,
        footer: &mut Footer,
        events: Vec<Event>,
        focus: bool,
    ) -> QuickPicked {
        let mut answer = QuickPicked::Open;
        frame_ctx(ctx, events, |ui| {
            let popup = QuickPopup { id: id(), area: screen(), hint: "Class" };
            answer = pick.show_with(
                ui,
                popup,
                creating(None),
                0,
                |_, _, _| None,
                |ui, text| {
                    footer.seen = text.to_string();
                    let field = ui.add(crate::controls::text_field(&mut footer.second));
                    if focus {
                        field.request_focus();
                    }
                    footer.button = crate::controls::Button::new("Save").show(ui).rect;
                },
            );
        });
        answer
    }
    let ctx = themed(false);
    let mut pick = QuickPick::with_text("new");
    let mut footer = Footer { seen: String::new(), button: Rect::NOTHING, second: String::new() };
    for _ in 0..2 {
        frame(&ctx, &mut pick, &mut footer, Vec::new(), false);
    }
    assert_eq!(footer.seen, "new");
    let mut answers = Vec::new();
    for event in click(footer.button.center()) {
        answers.push(frame(&ctx, &mut pick, &mut footer, vec![event], false));
    }
    assert!(answers.iter().all(|answer| *answer == QuickPicked::Open), "{answers:?}");
    for _ in 0..2 {
        frame(&ctx, &mut pick, &mut footer, Vec::new(), true);
    }
    assert_eq!(frame(&ctx, &mut pick, &mut footer, vec![key(Key::Enter)], false), QuickPicked::Create);
}
