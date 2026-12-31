//! The navigation parts: menus driven as a program's File menu, narrow side bars whose text
//! never runs under their controls, and every part in
//! both themes, disabled, clicked and sized from the look.

use egui::{Color32, Event, Key, Rect, Shape, Ui};
use egui_kittest::kittest::Queryable;

use super::menu::MENU_TRAILING_INSET;
use super::*;
use crate::look::{
    ACTIVITY_SIZE, CONTROL_HEIGHT, DARK, DETAIL_ROW_HEIGHT, DISABLED_EDGE_WIDTH, Density, Ink, LIGHT, MENU_TEXT_INSET,
    NAV_ROW_HEIGHT, ROW_HEIGHT, SPACE_XS, TAB_HEIGHT, TAB_MIN_WIDTH, TOUCH_SIZE, Tone,
};
use crate::testing::{click, frame_ctx, key, themed, with_icons};
use crate::testing::{fills, icon};
use crate::text::Shorten;

/// Text visible after the painter's clip, paired with its string.
fn painted_text(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text.chars().any(char::is_alphanumeric) => Some((
                text.galley.job.text.clone(),
                Rect::from_min_size(text.pos, text.galley.size()).intersect(shape.clip_rect),
            )),
            _ => None,
        })
        .collect()
}

/// A plain file row `depth` deep saying `text`.
fn file_row<'a>(text: &'a str, depth: usize, detail: Option<&'a str>, hint: Option<&'a str>) -> TreeRow<'a> {
    TreeRow::new(icon(), Ink::Text, text).depth(depth).detail(detail).hint(hint)
}

/// A built-in icon goes to a tree row (and a welcome page's link) as it is, beside a name
/// borrowed for the frame only: it borrows nothing, so it takes the row's lifetime.
#[test]
fn a_tree_row_takes_a_built_in_icon_beside_a_borrowed_name() {
    let ctx = egui::Context::default();
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        let name = format!("notes-{}.md", 2);
        TreeRow::new(crate::icons::Icon::NewFile, Ink::Text, &name).show(ui, |_, _| {});
        crate::shell::welcome::link(ui, crate::icons::Icon::NewFile, &name, None);
    });
    let texts: Vec<_> = painted_text(&output).into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts.iter().filter(|text| *text == "notes-2.md").count(), 2, "{texts:?}");
}

#[test]
fn tree_names_and_directories_never_paint_in_the_trailing_controls() {
    for width in [60.0, 170.0, 260.0, 520.0] {
        for depth in [0, 20] {
            let ctx = egui::Context::default();
            let mut action = Rect::NOTHING;
            let mut row_rect = Rect::NOTHING;
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                ui.set_width(width);
                let row = file_row("publication_recovery.rs", depth, Some("中文目录/very/deep/path"), None);
                row_rect = row
                    .show(ui, |ui, _| {
                        action = crate::controls::icon_action(ui, icon(), "stage").rect;
                    })
                    .rect;
            });
            assert!(action.right() <= row_rect.right());
            for (text, rect) in painted_text(&output) {
                assert!(!rect.is_positive() || rect.right() <= action.left(), "{width} {depth}: {text} {rect:?}");
            }
            if depth == 0 {
                let texts: Vec<_> = painted_text(&output).into_iter().map(|(text, _)| text).collect();
                let expected = if width >= 260.0 { "publication_recovery.rs" } else { "pub..." };
                assert!(texts.iter().any(|text| text == expected), "{texts:?}");
            }
        }
    }
}

/// An elided tree row keeps as much of its name as fits, ending in `…`, and shows its detail
/// only whole: left out when it does not fit, never abbreviated.
#[test]
fn an_elided_tree_row_keeps_its_name_s_start_and_its_detail_whole_or_not_at_all() {
    for (width, detail_shown) in [(110.0, false), (520.0, true)] {
        let ctx = egui::Context::default();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            ui.set_width(width);
            let row = file_row("publication_recovery.rs", 0, Some("upstream/main"), None);
            row.shorten(Shorten::Elide).show(ui, |_, _| {});
        });
        let texts: Vec<_> = painted_text(&output).into_iter().map(|(text, _)| text).collect();
        // The name's galley: cut short (elided) when narrow, the glyphs kept and the `…`.
        let name = output.shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.job.text == "publication_recovery.rs" => {
                Some((text.galley.elided, text.galley.rows.first().map_or(0, |row| row.glyphs.len())))
            }
            _ => None,
        });
        let (elided, glyphs) = name.unwrap_or_default();
        assert_eq!(elided, !detail_shown, "{width}: {texts:?}");
        if elided {
            assert!(glyphs > "pub…".chars().count(), "{width}: {glyphs} glyphs");
        }
        assert_eq!(texts.iter().any(|text| text == "upstream/main"), detail_shown, "{width}: {texts:?}");
        assert!(!texts.iter().any(|text| text.starts_with("ups") && text != "upstream/main"), "{texts:?}");
    }
}

#[test]
fn titles_reserve_the_actual_action_width() {
    let ctx = egui::Context::default();
    let mut action = Rect::NOTHING;
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        ui.set_width(170.0);
        part_title(ui, "A very long project name", Shorten::Abbreviate, |ui| {
            action = crate::controls::icon_action(ui, icon(), "more").rect;
        });
    });
    assert!(!painted_text(&output).is_empty());
    for (_, rect) in painted_text(&output) {
        assert!(rect.right() <= action.left(), "{rect:?} {action:?}");
    }
}

/// A part's title that does not fit is shortened as asked: abbreviated to its first letters,
/// or elided, keeping as much of its start as fits and ending in `…`. One that fits is whole
/// either way.
#[test]
fn a_part_title_is_abbreviated_or_elided_as_asked() {
    // The title's galley, painted in `width`: its text, whether it was cut short and how many
    // glyphs its row kept.
    let title = |width: f32, title: &str, shorten: Shorten| {
        let ctx = egui::Context::default();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            ui.set_width(width);
            part_title(ui, title, shorten, |ui| {
                crate::controls::icon_action(ui, icon(), "more");
            });
        });
        output.shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.job.text.chars().any(char::is_alphanumeric) => Some((
                text.galley.job.text.clone(),
                text.galley.elided,
                text.galley.rows.first().map_or(0, |row| row.glyphs.len()),
            )),
            _ => None,
        })
    };
    let long = "A very long project name";
    let abbreviated = title(170.0, long, Shorten::Abbreviate);
    assert_eq!(abbreviated.map(|(text, ..)| text), Some("A V...".to_string()));
    let elided = title(170.0, long, Shorten::Elide);
    let (text, cut, glyphs) = elided.unwrap_or_default();
    assert_eq!((text.as_str(), cut), ("A VERY LONG PROJECT NAME", true));
    assert!(glyphs > "A V...".chars().count(), "as much as fits: {glyphs} glyphs");
    for shorten in [Shorten::Abbreviate, Shorten::Elide] {
        let whole = title(520.0, long, shorten);
        assert_eq!(whole, Some(("A VERY LONG PROJECT NAME".to_string(), false, long.len())), "{shorten:?}");
    }
}

#[test]
fn clicking_a_section_action_does_not_fold_it_but_the_row_does() {
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(170.0, 100.0)).build_ui_state(
        |ui, state: &mut (bool, bool)| {
            section_header(ui, "Long project title", None, &mut state.0, |ui| {
                state.1 |= crate::controls::icon_action(ui, icon(), "add").clicked();
            });
        },
        (false, false),
    );
    harness.input_mut().events.push(Event::PointerMoved(egui::pos2(140.0, 11.0)));
    harness.run_steps(3);
    harness.get_by_label("add").click();
    harness.run_steps(3);
    assert_eq!(*harness.state(), (false, true));
    harness.get_by_label("Long project title").click();
    harness.run_steps(3);
    assert!(harness.state().0, "a click on the row folds it");
}

/// The texts painted in `harness`'s last frame.
fn painted<S>(harness: &egui_kittest::Harness<'_, S>) -> Vec<String> {
    crate::testing::texts(&harness.output().shapes)
}

/// A row whose name is shortened says its full name on hover, alone or before a hint that
/// does not hold it; a row shown whole says nothing more than its hint.
#[test]
fn a_shortened_tree_row_says_its_full_name_on_hover() {
    const NAME: &str = "publication_recovery.rs";
    for (width, hint, expected) in [
        (100.0, None, Some(NAME.to_string())),
        (100.0, Some("a table view"), Some(format!("{NAME}\na table view"))),
        (100.0, Some("deep/publication_recovery.rs"), Some("deep/publication_recovery.rs".to_string())),
        (400.0, None, None),
        (400.0, Some("a table view"), Some("a table view".to_string())),
    ] {
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(width, 60.0)).build_ui(move |ui| {
            file_row(NAME, 0, None, hint).show(ui, |_, _| {});
        });
        harness.ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        harness.get_by_label(NAME).hover();
        harness.run_steps(3);
        let texts = painted(&harness);
        let said: Vec<&String> = texts.iter().filter(|text| text.contains(NAME) || text.contains("view")).collect();
        match &expected {
            Some(expected) => assert!(said.contains(&expected), "{width} {hint:?}: {texts:?}"),
            None => assert_eq!(said, [NAME], "{width}: only the name painted"),
        }
    }
}

/// A tree row chosen in a list with the keyboard takes the accent's soft fill, without it the
/// muted fill; its tone colours its name unless chosen with the keyboard.
#[test]
fn a_tree_row_s_fill_and_ink_follow_its_list_s_focus_and_tone() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let palette = theme.palette();
        for (focused, fill) in [(true, palette.accent_soft), (false, palette.muted)] {
            let ctx = crate::testing::in_theme(theme);
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                let row = file_row("a.rs", 1, None, None).selected(true).focused(focused).tone(Tone::Danger);
                let response = row.show(ui, |_, _| {});
                assert_eq!(response.rect.height(), ROW_HEIGHT);
            });
            assert!(fills(&output.shapes).iter().any(|(_, painted)| *painted == fill), "{dark} {focused}");
            let ink = output.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == "a.rs" => Some(text.fallback_color),
                _ => None,
            });
            let expected = if focused { palette.text } else { palette.danger };
            assert_eq!(ink, Some(expected), "{dark} {focused}");
        }
    }
}

/// Renaming in place: Enter takes the name, Esc keeps the old one.
#[test]
fn a_row_being_renamed_answers_enter_and_esc() {
    let ctx = themed(false);
    let mut text = String::from("notes.txt");
    let mut run = |events: Vec<Event>, focus: bool| {
        let mut edit = RowEdit::Editing;
        frame_ctx(&ctx, events, |ui| {
            edit = tree_row_editing(ui, &file_row("notes.txt", 0, None, None), &mut text, focus);
        });
        edit
    };
    assert_eq!(run(Vec::new(), true), RowEdit::Editing);
    assert_eq!(run(vec![key(Key::Escape)], false), RowEdit::Cancelled);
    run(Vec::new(), true);
    assert_eq!(run(Vec::new(), false), RowEdit::Editing);
    assert_eq!(run(vec![key(Key::Enter)], false), RowEdit::Done);
}

/// Renaming in place inside a dialog: Escape cancels the rename and is gone, so the dialog
/// stays open; the next Escape is the dialog's.
#[test]
fn escape_in_a_rename_inside_a_dialog_cancels_only_the_rename() {
    let ctx = themed(false);
    let mut text = String::from("notes.txt");
    let mut run = |events: Vec<Event>, renaming: bool| {
        let (mut edit, mut cancelled) = (RowEdit::Editing, false);
        frame_ctx(&ctx, events, |ui| {
            let shown = crate::dialog::Dialog::new(egui::Id::new("rename"), "Files").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    if renaming {
                        edit = tree_row_editing(ui, &file_row("notes.txt", 0, None, None), &mut text, false);
                    }
                })
            });
            cancelled = shown.cancelled;
        });
        (edit, cancelled)
    };
    run(Vec::new(), true);
    run(Vec::new(), true);
    assert_eq!(run(vec![key(Key::Escape)], true), (RowEdit::Cancelled, false));
    assert_eq!(run(vec![key(Key::Escape)], false), (RowEdit::Editing, true));
}

/// The name being typed keeps the tag margin inside the field's accent border, in both themes.
#[test]
fn a_row_being_renamed_keeps_its_text_off_the_field_s_border() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let mut text = String::from("notes.txt");
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            tree_row_editing(ui, &file_row("notes.txt", 0, None, None), &mut text, false);
        });
        let border = output.shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.stroke.width > 0.0 => Some(rect.rect),
            _ => None,
        });
        let name = output.shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Text(shape) if shape.galley.job.text == "notes.txt" => Some(shape.pos.x),
            _ => None,
        });
        let (border, name) = (border.expect("the editing row has a border"), name.expect("the name is painted"));
        assert!(name - border.left() >= f32::from(crate::look::TAG_MARGIN.left) - 0.5, "{dark}: {name} in {border:?}");
    }
}

/// A side navigation's rows are a tall row's height, tinted when current, clicked as rows;
/// a group says how many rows it hides while folded.
#[test]
fn navigation_rows_are_tall_rows_that_answer_clicks() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let mut rects = (Rect::NOTHING, Rect::NOTHING);
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            rects.0 = nav_item(ui, icon(), "Projects", true).rect;
            rects.1 = nav_group(ui, "Datasets", 3, true).rect;
        });
        assert_eq!((rects.0.height(), rects.1.height()), (NAV_ROW_HEIGHT, NAV_ROW_HEIGHT));
        assert!(fills(&output.shapes).iter().any(|(rect, fill)| *rect == rects.0 && *fill == palette.accent_soft));
        assert!(painted_text(&output).iter().any(|(text, _)| text == "Datasets (3)"));
        let mut clicked = false;
        for event in click(rects.0.center()) {
            frame_ctx(&ctx, vec![event], |ui| {
                clicked |= nav_item(ui, icon(), "Projects", false).clicked();
                nav_group(ui, "Datasets", 3, false);
            });
        }
        assert!(clicked, "{dark}");
    }
}

/// Quick input's row is filled when chosen and fits its keys at the right end.
#[test]
fn a_quick_row_is_filled_when_chosen() {
    let ctx = themed(true);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        ui.set_width(300.0);
        let row = quick_row(ui, Some((icon(), Ink::Accent)), "Open File", Some("src"), Some("Ctrl+O"), true);
        assert_eq!(row.rect.height(), ROW_HEIGHT);
        tool_separator(ui);
    });
    assert!(fills(&output.shapes).iter().any(|(_, fill)| *fill == DARK.accent_soft));
    let texts = painted_text(&output);
    let keys = texts.iter().find(|(text, _)| text == "Ctrl+O").expect("the shortcut is painted").1;
    assert!(keys.right() <= 300.0);
}

/// What the menu in [`menu_harness`] records: which items were chosen; and a dialog over it
/// while `dialog`, whether that was dismissed.
#[derive(Default)]
struct MenuChoices {
    preferences: bool,
    recent: Option<&'static str>,
    removed: bool,
    dialog: bool,
    dismissed: bool,
}

/// A "File" button whose menu holds an item with keys, a danger item and a submenu item,
/// as a program's File menu; the submenu offers two folders and is `enabled` or not.
fn menu_harness(enabled: bool) -> egui_kittest::Harness<'static, MenuChoices> {
    menu_layout(enabled, false, Layout::Full)
}

#[derive(Clone, Copy, Debug)]
enum Layout {
    Minimal,
    Full,
    DisabledFirst,
}

fn menu_layout(enabled: bool, bar: bool, layout: Layout) -> egui_kittest::Harness<'static, MenuChoices> {
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(600.0, 300.0)).build_ui_state(
        move |ui, choices: &mut MenuChoices| {
            let items = |ui: &mut egui::Ui| {
                ui.set_min_width(220.0);
                choices.preferences |= MenuItem::new("Preferences").keys("Ctrl+,").show(ui).clicked();
                if matches!(layout, Layout::Full) {
                    menu_separator(ui);
                    choices.removed |= danger_menu_item(ui, "Remove").clicked();
                    menu_heading(ui, "Recent");
                }
                crate::layout::enabled(ui, enabled, |ui| {
                    submenu_item(ui, "Open recent", |ui| {
                        if matches!(layout, Layout::DisabledFirst) {
                            crate::layout::enabled(ui, false, |ui| MenuItem::new("Unavailable").show(ui));
                        }
                        for folder in ["folder-a", "folder-b"] {
                            if menu_item(ui, folder).clicked() {
                                choices.recent = Some(folder);
                            }
                        }
                    })
                });
            };
            if bar {
                crate::shell::menu(ui, "File", items);
            } else {
                let file = crate::controls::secondary_button(ui, "File");
                menu_popup(&file).show(items);
            }
            if choices.dialog {
                let over = crate::dialog::Dialog::new(egui::Id::new("over"), "Over").show(ui.ctx(), |dialog| {
                    dialog.body(|ui| {
                        ui.label("Over the menu");
                    });
                });
                choices.dismissed |= over.cancelled;
            }
        },
        MenuChoices::default(),
    );
    harness.run();
    harness
}

/// Open the "File" menu of `harness`.
fn open_file_menu(harness: &mut egui_kittest::Harness<'_, MenuChoices>) {
    with_icons(&harness.ctx);
    harness.get_by_label("File").click();
    harness.run();
    assert!(harness.query_by_label("Open recent").is_some(), "the File menu opens");
}

/// Where `text` was painted in `harness`'s last frame, and in what colour.
fn painted_at(harness: &egui_kittest::Harness<'_, MenuChoices>, text: &str) -> Option<(Rect, Color32)> {
    harness.output().shapes.iter().find_map(|shape| match &shape.shape {
        Shape::Text(shown) if shown.galley.job.text == text => {
            Some((Rect::from_min_size(shown.pos, shown.galley.size()), shown.fallback_color))
        }
        _ => None,
    })
}

/// A submenu item's text starts where a plain item's does, both a row's height, and it has a
/// chevron at its right end; a danger item reads in the danger colour.
#[test]
fn a_submenu_item_lines_up_with_menu_items_and_has_a_chevron() {
    for enabled in [true, false] {
        let mut harness = menu_harness(enabled);
        open_file_menu(&mut harness);
        let (plain, _) = painted_at(&harness, "Preferences").expect("the menu is open");
        let (submenu, _) = painted_at(&harness, "Open recent").expect("the menu is open");
        assert_eq!(plain.left(), submenu.left(), "{enabled}: texts line up");
        let plain_row = harness.get_by_label("Preferences").rect();
        let submenu_row = harness.get_by_label("Open recent").rect();
        assert_eq!(plain.left() - plain_row.left(), MENU_TEXT_INSET, "{enabled}");
        assert_eq!((plain_row.left(), plain_row.width()), (submenu_row.left(), submenu_row.width()));
        assert_eq!((plain_row.height(), submenu_row.height()), (ROW_HEIGHT, ROW_HEIGHT));
        let keys = painted_at(&harness, "Ctrl+,").expect("the menu is open").0;
        assert!((keys.right() - (plain_row.right() - MENU_TRAILING_INSET)).abs() < 0.5, "keys at the right end");
        let chevron = harness.output().shapes.iter().any(|shape| {
            let bounds = shape.shape.visual_bounding_rect();
            matches!(shape.shape, Shape::Mesh(_))
                && submenu_row.contains_rect(bounds)
                && bounds.left() > submenu.right()
                && bounds.right() <= submenu_row.right() - MENU_TRAILING_INSET + 1.0
        });
        assert!(chevron, "{enabled}: a chevron at the submenu item's right end");
        let palette = if harness.ctx.global_style().visuals.dark_mode { DARK } else { LIGHT };
        assert_eq!(painted_at(&harness, "Remove").expect("the menu is open").1, palette.danger);
    }
}

/// Hovering a submenu item opens its submenu; choosing an item there reports it and closes
/// the whole menu.
#[test]
fn hovering_a_submenu_item_opens_it_and_a_choice_closes_the_menu() {
    let mut harness = menu_harness(true);
    open_file_menu(&mut harness);
    assert!(harness.query_by_label("folder-a").is_none(), "closed before hovering");
    harness.get_by_label("Open recent").hover();
    harness.run();
    assert!(harness.query_by_label("folder-b").is_some(), "hovering opens the submenu");
    let submenu_row = harness.get_by_label("Open recent").rect();
    let folder = harness.get_by_label("folder-a").rect();
    assert!(folder.left() >= submenu_row.right() - 1.0, "beside the item: {folder:?} {submenu_row:?}");
    harness.get_by_label("folder-b").click();
    harness.run();
    assert_eq!(harness.state().recent, Some("folder-b"));
    assert!(!harness.state().preferences && !harness.state().removed);
    assert!(harness.query_by_label("Open recent").is_none(), "the whole menu closes");
}

/// A plain item chosen closes the menu and says so.
#[test]
fn choosing_an_item_closes_the_menu() {
    let mut harness = menu_harness(true);
    open_file_menu(&mut harness);
    harness.get_by_label("Remove").click();
    harness.run();
    assert!(harness.state().removed);
    assert!(harness.query_by_label("Preferences").is_none(), "the menu closes");
}

/// A disabled submenu item opens nothing, hovered or clicked.
#[test]
fn a_disabled_submenu_item_does_not_open() {
    let mut harness = menu_harness(false);
    open_file_menu(&mut harness);
    harness.get_by_label("Open recent").hover();
    harness.run();
    assert!(harness.query_by_label("folder-a").is_none(), "hovering opens nothing");
    assert!(harness.query_by_label("Preferences").is_some(), "the menu is still open while hovered");
    harness.get_by_label("Open recent").click();
    for _ in 0..5 {
        harness.step();
        assert!(harness.query_by_label("folder-a").is_none(), "clicking opens nothing");
    }
    assert_eq!(harness.state().recent, None);
}

/// What opens a menu of entries in Trellis: a menu bar's name, a button, a combo box.
#[derive(Clone, Copy, Debug)]
enum Opener {
    MenuBar,
    Button,
    Combo,
}

/// What a menu of [`opened_by`] records: where its heading and separator were drawn, and
/// whether its one enabled entry was chosen.
struct Entries {
    opener: Rect,
    heading: Rect,
    separator: Rect,
    chosen: bool,
}

/// The rows of a menu of entries: a heading, a disabled entry, a separator and an entry.
fn entries(ui: &mut Ui, drawn: &mut Entries) {
    let row = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
        let top = ui.min_rect().bottom();
        add(ui);
        Rect::from_x_y_ranges(ui.min_rect().x_range(), top..=ui.min_rect().bottom())
    };
    drawn.heading = row(ui, &mut |ui| {
        menu_heading(ui, "Clipboard");
    });
    crate::layout::enabled(ui, false, |ui| MenuItem::new("Paste").show(ui));
    drawn.separator = row(ui, &mut |ui| {
        menu_separator(ui);
    });
    drawn.chosen |= menu_item(ui, "Copy").clicked();
}

/// A window whose `opener`, named "Edit", opens [`entries`].
fn opened_by(opener: Opener) -> egui_kittest::Harness<'static, Entries> {
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(600.0, 300.0)).build_ui_state(
        move |ui, drawn: &mut Entries| {
            drawn.opener = match opener {
                Opener::MenuBar => crate::shell::menu(ui, "Edit", |ui| entries(ui, drawn)).response.rect,
                Opener::Button => {
                    let button = crate::controls::secondary_button(ui, "Edit");
                    menu_popup(&button).show(|ui| entries(ui, drawn));
                    button.rect
                }
                Opener::Combo => {
                    crate::controls::combo_box("edit").show_ui(ui, "Edit", |ui| entries(ui, drawn)).response.rect
                }
            };
        },
        Entries { opener: Rect::NOTHING, heading: Rect::NOTHING, separator: Rect::NOTHING, chosen: false },
    );
    harness.run();
    let at = harness.state().opener.center();
    click_at(&mut harness, at);
    harness
}

/// A click of the primary button at `at` in `harness`, the pointer moved there first.
fn click_at(harness: &mut egui_kittest::Harness<'_, Entries>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        let modifiers = egui::Modifiers::NONE;
        harness.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers });
    }
    harness.run();
}

/// Whatever opens it, a menu stays open when its disabled entry, its heading or its
/// separator is clicked, and closes when an entry is chosen.
#[test]
fn a_menu_stays_open_until_an_entry_is_chosen() {
    for opener in [Opener::MenuBar, Opener::Button, Opener::Combo] {
        let mut harness = opened_by(opener);
        assert!(harness.query_by_label("Copy").is_some(), "{opener:?}: open");
        let (heading, separator) = (harness.state().heading, harness.state().separator);
        for at in [harness.get_by_label("Paste").rect().center(), heading.center(), separator.center()] {
            click_at(&mut harness, at);
            assert!(harness.query_by_label("Copy").is_some(), "{opener:?}: a click at {at:?} leaves it open");
        }
        harness.get_by_label("Copy").click();
        harness.run();
        assert!(harness.state().chosen, "{opener:?}");
        assert!(harness.query_by_label("Copy").is_none(), "{opener:?}: a choice closes it");
    }
}

/// The labels among `labels` focused in `harness`.
fn focused(harness: &egui_kittest::Harness<'_, MenuChoices>, labels: &[&str]) -> Vec<String> {
    labels
        .iter()
        .filter(|label| harness.query_by_label(label).is_some_and(|node| node.is_focused()))
        .map(|label| label.to_string())
        .collect()
}

/// Press `key` in `harness` and let it settle.
fn press(harness: &mut egui_kittest::Harness<'_, MenuChoices>, key: Key) {
    harness.key_press(key);
    harness.run();
}

/// From the keyboard, as in a desktop menu: → on a submenu's item opens it and moves into it,
/// ↓ moves down it, ← and Esc go back to the item with the menu still open, Enter chooses.
#[test]
fn a_submenu_is_entered_left_and_chosen_from_by_keys() {
    for bar in [false, true] {
        for layout in [Layout::Minimal, Layout::Full, Layout::DisabledFirst] {
            check_keyboard_menu(bar, layout);
        }
    }
}

fn check_keyboard_menu(bar: bool, layout: Layout) {
    let rows = ["Preferences", "Remove", "Open recent", "folder-a", "folder-b"];
    let mut harness = menu_layout(true, bar, layout);
    open_file_menu(&mut harness);
    harness.remove_cursor();
    harness.get_by_label("Open recent").focus();
    harness.run();
    press(&mut harness, Key::ArrowRight);
    assert_eq!(focused(&harness, &rows), ["folder-a"], "bar={bar} {layout:?} → opens the submenu and enters it");
    press(&mut harness, Key::ArrowDown);
    assert_eq!(focused(&harness, &rows), ["folder-b"]);
    for back in [Key::ArrowLeft, Key::Escape] {
        press(&mut harness, back);
        assert_eq!(focused(&harness, &rows), ["Open recent"], "{back:?} goes back to the item");
        assert!(harness.query_by_label("folder-a").is_none(), "{back:?} closes the submenu");
        assert!(harness.query_by_label("Preferences").is_some(), "{back:?} leaves the menu open");
        press(&mut harness, Key::ArrowRight);
        assert_eq!(focused(&harness, &rows), ["folder-a"], "after {back:?}, → enters again");
    }
    press(&mut harness, Key::ArrowDown);
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().recent, Some("folder-b"));
    assert!(harness.query_by_label("Preferences").is_none(), "a choice closes the whole menu");
}

/// → on a submenu's item whose submenu the pointer already opened moves into it, in either
/// kind of menu.
#[test]
fn a_submenu_opened_by_hover_is_entered_by_keys() {
    let rows = ["Preferences", "Open recent", "folder-a", "folder-b"];
    for bar in [false, true] {
        let mut harness = menu_layout(true, bar, Layout::Minimal);
        open_file_menu(&mut harness);
        harness.get_by_label("Open recent").hover();
        harness.run();
        assert!(harness.query_by_label("folder-a").is_some(), "bar={bar}: hover opens the submenu");
        harness.get_by_label("Open recent").focus();
        harness.run();
        press(&mut harness, Key::ArrowRight);
        assert_eq!(focused(&harness, &rows), ["folder-a"], "bar={bar}: → enters the open submenu");
    }
}

/// With a submenu open, the keys are the top menu's: Esc closes the submenu the pointer
/// opened, and the menu under it stays open.
#[test]
fn escape_closes_only_the_top_menu() {
    for bar in [false, true] {
        let mut harness = menu_layout(true, bar, Layout::Minimal);
        open_file_menu(&mut harness);
        harness.get_by_label("Open recent").hover();
        harness.run();
        harness.get_by_label("folder-a").hover();
        harness.run();
        harness.ctx.memory_mut(|memory| memory.stop_text_input());
        harness.run();
        press(&mut harness, Key::Escape);
        assert!(harness.query_by_label("folder-a").is_none(), "bar={bar}: Esc closes the submenu");
        assert!(harness.query_by_label("Preferences").is_some(), "bar={bar}: the menu stays open");
    }
}

/// A dialog over an open menu holds the keyboard though an entry of the menu keeps its focus:
/// → opens no submenu, and the submenu does not take Esc.
#[test]
fn a_menu_under_a_dialog_answers_no_key() {
    for bar in [false, true] {
        let mut harness = menu_layout(true, bar, Layout::Minimal);
        open_file_menu(&mut harness);
        harness.remove_cursor();
        harness.get_by_label("Open recent").focus();
        harness.run();
        harness.state_mut().dialog = true;
        harness.run();
        press(&mut harness, Key::ArrowRight);
        assert!(harness.query_by_label("folder-a").is_none(), "bar={bar}: → under the dialog opens nothing");
        harness.state_mut().dialog = false;
        harness.run();
        harness.get_by_label("Open recent").focus();
        harness.run();
        press(&mut harness, Key::ArrowRight);
        assert_eq!(focused(&harness, &["folder-a"]), ["folder-a"], "bar={bar}: → enters the submenu again");
        harness.state_mut().dialog = true;
        harness.run();
        press(&mut harness, Key::Escape);
        assert!(harness.state().dismissed, "bar={bar}: Esc reached the dialog, the submenu left it");
    }
}

/// A menu is as wide as its items need (and its own minimum), not as wide as egui's default
/// area.
#[test]
fn a_menu_is_as_wide_as_its_items_need() {
    let mut harness = menu_harness(true);
    open_file_menu(&mut harness);
    let row = harness.get_by_label("Preferences").rect();
    let default_area = harness.ctx.global_style().spacing.default_area_size.x;
    assert!(row.width() < default_area / 2.0, "{row:?}");
    assert!(row.width() >= 220.0, "the menu's own minimum: {row:?}");
}

/// A disabled item is faint and is never chosen; a checked one is a choice with a tick.
#[test]
fn a_disabled_item_is_never_chosen_and_a_checked_one_is_ticked() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        let mut rects = (Rect::NOTHING, Rect::NOTHING);
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            rects.0 = crate::layout::enabled(ui, false, |ui| MenuItem::new("Paste").show(ui)).inner.rect;
            rects.1 = MenuItem::new("Wrap").checked(true).show(ui).rect;
        });
        let paste_ink = output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == "Paste" => Some(text.fallback_color),
            _ => None,
        });
        assert_ne!(paste_ink, Some(palette.text), "{dark}: a disabled item is faint");
        let tick = output.shapes.iter().any(|shape| {
            matches!(shape.shape, Shape::Mesh(_)) && rects.1.contains_rect(shape.shape.visual_bounding_rect())
        });
        assert!(tick, "{dark}: the checked item has its tick");
        let mut chosen = false;
        for event in click(rects.0.center()) {
            frame_ctx(&ctx, vec![event], |ui| {
                chosen |= crate::layout::enabled(ui, false, |ui| MenuItem::new("Paste").show(ui)).inner.clicked();
            });
        }
        assert!(!chosen, "{dark}: a disabled item is not chosen");
    }
}

/// A segmented control takes a click on another option as the current one, changed, and a
/// click on the current one as no change; a tab bar the same; a tab with a count is wider by
/// its badge.
#[test]
fn segments_and_tabs_answer_clicks_on_other_options() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum View {
        Grid,
        List,
    }
    let options = [(View::Grid, "Grid"), (View::List, "List")];
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let mut got = (None, None);
        let find = |ui: &mut Ui, got: &mut (Option<View>, Option<View>)| {
            let (mut segment, mut tab) = (View::Grid, View::Grid);
            if segmented(ui, &mut segment, options).changed() {
                got.0 = Some(segment);
            }
            if tab_bar(ui, &mut tab, options).changed() {
                got.1 = Some(tab);
            }
        };
        // The first segment and the first tab are the current ones: nothing is answered.
        let mut first = (Rect::NOTHING, Rect::NOTHING);
        frame_ctx(&ctx, Vec::new(), |ui| {
            first.0 = ui.scope(|ui| segmented(ui, &mut View::Grid, options)).response.rect;
            first.1 = ui.scope(|ui| tab_bar(ui, &mut View::Grid, options)).response.rect;
        });
        for rect in [first.0, first.1] {
            for event in click(egui::pos2(rect.left() + 20.0, rect.center().y)) {
                frame_ctx(&ctx, vec![event], |ui| find(ui, &mut got));
            }
        }
        assert_eq!(got, (None, None), "{dark}: the current one is no change");
        for rect in [first.0, first.1] {
            for event in click(egui::pos2(rect.right() - 20.0, rect.center().y)) {
                frame_ctx(&ctx, vec![event], |ui| find(ui, &mut got));
            }
        }
        assert_eq!(got, (Some(View::List), Some(View::List)), "{dark}");
        let mut widths = (0.0, 0.0);
        frame_ctx(&ctx, Vec::new(), |ui| {
            let plain = tab(ui, "Problems", None, false);
            let counted = tab(ui, "Problems", Some(3), false);
            assert_eq!(plain.rect.height(), CONTROL_HEIGHT);
            widths = (plain.rect.width(), counted.rect.width());
        });
        assert!(widths.1 > widths.0 + 10.0, "{widths:?}");
    }
}

/// From the keyboard a focused segment or tab is picked with Enter; in a disabled `Ui` neither
/// takes a click or a key.
#[test]
fn segments_and_tabs_take_the_keyboard_and_respect_a_disabled_ui() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let options = [(0_u8, "Grid"), (1, "List"), (2, "Board")];
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        move |ui, state: &mut (u8, u8, bool, u32)| {
            let (segment, tab, enabled, changes) = state;
            crate::layout::enabled(ui, *enabled, |ui| {
                *changes += u32::from(segmented(ui, segment, options).changed());
                *changes += u32::from(tab_bar(ui, tab, options).changed());
            });
        },
        (0, 0, true, 0),
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    let buttons = harness.query_all_by_role_and_label(Role::Button, "List").collect::<Vec<_>>();
    assert_eq!(buttons.len(), 2, "a segment and a tab");
    buttons[0].focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &(1, 0, true, 1), "Enter picks the focused segment");
    harness.query_all_by_role_and_label(Role::Button, "Board").nth(1).expect("the tab").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &(1, 2, true, 2), "Enter picks the focused tab");
    harness.state_mut().2 = false;
    harness.run();
    for button in harness.query_all_by_role_and_label(Role::Button, "Grid") {
        assert!(button.accesskit_node().is_disabled());
        button.click();
    }
    harness.run();
    assert_eq!(harness.state(), &(1, 2, false, 2), "disabled: nothing is picked");
}

/// The segments of the disabled-segment tests: Grid disabled, saying why.
fn some_disabled() -> [Segment<u8>; 3] {
    [Segment::new(0, "List"), Segment::new(1, "Grid").disabled("No grid for this view"), Segment::new(2, "Board")]
}

/// A disabled segment takes no click and no Enter, says its reason to assistive technology
/// and is passed over by Tab; while it is the current one it stays raised until a click picks
/// another, the one change answered.
#[test]
fn a_disabled_segment_is_passed_over_and_keeps_the_current_value() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, state: &mut (u8, u32)| {
            state.1 += u32::from(segmented(ui, &mut state.0, some_disabled()).changed());
        },
        (1, 0),
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    let grid = harness.get_by_role_and_label(Role::Button, "Grid");
    assert!(grid.accesskit_node().is_disabled());
    assert_eq!(grid.accesskit_node().description().as_deref(), Some("No grid for this view"));
    assert!(!harness.get_by_role_and_label(Role::Button, "List").accesskit_node().is_disabled());
    harness.get_by_role_and_label(Role::Button, "Grid").click();
    harness.run();
    assert_eq!(harness.state(), &(1, 0), "a click on the disabled current one: nothing");
    harness.get_by_role_and_label(Role::Button, "List").focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_role_and_label(Role::Button, "Board").accesskit_node().is_focused(), "Tab passes Grid");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &(2, 1), "Enter picks Board, one change");
    harness.get_by_role_and_label(Role::Button, "Grid").click();
    harness.run();
    assert_eq!(harness.state(), &(2, 1), "a click on the disabled one: nothing");
}

/// While the disabled current segment is drawn it is the raised one, in every theme: its
/// fill under it.
#[test]
fn a_disabled_current_segment_stays_raised() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            segmented(ui, &mut 1, some_disabled());
        });
        let grid = painted_text(&output).into_iter().find(|(text, _)| text == "Grid").expect("Grid").1;
        let raised = crate::testing::shapes(&output.shapes).into_iter().any(|shape| {
            matches!(shape, Shape::Rect(rect)
                if rect.rect.contains_rect(grid) && rect.fill.a() > 0 && rect.fill != palette.muted
                    && rect.rect.height() <= CONTROL_HEIGHT)
        });
        assert!(raised, "{}: Grid raised", theme.label());
    }
}

/// A group whose segments are all disabled takes no click and no focus and picks nothing; an
/// empty group draws its track alone and answers nothing.
#[test]
fn an_all_disabled_or_empty_group_picks_nothing() {
    let ctx = themed(false);
    let all = || [(0_u8, "List"), (1, "Grid")].map(|(value, label)| Segment::new(value, label).disabled("Busy"));
    let mut current = 0_u8;
    let mut rect = Rect::NOTHING;
    let mut changed = false;
    frame_ctx(&ctx, Vec::new(), |ui| rect = segmented(ui, &mut current, all()).rect);
    for at in [egui::pos2(rect.left() + 20.0, rect.center().y), egui::pos2(rect.right() - 20.0, rect.center().y)] {
        for event in click(at) {
            frame_ctx(&ctx, vec![event], |ui| changed |= segmented(ui, &mut current, all()).changed());
        }
    }
    frame_ctx(&ctx, vec![key(Key::Tab)], |ui| changed |= segmented(ui, &mut current, all()).changed());
    frame_ctx(&ctx, vec![key(Key::Enter)], |ui| changed |= segmented(ui, &mut current, all()).changed());
    assert!(!changed && current == 0, "all disabled: nothing picked");
    assert_eq!(ctx.memory(|memory| memory.focused()), None, "all disabled: no focus");
    let mut empty = (Rect::NOTHING, true);
    frame_ctx(&ctx, Vec::new(), |ui| {
        let response = segmented(ui, &mut current, [] as [Segment<u8>; 0]);
        empty = (response.rect, response.changed());
    });
    assert!(!empty.1 && empty.0.height() > 0.0, "{empty:?}");
}

/// The text shapes saying `words` among `output`'s, as (italic, glyph colour).
fn text_style(output: &egui::FullOutput, words: &str) -> (bool, Color32) {
    crate::testing::shapes(&output.shapes)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == words => {
                let italic = text.galley.job.sections.iter().all(|section| section.format.italics);
                let glyph = text.galley.rows.iter().flat_map(|row| &row.visuals.mesh.vertices).next()?.color;
                let colour = if glyph == Color32::PLACEHOLDER { text.fallback_color } else { glyph };
                Some((italic, colour))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{words} is painted"))
}

/// A disabled segment alone carries the disabled marks: under high contrast its words italic
/// in the disabled colour and its own edge dashed, its neighbours as ever; elsewhere it is
/// faded once by egui, and in a group disabled whole it is faded no more than its neighbours.
#[test]
fn a_disabled_segment_alone_carries_the_marks_and_is_faded_once() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let alone = frame_ctx(&ctx, Vec::new(), |ui| {
            segmented(ui, &mut 0, some_disabled());
        });
        let whole = frame_ctx(&ctx, Vec::new(), |ui| {
            crate::layout::enabled(ui, false, |ui| segmented(ui, &mut 0, some_disabled()));
        });
        let dashes = |output: &egui::FullOutput, colour| {
            crate::testing::shapes(&output.shapes)
                .into_iter()
                .filter(|shape| {
                    matches!(shape, Shape::LineSegment { stroke, .. }
                        if stroke.color == colour && stroke.width == DISABLED_EDGE_WIDTH)
                })
                .count()
        };
        let (board, grid) = (text_style(&alone, "Board"), text_style(&alone, "Grid"));
        assert!(!board.0, "{}: an enabled neighbour upright", theme.label());
        assert_eq!(text_style(&whole, "Grid"), text_style(&whole, "Board"), "{}: no fade twice", theme.label());
        match palette.disabled_style() {
            Some(style) => {
                assert_eq!(grid, (true, style.text), "{}", theme.label());
                assert_eq!(board.1, palette.text_muted, "{}", theme.label());
                assert!(dashes(&alone, style.border) > 4, "{}: the segment's dashed edge", theme.label());
            }
            None => {
                assert_eq!(
                    grid,
                    (false, palette.text_muted.gamma_multiply(palette.disabled_alpha())),
                    "{}",
                    theme.label()
                );
                assert_eq!(board.1, palette.text_muted, "{}", theme.label());
                assert_eq!(dashes(&alone, palette.text_muted), 0, "{}", theme.label());
            }
        }
    }
}

/// Steps shrink proportionally when the row is too narrow for them.
#[test]
fn steps_fit_the_row() {
    let ctx = themed(false);
    let steps_list = [(1, "Choose the data"), (2, "Set the parameters"), (3, "Review and start")];
    let mut widths = (Vec::new(), Vec::new());
    frame_ctx(&ctx, Vec::new(), |ui| {
        widths.0 = super::tabs::step_widths(ui, &steps_list, 1000.0);
        widths.1 = super::tabs::step_widths(ui, &steps_list, 200.0);
        steps(ui, 2, &steps_list, |step| step > 2);
    });
    let sum: f32 = widths.1.iter().sum();
    assert!(sum <= 200.0, "{:?}", widths.1);
    for (wide, narrow) in widths.0.iter().zip(&widths.1) {
        assert!(narrow < wide);
    }
}

/// An editor tab is a strip's height, at least its least width; its close button closes it,
/// its body does not.
#[test]
fn an_editor_tab_closes_by_its_button_only() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let tab = |selected| EditorTab {
            name: "main.rs",
            icon: icon(),
            tint: Ink::Accent,
            selected,
            pane_chosen: true,
            dirty: false,
            conflict: false,
        };
        let mut shown = None;
        frame_ctx(&ctx, Vec::new(), |ui| shown = Some(editor_tab(ui, &tab(true)).response.rect));
        let rect = shown.expect("the tab is drawn in the frame");
        assert_eq!(rect.height(), TAB_HEIGHT);
        assert!(rect.width() >= TAB_MIN_WIDTH);
        let mut closed = false;
        let mut clicked = false;
        for event in click(egui::pos2(rect.right() - CONTROL_HEIGHT / 2.0, rect.center().y)) {
            frame_ctx(&ctx, vec![event], |ui| closed |= editor_tab(ui, &tab(true)).close);
        }
        for event in click(egui::pos2(rect.left() + 20.0, rect.center().y)) {
            frame_ctx(&ctx, vec![event], |ui| {
                let response = editor_tab(ui, &tab(true));
                clicked |= response.response.clicked();
                closed &= !response.close;
            });
        }
        assert!(closed && clicked, "{dark}: {closed} {clicked}");
    }
}

/// Under high contrast a tab changed elsewhere shows the danger tone's icon after its name, so
/// the conflict does not rest on its name's colour; the standard and glass themes keep their
/// look.
#[test]
fn an_editor_tab_in_conflict_is_marked_by_more_than_colour_under_high_contrast() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        for conflict in [false, true] {
            let tab = EditorTab {
                name: "lib.rs",
                icon: icon(),
                tint: Ink::Accent,
                selected: false,
                pane_chosen: true,
                dirty: false,
                conflict,
            };
            let mut output = frame_ctx(&ctx, Vec::new(), |ui| _ = editor_tab(ui, &tab));
            for _ in 0..2 {
                output = frame_ctx(&ctx, Vec::new(), |ui| _ = editor_tab(ui, &tab));
            }
            let marked = crate::testing::shapes(&output.shapes).into_iter().any(|shape| match shape {
                Shape::Mesh(mesh) => {
                    (shape.visual_bounding_rect().width() - crate::look::ICON_SMALL).abs() < 0.5
                        && mesh.vertices.iter().all(|vertex| vertex.color == palette.danger)
                }
                _ => false,
            });
            let expected = conflict && palette.is_high_contrast();
            assert_eq!(marked, expected, "{}: conflict {conflict}", theme.label());
        }
    }
}

/// A status item's ink and fill follow what it stands on; an activity button is the bar's
/// width and shows its count.
#[test]
fn bar_items_take_their_colours_and_sizes_from_the_look() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let mut rects = Vec::new();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            ui.horizontal(|ui| {
                rects.push(status_item(ui, Some(icon()), "main", StatusEmphasis::Plain).rect);
                rects.push(status_item(ui, None, "ssh: host", StatusEmphasis::Accent).rect);
                rects.push(activity_item(ui, icon(), "Explorer", Some(120), true).rect);
                rects.push(activity_text_item(ui, "AI", "Agents", false).rect);
            });
        });
        assert!(rects[0].height() >= ROW_HEIGHT);
        assert!(fills(&output.shapes).iter().any(|(rect, fill)| *rect == rects[1] && *fill == palette.accent));
        let inks: Vec<Color32> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == "ssh: host" => Some(text.fallback_color),
                _ => None,
            })
            .collect();
        assert_eq!(inks, [palette.on_accent]);
        assert_eq!(rects[2].size(), egui::Vec2::splat(ACTIVITY_SIZE));
        assert!(painted_text(&output).iter().any(|(text, _)| text == "99+"), "{dark}: the count is capped");
        assert!(fills(&output.shapes).iter().any(|(_, fill)| *fill == palette.accent_ink), "{dark}: the active bar");
        let mut clicked = false;
        for event in click(rects[3].center()) {
            frame_ctx(&ctx, vec![event], |ui| {
                ui.horizontal(|ui| {
                    status_item(ui, Some(icon()), "main", StatusEmphasis::Plain);
                    status_item(ui, None, "ssh: host", StatusEmphasis::Accent);
                    activity_item(ui, icon(), "Explorer", Some(120), true);
                    clicked |= activity_text_item(ui, "AI", "Agents", false).clicked();
                });
            });
        }
        assert!(clicked, "{dark}");
    }
}

/// A status item is as wide disabled as enabled in every theme, and under high contrast its
/// italic words, lean and all, keep a gap of [`SPACE_XS`] inside its dashed edge.
#[test]
fn a_disabled_status_item_keeps_its_width_and_its_words_inside_its_edge() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        for (with_icon, text, emphasis) in
            [(true, "main", StatusEmphasis::Plain), (false, "ssh: host", StatusEmphasis::Accent)]
        {
            let item = |ui: &mut Ui| status_item(ui, with_icon.then(icon), text, emphasis).rect;
            let mut rects = Vec::new();
            let mut words = Vec::new();
            for enabled in [true, false] {
                let output = frame_ctx(&ctx, Vec::new(), |ui| {
                    rects.push(crate::layout::enabled(ui, enabled, item).inner);
                });
                words.extend(output.shapes.iter().filter_map(|shape| match &shape.shape {
                    Shape::Text(shown) if shown.galley.job.text == text => {
                        Some(shown.galley.mesh_bounds.translate(shown.pos.to_vec2()))
                    }
                    _ => None,
                }));
            }
            assert_eq!(rects[0].width(), rects[1].width(), "{text} in {}: one width", theme.name());
            if theme.palette().disabled_style().is_some() {
                let clear = rects[1].shrink(DISABLED_EDGE_WIDTH + SPACE_XS);
                assert!(
                    words[1].left() > clear.left() && words[1].right() < clear.right(),
                    "{text} in {}: {:?} inside {clear:?}",
                    theme.name(),
                    words[1]
                );
            }
        }
    }
}

/// The row background of a pick list: the soft accent for the current row, a veil under the
/// pointer, nothing otherwise.
#[test]
fn a_row_background_marks_the_current_and_hovered_rows() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(100.0, ROW_HEIGHT));
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            row_background(ui, rect, true, false);
            row_background(ui, rect.translate(egui::vec2(0.0, 30.0)), false, true);
            row_background(ui, rect.translate(egui::vec2(0.0, 60.0)), false, false);
        });
        let painted = fills(&output.shapes);
        // Under high contrast the current row also has its bar.
        let bar = usize::from(palette.is_high_contrast());
        assert_eq!(painted.len(), 2 + bar);
        assert_eq!(painted[0].1, palette.accent_soft);
        if bar == 1 {
            assert_eq!(painted[1].1, palette.accent_ink, "the current row's bar");
            assert!(painted[1].0.width() >= crate::look::FOCUS_WIDTH_HIGH - 0.01);
        }
        assert_eq!(painted[1 + bar].1, palette.veil(0x14));
    }
}

/// Every focusable part here shows exactly one focus ring in every theme: a tree row, a
/// chosen tab and a tool button; under high contrast the look's ring alone.
#[test]
fn focused_rows_tabs_and_tool_buttons_have_one_ring_in_every_theme() {
    for theme in crate::look::Theme::ALL {
        let rings = [
            ("row", crate::testing::focus_rings(theme, |ui| file_row("a.rs", 0, None, None).show(ui, |_, _| {}))),
            ("tab", crate::testing::focus_rings(theme, |ui| tab(ui, "Problems", None, true))),
            ("tool", crate::testing::focus_rings(theme, |ui| crate::controls::icon_action(ui, icon(), "Copy"))),
        ];
        for (part, count) in rings {
            assert_eq!(count, 1, "{part} in {theme:?}");
        }
    }
}

/// A count pill on the chrome is the accent carrying its text, in every theme (a badge over a
/// picture is the tone's solid fill, `layout`'s tests).
#[test]
fn a_count_pill_on_the_chrome_is_the_accent() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            tab(ui, "Problems", Some(3), false);
        });
        let palette = theme.palette();
        let pill = crate::testing::fills(&output.shapes)
            .into_iter()
            .any(|(rect, fill)| fill == palette.accent && (rect.height() - crate::look::BADGE_HEIGHT).abs() < 0.5);
        assert!(pill, "{}: the pill in the accent", theme.name());
    }
}

/// The meshes `output` painted: the icons, with the icon loader of the tests.
fn meshes(output: &egui::FullOutput) -> usize {
    crate::testing::shapes(&output.shapes).into_iter().filter(|shape| matches!(shape, Shape::Mesh(_))).count()
}

/// Disabled, an editor tab answers no pointer: under it, it shows no close button, and a
/// click where the button is closes nothing; enabled, it shows the button and closes.
#[test]
fn a_disabled_editor_tab_neither_shows_its_close_button_nor_closes() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        let tab = EditorTab {
            name: "lib.rs",
            icon: icon(),
            tint: Ink::Accent,
            selected: false,
            pane_chosen: true,
            dirty: false,
            conflict: false,
        };
        for on in [true, false] {
            let mut rect = Rect::NOTHING;
            let draw = |events: Vec<Event>, rect: &mut Rect, closed: &mut bool| {
                frame_ctx(&ctx, events, |ui| {
                    let shown = crate::layout::enabled(ui, on, |ui| editor_tab(ui, &tab)).inner;
                    *rect = shown.response.rect;
                    *closed |= shown.close;
                })
            };
            let mut closed = false;
            draw(Vec::new(), &mut rect, &mut closed);
            let close = egui::pos2(rect.right() - CONTROL_HEIGHT / 2.0, rect.center().y);
            draw(vec![Event::PointerMoved(close)], &mut rect, &mut closed);
            let hovered = draw(Vec::new(), &mut rect, &mut closed);
            assert_eq!(meshes(&hovered), if on { 2 } else { 1 }, "{} enabled {on}: the close button", theme.label());
            for event in click(close) {
                draw(vec![event], &mut rect, &mut closed);
            }
            assert_eq!(closed, on, "{} enabled {on}", theme.label());
        }
    }
}

/// Disabled, a section's header shows no actions under the pointer and does not fold.
#[test]
fn a_disabled_section_header_shows_no_actions_and_does_not_fold() {
    use std::cell::Cell;
    for on in [true, false] {
        let ctx = themed(false);
        let (folded, rect, acted) = (Cell::new(false), Cell::new(Rect::NOTHING), Cell::new(false));
        let draw = |events: Vec<Event>| {
            frame_ctx(&ctx, events, |ui| {
                crate::layout::enabled(ui, on, |ui| {
                    let mut now = folded.get();
                    rect.set(section_header(ui, "Outline", None, &mut now, |_| acted.set(true)).rect);
                    folded.set(now);
                });
            });
        };
        draw(Vec::new());
        let at = egui::pos2(rect.get().left() + 40.0, rect.get().center().y);
        draw(vec![Event::PointerMoved(at)]);
        draw(Vec::new());
        for event in click(at) {
            draw(vec![event]);
        }
        assert_eq!((acted.get(), folded.get()), (on, on), "enabled {on}");
    }
}

/// The solid colours of the lines `output` paints (egui's spinner is one).
fn line_colours(output: &egui::FullOutput) -> Vec<Color32> {
    crate::testing::shapes(&output.shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) => match path.stroke.color {
                egui::epaint::ColorMode::Solid(colour) => Some(colour),
                egui::epaint::ColorMode::UV(_) => None,
            },
            _ => None,
        })
        .collect()
}

/// A status bar's spinner is drawn in the ink its emphasis gives the bar's items (on the
/// accent while debugging), in every theme; it is a small icon's size, as tall as the bar's
/// items, and answers no click. In a disabled part under high contrast it takes the disabled
/// icon colour.
#[test]
fn a_status_spinner_takes_the_ink_of_the_bar_it_is_in() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        for (emphasis, ink) in [
            (StatusEmphasis::Plain, palette.text_muted),
            (StatusEmphasis::OnAccent, palette.on_accent),
            (StatusEmphasis::Accent, palette.on_accent),
        ] {
            let (mut spinner, mut item) = (Rect::NOTHING, Rect::NOTHING);
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                ui.horizontal(|ui| {
                    spinner = status_spinner(ui, emphasis).rect;
                    item = status_item(ui, None, "x", emphasis).rect;
                });
            });
            let label = theme.label();
            assert_eq!(line_colours(&output).first(), Some(&ink), "{label}: {emphasis:?}");
            assert_eq!(spinner.height(), item.height(), "{label}: as tall as an item");
            assert_eq!(spinner.width(), crate::look::ICON_SMALL + 2.0 * SPACE_XS, "{label}");
        }
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            crate::layout::enabled(ui, false, |ui| status_spinner(ui, StatusEmphasis::OnAccent));
        });
        if let Some(style) = palette.disabled_style() {
            assert_eq!(line_colours(&output).first(), Some(&style.icon), "{}: disabled", theme.label());
        }
    }
    let ctx = themed(false);
    frame_ctx(&ctx, Vec::new(), |ui| {
        assert!(!status_spinner(ui, StatusEmphasis::Plain).sense.senses_click());
    });
}

/// The foot's items stay at the activity bar's bottom, the first lowest, clear of the views
/// above them; in a bar with no room left they follow the views.
#[test]
fn an_activity_bar_s_foot_stays_at_its_bottom_and_covers_nothing() {
    for height in [400.0, 2.0 * ACTIVITY_SIZE + 10.0] {
        let ctx = themed(false);
        let mut rects = Vec::new();
        frame_ctx(&ctx, Vec::new(), |ui| {
            let bar = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ACTIVITY_SIZE, height));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                rects.push(activity_item(ui, icon(), "Explorer", None, true).rect);
                rects.push(activity_item(ui, icon(), "Search", None, false).rect);
                rects.push(activity_foot(ui, |ui| activity_item(ui, icon(), "Settings", None, false)).inner.rect);
            });
        });
        let (views, foot) = (rects[1], rects[2]);
        assert!(foot.top() >= views.bottom(), "{height}: over the views");
        assert_eq!((foot.left(), foot.width()), (views.left(), ACTIVITY_SIZE));
        if height > 3.0 * ACTIVITY_SIZE {
            assert_eq!(foot.bottom(), height);
        }
    }
}

/// Where the look is laid out for touch, rows and entries are tall enough for a finger in every theme, the texts
/// clear of the trailing control however long, and each clicked on its own.
#[test]
fn rows_and_entries_for_touch_are_tall_and_keep_their_parts_apart() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        Density::Touch.install(&ctx);
        let mut rects = [Rect::NOTHING; 3];
        let mut clicks = [0; 3];
        let mut scene = |ui: &mut Ui| {
            ui.set_width(170.0);
            let mut more = None;
            let row =
                detail_row(ui, (icon(), Ink::Muted), &"name ".repeat(20), Some(&"where ".repeat(20)), false, |ui| {
                    more = Some(crate::controls::IconAction::new(icon(), "More").show(ui));
                });
            let entry = MenuItem::new("Preferences").show(ui);
            for (at, response) in [Some(row), more, Some(entry)].into_iter().flatten().enumerate() {
                rects[at] = response.rect;
                clicks[at] += usize::from(response.clicked());
            }
        };
        let output = frame_ctx(&ctx, Vec::new(), &mut scene);
        for (text, rect) in painted_text(&output).into_iter().filter(|(text, _)| text != "Preferences") {
            assert!(rect.right() <= 170.0 - TOUCH_SIZE, "{text} {rect:?}");
        }
        frame_ctx(&ctx, Vec::new(), &mut scene);
        for x in [30.0, 150.0] {
            for event in click(egui::pos2(x, DETAIL_ROW_HEIGHT / 2.0)) {
                frame_ctx(&ctx, vec![event], &mut scene);
            }
        }
        assert_eq!(clicks, [1, 1, 0], "{}", theme.name());
        assert_eq!(rects[0].height(), DETAIL_ROW_HEIGHT);
        assert_eq!(rects[1].size(), egui::Vec2::splat(TOUCH_SIZE));
        assert_eq!(rects[2].height(), TOUCH_SIZE);
    }
}

/// With a finger, a row's and a section's actions and a tab's close button are there before
/// anything is over them; with a pointer they wait for it, as ever.
#[test]
fn what_a_pointer_shows_on_hover_is_always_there_for_a_finger() {
    for (density, shown) in [(Density::Pointer, false), (Density::Touch, true)] {
        let ctx = crate::testing::themed(false);
        density.install(&ctx);
        crate::testing::with_icons(&ctx);
        let mut seen = [false; 2];
        let mut closed = false;
        let mut tab_rect = Rect::NOTHING;
        let mut scene = |ui: &mut Ui| {
            section_header(ui, "Changes", None, &mut false, |_| seen[0] = true);
            TreeRow::new(icon(), Ink::Text, "a.rs").show(ui, |_, over| seen[1] = over);
            let drawn = EditorTab {
                name: "a.rs",
                icon: icon(),
                tint: Ink::Text,
                selected: false,
                pane_chosen: true,
                dirty: false,
                conflict: false,
            };
            let answered = editor_tab(ui, &drawn);
            tab_rect = answered.response.rect;
            closed |= answered.close;
        };
        frame_ctx(&ctx, Vec::new(), &mut scene);
        assert_eq!(tab_rect.height(), if shown { TOUCH_SIZE } else { TAB_HEIGHT });
        assert_eq!(seen, [shown; 2], "{density:?}");
    }
}

/// An activity on by itself keeps its ink whether its view is chosen or not, and is told from the
/// chosen one by the bar at its left.
#[test]
fn an_inked_activity_keeps_its_ink_chosen_or_not() {
    let shapes = |ink: Option<Ink>, active: bool| {
        let ctx = themed(false);
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            match ink {
                Some(ink) => activity_item_inked(ui, (icon(), ink), "Remote", active),
                None => activity_item(ui, icon(), "Remote", None, active),
            };
        });
        format!("{:?}", output.shapes)
    };
    for active in [false, true] {
        let plain = if active { Ink::Text } else { Ink::Muted };
        assert_eq!(shapes(Some(plain), active), shapes(None, active), "the bar's own inks");
        assert_ne!(shapes(Some(Ink::Accent), active), shapes(None, active));
    }
    assert_ne!(shapes(Some(Ink::Accent), true), shapes(Some(Ink::Accent), false), "the chosen one is marked");
}
