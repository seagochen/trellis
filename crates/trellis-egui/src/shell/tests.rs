//! The shell: the title bar's layout, the menu bar, the command centre, the workbench's parts,
//! split panes, the welcome page and the preferences window, each in both themes, disabled
//! where it can be, clicked and sized from the look.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use egui::{Event, Key, Pos2, Rect, Ui};

use super::*;
use crate::look::shell::{
    COMMAND_CENTRE_MAX_WIDTH, EDITOR_MIN_WIDTH, MENU_BAR_MENU_WIDTH, PANEL_HEIGHT, SIDE_BAR_MIN_WIDTH, SIDE_BAR_WIDTH,
    STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT, WELCOME_MAX_WIDTH, WINDOW_BUTTON_WIDTH,
};
use crate::look::{ACTIVITY_SIZE, Density, ROW_HEIGHT, SPACE_S, TAB_HEIGHT};
use crate::testing::icon;
use crate::testing::{click, frame_ctx, key, screen, themed};

/// One frame per event of `events` (a click is three), `add` drawing each.
fn frames(ctx: &egui::Context, events: Vec<Event>, add: impl Fn(&mut Ui)) {
    for event in events {
        frame_ctx(ctx, vec![event], &add);
    }
    frame_ctx(ctx, Vec::new(), &add);
}

/// The title bar lays out the program's parts the way each system has it, on any computer:
/// leading at the left after the room for macOS's buttons, trailing before the window's
/// buttons (where the bar draws them), the centre box in the middle; the whole bar is
/// registered, so a click on it does not dismiss a dialog in front.
#[test]
fn the_title_bar_places_the_program_s_parts_and_registers_the_whole_bar() {
    let _regions = title_bar::CAPTION_REGIONS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for theme in crate::look::Theme::ALL {
        for platform in title_bar::Platform::ALL {
            title_bar_on(theme, platform);
        }
    }
}

/// [`the_title_bar_places_the_program_s_parts_and_registers_the_whole_bar`] in `theme`, the way
/// `platform` has the bar.
fn title_bar_on(theme: crate::look::Theme, platform: title_bar::Platform) {
    let ctx = crate::testing::in_theme(theme);
    let placed: RefCell<HashMap<Slot, Rect>> = RefCell::new(HashMap::new());
    let bar = Cell::new(Rect::NOTHING);
    let draw = |ui: &mut Ui| {
        let shown = TitleBar::new("bar").centre().show_on(platform, ui, |ui, slot| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(60.0, ROW_HEIGHT), egui::Sense::click());
            placed.borrow_mut().insert(slot, if slot == Slot::Centre { ui.max_rect() } else { rect });
        });
        bar.set(shown.rect);
    };
    frame_ctx(&ctx, Vec::new(), draw);
    assert_eq!(bar.get().height(), TITLE_BAR_HEIGHT, "the look's height");
    let placed = placed.borrow().clone();
    let (leading, trailing, centre) = (placed[&Slot::Leading], placed[&Slot::Trailing], placed[&Slot::Centre]);
    let room = platform.leading_room();
    assert_eq!(leading.left(), bar.get().left() + room + SPACE_S, "{platform:?}: {leading:?}");
    let buttons = if platform.drawn() { 3.0 * WINDOW_BUTTON_WIDTH } else { 0.0 };
    assert_eq!(trailing.right(), bar.get().right() - buttons - SPACE_S, "{platform:?}: {trailing:?}");
    assert!(
        leading.right() < centre.left() && centre.right() < trailing.left(),
        "{platform:?}: {leading:?} {centre:?} {trailing:?}"
    );
    assert!((centre.center().x - screen().center().x).abs() < 1.0, "{platform:?}: centred: {centre:?}");
    assert!(centre.width() <= COMMAND_CENTRE_MAX_WIDTH);
    frames(&ctx, click(egui::pos2(300.0, 10.0)), draw);
    let input =
        egui::RawInput { screen_rect: Some(screen()), events: click(egui::pos2(300.0, 10.0)), ..Default::default() };
    let mut seen = false;
    let mut output = ctx.run_ui(input, |ui| {
        draw(ui);
        seen |= crate::window::clicked_on_bar(ui.ctx());
    });
    output.textures_delta.clear();
    assert!(seen, "{platform:?}: a click on the bar is the bar's");
}

/// A narrow bar leaves the centre box out rather than over the program's parts.
#[test]
fn a_narrow_bar_leaves_the_centre_out() {
    let bar = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, TITLE_BAR_HEIGHT));
    assert_eq!(title_bar::Slot::Centre, Slot::Centre);
    let ctx = themed(false);
    let mut asked = Vec::new();
    let input = egui::RawInput { screen_rect: Some(bar.expand2(egui::vec2(0.0, 200.0))), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        TitleBar::new("narrow").centre().show(ui, |ui, slot| {
            asked.push(slot);
            if slot == Slot::Leading {
                ui.allocate_exact_size(egui::vec2(250.0, ROW_HEIGHT), egui::Sense::hover());
            }
        });
    });
    output.textures_delta.clear();
    assert!(!asked.contains(&Slot::Centre), "{asked:?}");
    assert!(asked.contains(&Slot::Leading) && asked.contains(&Slot::Trailing));
}

/// A menu opens its entries on a click, at least the look's width; moving onto another name
/// while it is open opens that one; a disabled bar opens nothing.
#[test]
fn menus_open_on_a_click_and_follow_the_pointer_across_the_bar() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let names: RefCell<Vec<Rect>> = RefCell::new(Vec::new());
        let shown: RefCell<Vec<(&str, f32)>> = RefCell::new(Vec::new());
        let enabled = Cell::new(true);
        let draw = |ui: &mut Ui| {
            names.borrow_mut().clear();
            shown.borrow_mut().clear();
            crate::layout::enabled(ui, enabled.get(), |ui| {
                ui.horizontal(|ui| {
                    for name in ["File", "Edit"] {
                        let shown_menu = menu(ui, name, |ui| {
                            crate::nav::menu_item(ui, "Open");
                            ui.min_rect().width()
                        });
                        names.borrow_mut().push(shown_menu.response.rect);
                        if let Some(width) = shown_menu.inner {
                            shown.borrow_mut().push((name, width));
                        }
                    }
                });
            });
        };
        frame_ctx(&ctx, Vec::new(), draw);
        assert!(names.borrow().iter().all(|rect| rect.height() >= ROW_HEIGHT));
        let (file, edit) = (names.borrow()[0], names.borrow()[1]);
        frames(&ctx, click(file.center()), draw);
        assert_eq!(shown.borrow().len(), 1, "{shown:?}");
        assert_eq!(shown.borrow()[0].0, "File");
        assert!(shown.borrow()[0].1 >= MENU_BAR_MENU_WIDTH - 1.0, "{shown:?}");
        frames(&ctx, vec![Event::PointerMoved(edit.center())], draw);
        assert_eq!(shown.borrow().iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["Edit"]);
        egui::Popup::close_all(&ctx);
        enabled.set(false);
        frames(&ctx, click(file.center()), draw);
        assert!(shown.borrow().is_empty(), "disabled: {shown:?}");
    }
}

/// The colour a text shape of `shapes` that says `text` is seen in: its galley's own colour,
/// or the colour it is painted in where the galley left it to the painter.
fn text_ink(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Color32> {
    crate::testing::shapes(shapes).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(shown) if shown.galley.job.text == text => {
            let own =
                shown.galley.job.sections.first().map_or(egui::Color32::PLACEHOLDER, |section| section.format.color);
            Some(if own == egui::Color32::PLACEHOLDER { shown.fallback_color } else { own })
        }
        _ => None,
    })
}

/// A menu bar's name rests muted and lights up under the pointer, in every theme.
#[test]
fn a_menu_bar_name_rests_muted_and_lights_under_the_pointer() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let palette = theme.palette();
        let rect = Cell::new(Rect::NOTHING);
        let draw = |ui: &mut Ui| rect.set(menu_bar_item(ui, "View").rect);
        let rest = frame_ctx(&ctx, Vec::new(), draw);
        assert_eq!(text_ink(&rest.shapes, "View"), Some(palette.text_muted), "{}: at rest", theme.name());
        frame_ctx(&ctx, vec![Event::PointerMoved(rect.get().center())], draw);
        let lit = frame_ctx(&ctx, Vec::new(), draw);
        assert_eq!(text_ink(&lit.shapes, "View"), Some(palette.text), "{}: under the pointer", theme.name());
    }
}

/// The command centre is as wide as asked and a row high, read out by its text, and clicks.
#[test]
fn the_command_centre_is_sized_from_the_look_and_clicks() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let rect = Cell::new(Rect::NOTHING);
        let clicked = Cell::new(false);
        let draw = |ui: &mut Ui| {
            let response = command_centre(ui, icon(), "project", 300.0);
            rect.set(response.rect);
            clicked.set(clicked.get() || response.clicked());
        };
        frame_ctx(&ctx, Vec::new(), draw);
        assert_eq!(rect.get().size(), egui::vec2(300.0, ROW_HEIGHT));
        frames(&ctx, click(rect.get().center()), draw);
        assert!(clicked.get());
    }
}

/// A command centre whose click opens a quick pick over `pages`, as a program has it: in
/// `ctx`, one frame per event of `events`; the page taken, if one was.
struct CommandCentre {
    pick: RefCell<Option<crate::data::QuickPick>>,
    taken: Cell<Option<&'static str>>,
    at: Cell<Rect>,
}

impl CommandCentre {
    /// The pages the quick pick lists.
    const PAGES: [&'static str; 3] = ["Look", "Data", "Annotate"];

    fn new() -> Self {
        Self { pick: RefCell::new(None), taken: Cell::new(None), at: Cell::new(Rect::NOTHING) }
    }

    /// A frame: the box, and the quick pick while open.
    fn draw(&self, ui: &mut Ui) {
        use crate::data::{QuickAnswer, QuickPick, QuickPopup, fuzzy_score, pick_rows};
        let response = command_centre(ui, icon(), "project", 300.0);
        self.at.set(response.rect);
        if response.clicked() {
            *self.pick.borrow_mut() = Some(QuickPick::with_text(""));
        }
        let mut open = self.pick.borrow_mut();
        let Some(pick) = open.as_mut() else { return };
        let shown: Vec<&'static str> =
            Self::PAGES.into_iter().filter(|page| fuzzy_score(page, &pick.text).is_some()).collect();
        let popup = QuickPopup { id: egui::Id::new("pages"), area: screen(), hint: "Go to a page" };
        let answer = pick.show(ui, popup, shown.len(), |ui, selected, moved| {
            pick_rows(ui, &shown, selected, moved, "No page", |ui, page, lit| {
                Some(crate::nav::quick_row(ui, None, page, None, None, lit))
            })
        });
        match answer {
            QuickAnswer::Open => {}
            QuickAnswer::Closed => *open = None,
            QuickAnswer::Chosen(at) => {
                self.taken.set(shown.get(at).copied());
                *open = None;
            }
        }
    }
}

/// Opened by a click on the command centre, the quick pick's field has the keyboard in
/// every theme: what is typed filters the pages, and Enter takes the page filtered to, not
/// the first of all.
#[test]
fn the_command_centre_s_quick_pick_takes_what_is_typed() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let centre = CommandCentre::new();
        let draw = |ui: &mut Ui| centre.draw(ui);
        frame_ctx(&ctx, Vec::new(), draw);
        frames(&ctx, click(centre.at.get().center()), draw);
        assert!(centre.pick.borrow().is_some(), "{}: open", theme.name());
        frames(&ctx, vec![Event::Text("anno".to_owned())], draw);
        let typed = centre.pick.borrow().as_ref().map(|pick| pick.text.clone());
        assert_eq!(typed.as_deref(), Some("anno"), "{}: the field takes the typing", theme.name());
        frames(&ctx, vec![key(Key::Enter)], draw);
        assert_eq!(centre.taken.get(), Some("Annotate"), "{}: Enter takes the page filtered to", theme.name());
    }
}

/// `actual` is `expected` give or take what a panel's separator line takes (two points under
/// high contrast).
fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() <= crate::look::LINE_WIDTH_HIGH, "{actual} is not {expected}");
}

/// Laid out for touch, a bar that would leave the text too narrow covers the editing area and the
/// panel; in a wider window it is beside them, and a pointer's workbench never changes.
#[test]
fn a_bar_too_wide_for_a_touch_window_covers_the_text_instead_of_squeezing_it() {
    use crate::look::shell::{AUXILIARY_WIDTH, EDITOR_TOUCH_WIDTH, SIDE_BAR_WIDTH};
    for (density, width, covered) in [
        (Density::Touch, 1180.0, false),
        (Density::Touch, 744.0, false),
        (Density::Touch, 590.0, true),
        (Density::Touch, 320.0, true),
        (Density::Pointer, 320.0, false),
    ] {
        let ctx = themed(false);
        density.install(&ctx);
        let size = egui::vec2(width, 600.0);
        let bench = Workbench::new("touch").activity_bar().side_bar(SideWidth::Dragged).panel(PanelShape::Open);
        workbench_frame(&ctx, size, &bench);
        let parts = workbench_frame(&ctx, size, &bench);
        assert_eq!(parts.contains_key(&Part::Editor), !covered, "{density:?} {width}");
        assert_eq!(parts.contains_key(&Part::Panel), !covered);
        let side = parts[&Part::Side];
        if covered {
            assert_eq!((side.left(), side.right()), (crate::look::ACTIVITY_SIZE, width));
        } else if density.is_touch() {
            assert!(parts[&Part::Editor].width() >= EDITOR_TOUCH_WIDTH - 2.0, "{width}: {parts:?}");
        }
        crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
            for (part, least) in [(Part::Side, SIDE_BAR_WIDTH), (Part::Auxiliary, AUXILIARY_WIDTH)] {
                let just = least + crate::look::ACTIVITY_SIZE + EDITOR_TOUCH_WIDTH;
                ui.set_max_width(just);
                assert!(!bench.covers(ui, part));
                ui.set_max_width(just - 1.0);
                assert_eq!(bench.covers(ui, part), density.is_touch());
                ui.set_max_width(1000.0);
            }
            assert!(!bench.covers(ui, Part::Editor));
        });
        // Without the bar the text has the window.
        let bench = Workbench::new("touch").activity_bar().panel(PanelShape::Open);
        assert!(workbench_frame(&ctx, size, &bench).contains_key(&Part::Editor));
    }
}

/// The status bar keeps its height laid out for touch, and so do the rows in it.
#[test]
fn a_touch_status_bar_s_items_are_as_high_as_the_bar() {
    let ctx = themed(false);
    Density::Touch.install(&ctx);
    let mut item = Rect::NOTHING;
    for _ in 0..2 {
        frame_ctx(&ctx, Vec::new(), |ui| {
            Workbench::new("touch").status_bar(StatusTone::Plain).show(ui, |ui, part| {
                if part == Part::Status {
                    ui.horizontal(|ui| {
                        item = crate::nav::status_item(ui, None, "Ln 1", crate::nav::StatusEmphasis::Plain).rect;
                    });
                }
            });
        });
    }
    assert!(item.height() <= STATUS_BAR_HEIGHT && item.bottom() <= screen().bottom(), "{item:?}");
}

/// What each part of a workbench was given this frame.
fn workbench_frame(ctx: &egui::Context, size: egui::Vec2, bench: &Workbench) -> HashMap<Part, Rect> {
    let mut parts = HashMap::new();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        bench.clone().show(ui, |ui, part| {
            parts.insert(part, ui.max_rect());
        });
    });
    output.textures_delta.clear();
    parts
}

/// The parts go where the workbench puts them, at the look's sizes, and only the parts shown
/// are drawn.
#[test]
fn the_workbench_places_its_parts_at_the_look_s_sizes() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let bench = Workbench::new("bench")
            .status_bar(StatusTone::Plain)
            .activity_bar()
            .side_bar(SideWidth::Dragged)
            .auxiliary_bar()
            .panel(PanelShape::Open);
        let size = egui::vec2(1200.0, 800.0);
        workbench_frame(&ctx, size, &bench);
        let parts = workbench_frame(&ctx, size, &bench);
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[&Part::Status].height(), STATUS_BAR_HEIGHT);
        assert_eq!(parts[&Part::Status].bottom(), 800.0);
        near(parts[&Part::Activity].width(), ACTIVITY_SIZE);
        assert!(parts[&Part::Activity].bottom() <= parts[&Part::Status].top());
        near(parts[&Part::Side].left(), ACTIVITY_SIZE);
        assert!(
            (parts[&Part::Side].width() - SIDE_BAR_WIDTH).abs() <= crate::look::LINE_WIDTH_HIGH,
            "{:?}",
            parts[&Part::Side]
        );
        assert!(parts[&Part::Auxiliary].right() > 1180.0, "at the right, in egui's panel frame");
        let (panel, editor) = (parts[&Part::Panel], parts[&Part::Editor]);
        assert!(panel.top() > editor.bottom(), "the editing area leaves the panel's edge to drag");
        assert!(editor.left() >= parts[&Part::Side].right() && editor.right() <= parts[&Part::Auxiliary].left());
        assert!(panel.height() <= PANEL_HEIGHT && panel.height() > PANEL_HEIGHT - 20.0, "{panel:?}");
        assert_eq!(bench.id(Part::Side), egui::Id::new("bench").with(Part::Side));
        assert_ne!(bench.id(Part::Side), bench.id(Part::Auxiliary));

        let alone = workbench_frame(&ctx, size, &Workbench::new("alone"));
        assert_eq!(alone.keys().copied().collect::<Vec<_>>(), [Part::Editor]);
        assert_eq!(alone[&Part::Editor], Rect::from_min_size(Pos2::ZERO, size));
    }
}

/// A side bar dragged keeps the editing area's least width in a narrow window; a fixed one is
/// as wide as asked.
#[test]
fn a_side_bar_leaves_the_editing_area_room_or_keeps_its_width() {
    let ctx = themed(false);
    let bench = Workbench::new("narrow").activity_bar().side_bar(SideWidth::Dragged);
    for _ in 0..3 {
        workbench_frame(&ctx, egui::vec2(240.0, 600.0), &bench);
    }
    let parts = workbench_frame(&ctx, egui::vec2(240.0, 600.0), &bench);
    assert!(parts[&Part::Side].right() <= 240.0 - EDITOR_MIN_WIDTH + 1.0, "{:?}", parts[&Part::Side]);
    const { assert!(SIDE_BAR_MIN_WIDTH > 240.0 - EDITOR_MIN_WIDTH - ACTIVITY_SIZE, "the least gives way") };
    let fixed = Workbench::new("fixed").side_bar(SideWidth::Fixed(216.0));
    let parts = workbench_frame(&ctx, egui::vec2(800.0, 600.0), &fixed);
    near(parts[&Part::Side].width(), 216.0);
    near(parts[&Part::Editor].left(), 216.0);
}

/// An auxiliary bar dragged, like the side bar, leaves the editing area its least width in a
/// narrow window, beside an activity and a side bar.
#[test]
fn an_auxiliary_bar_leaves_the_editing_area_room() {
    let ctx = themed(false);
    for width in [1000.0, 700.0, 600.0, 400.0] {
        let bench = Workbench::new(format!("aux-{width}")).activity_bar().side_bar(SideWidth::Dragged).auxiliary_bar();
        let size = egui::vec2(width, 600.0);
        for _ in 0..3 {
            workbench_frame(&ctx, size, &bench);
        }
        let parts = workbench_frame(&ctx, size, &bench);
        let editor = parts[&Part::Editor];
        assert!(editor.width() >= EDITOR_MIN_WIDTH - 1.0, "window {width}: editor {editor:?}, parts {parts:?}");
    }
}

/// Folded, the panel is its tab row; maximized, all but a tab row of the editing area; neither
/// takes the editing area's bottom edge.
#[test]
fn the_panel_folds_to_its_tab_row_and_maximizes_to_all_but_one() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let size = egui::vec2(1000.0, 700.0);
        let folded = workbench_frame(&ctx, size, &Workbench::new("p").panel(PanelShape::Folded));
        let maximized = workbench_frame(&ctx, size, &Workbench::new("p").panel(PanelShape::Maximized));
        let margin = crate::look::shell::PANEL_MARGIN;
        near(folded[&Part::Panel].height(), TAB_HEIGHT - f32::from(margin.top + margin.bottom));
        near(folded[&Part::Editor].bottom(), 700.0 - TAB_HEIGHT);
        near(maximized[&Part::Editor].height(), TAB_HEIGHT);
        let accented = Workbench::new("a").status_bar(StatusTone::Accent);
        assert_eq!(workbench_frame(&ctx, size, &accented)[&Part::Status].height(), STATUS_BAR_HEIGHT);
    }
}

/// The lowest floating message, a toast, stands clear of a workbench's status bar by the gap
/// that parts two messages.
#[test]
fn the_lowest_floating_message_stands_clear_of_the_status_bar() {
    use crate::feedback::{Floor, Toast, bottom_message};
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let bench = Workbench::new("bench").status_bar(StatusTone::Plain);
        let (mut status, mut message) = (Rect::NOTHING, Rect::NOTHING);
        for _ in 0..3 {
            frame_ctx(&ctx, Vec::new(), |ui| {
                bench.clone().show(ui, |ui, part| {
                    if part == Part::Status {
                        status = ui.max_rect();
                    }
                });
                message = bottom_message(ui.ctx(), Floor::Status, false, |ui| {
                    Toast::new(crate::look::Tone::Muted, "Copying").show(ui, |_| ());
                    ui.min_rect()
                });
            });
        }
        assert_eq!(status.bottom(), screen().bottom());
        assert!(message.bottom() + crate::look::FLOOR_GAP <= status.top() + 0.5, "{message:?} over {status:?}");
    }
}

/// Split panes: their places in order, the press's pane read before drawing, one pane drawn in
/// the area itself.
#[test]
fn panes_are_laid_out_and_a_press_chooses_one() {
    let area = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(401.0, 301.0));
    assert_eq!(Split::One.rects(area, 1.0), [area]);
    let two = Split::Two.rects(area, 1.0);
    assert_eq!((two[0].width(), two[1].left()), (200.0, 201.0));
    let four = Split::Four.rects(area, 1.0);
    assert_eq!((four.len(), four[2].top(), four[3].left()), (4, 151.0, 201.0));
    assert_eq!(
        (Split::from_panes(4), Split::from_panes(3), Split::Four.panes()),
        (Some(Split::Four), None, MOST_PANES)
    );
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let pressed: Cell<Option<usize>> = Cell::new(None);
        let drawn: RefCell<Vec<(usize, Rect)>> = RefCell::new(Vec::new());
        let draw = |ui: &mut Ui| {
            let panes = Panes::new(ui, Split::Two);
            pressed.set(pressed.get().or(panes.pressed()));
            drawn.borrow_mut().clear();
            panes.show(ui, |ui, pane| drawn.borrow_mut().push((pane, ui.max_rect())));
        };
        frames(&ctx, click(egui::pos2(800.0, 300.0)), draw);
        assert_eq!(pressed.get(), Some(1));
        let drawn = drawn.borrow();
        assert_eq!(drawn.len(), 2);
        let width = theme.palette().line_width();
        assert_eq!(drawn[1].1.left() - drawn[0].1.right(), width, "the gap is the line, bold under high contrast");
        let mut one = Vec::new();
        frame_ctx(&ctx, Vec::new(), |ui| {
            Panes::new(ui, Split::One).show(ui, |ui, pane| one.push((pane, ui.max_rect())))
        });
        assert_eq!(one, [(0, screen())]);
    }
}

/// A press inside a dialog that lies over the panes is the dialog's: it chooses no pane, so
/// the dialog's action works on the pane that was active.
#[test]
fn a_press_on_a_dialog_over_the_panes_chooses_no_pane() {
    let ctx = themed(false);
    let pressed: Cell<Option<usize>> = Cell::new(None);
    let dialog = Cell::new(Rect::NOTHING);
    let draw = |ui: &mut Ui| {
        let panes = Panes::new(ui, Split::Two);
        pressed.set(pressed.get().or(panes.pressed()));
        crate::dialog::Dialog::new(egui::Id::new("over-panes"), "Dialog").show(ui.ctx(), |d| {
            d.body(|ui| ui.allocate_space(egui::vec2(400.0, 200.0)));
        });
        dialog.set(ui.ctx().memory(|memory| memory.area_rect(egui::Id::new("over-panes"))).unwrap_or(Rect::NOTHING));
    };
    frames(&ctx, Vec::new(), draw);
    frame_ctx(&ctx, Vec::new(), draw);
    // Inside the dialog, over the right pane (the line between them is the screen's middle).
    let at = egui::pos2(dialog.get().right() - 20.0, dialog.get().center().y);
    assert!(at.x > screen().center().x && dialog.get().contains(at), "{:?}", dialog.get());
    frames(&ctx, click(at), draw);
    assert_eq!(pressed.get(), None, "the dialog took the press");
    // On the backdrop beside it, the press is the modal's too.
    frames(&ctx, click(egui::pos2(screen().right() - 5.0, 5.0)), draw);
    assert_eq!(pressed.get(), None, "the backdrop took the press");
}

/// Escape with a dialog over the preferences window closes the dialog, the top one, and
/// leaves the window open.
#[test]
fn escape_closes_a_dialog_over_the_preferences_window_not_the_window() {
    let ctx = themed(false);
    let open = Cell::new(true);
    let asking = Cell::new(true);
    let draw = |ui: &mut Ui| {
        let mut shown = open.get();
        preferences::window(ui.ctx(), "prefs", "Preferences", &mut shown, |ui| {
            ui.label("settings");
        });
        open.set(shown);
        if asking.get() {
            let shown = crate::dialog::Dialog::new(egui::Id::new("reset"), "Reset all?")
                .show(ui.ctx(), |d| d.body(|ui| ui.label("sure?")));
            asking.set(!shown.cancelled);
        }
    };
    frames(&ctx, Vec::new(), draw);
    frame_ctx(&ctx, vec![key(Key::Escape)], draw);
    assert_eq!((open.get(), asking.get()), (true, false), "the dialog closed, the window stayed");
    frame_ctx(&ctx, Vec::new(), draw);
    frame_ctx(&ctx, vec![key(Key::Escape)], draw);
    assert!(!open.get(), "with the dialog gone, Escape closes the window");
}

/// The welcome page's column, its links (inert when disabled) and its recent list (five, then
/// a menu of every entry; a note when there are none).
#[test]
fn the_welcome_page_lists_links_and_recent_entries() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let starts = [
            welcome::Start { icon: icon(), label: "Open".into(), hint: None, enabled: true },
            welcome::Start { icon: icon(), label: "Run".into(), hint: Some("why".into()), enabled: false },
        ];
        let entries: Vec<welcome::Recent> = (0..7)
            .map(|at| welcome::Recent {
                name: format!("f{at}"),
                place: "dir".into(),
                hint: None,
                full: format!("dir/f{at}"),
            })
            .collect();
        let mut column = Rect::NOTHING;
        let mut started: Option<usize> = None;
        let mut recent: Option<usize> = None;
        let mut rows = Vec::new();
        let mut draw = |ui: &mut Ui| {
            welcome::page(ui, "welcome", 0.2, |ui| {
                column = ui.max_rect();
                welcome::heading(ui, "Editor", "Edit code");
                welcome::section(ui, "Start");
                ui.spacing_mut().item_spacing.y = 0.0;
                started = started.or(welcome::start_list(ui, &starts));
                let top = ui.cursor().top();
                recent = recent.or(welcome::recent_list(ui, &entries, "none", Some((icon(), "More"))));
                rows.push(ui.cursor().top() - top);
            });
        };
        frame_ctx(&ctx, Vec::new(), &mut draw);
        assert!(column.width() <= WELCOME_MAX_WIDTH);
        let shown = rows.pop().expect("the welcome page was drawn");
        assert_eq!(shown, ROW_HEIGHT * (welcome::RECENT_SHOWN as f32 + 1.0), "five and More");
        let mut none = 0;
        frame_ctx(&ctx, Vec::new(), |ui| {
            let top = ui.cursor().top();
            assert_eq!(welcome::recent_list(ui, &[], "none", None), None);
            none = (ui.cursor().top() - top) as i32;
        });
        assert!(none > 0, "the note shows");
    }
}

/// Following a start link gives its index; a disabled one gives nothing.
#[test]
fn a_start_link_is_followed_unless_disabled() {
    for enabled in [true, false] {
        let ctx = themed(false);
        let starts = [welcome::Start { icon: icon(), label: "Open folder".into(), hint: None, enabled }];
        let rect = Cell::new(Rect::NOTHING);
        let chosen: Cell<Option<usize>> = Cell::new(None);
        let draw = |ui: &mut Ui| {
            chosen.set(chosen.get().or(welcome::start_list(ui, &starts)));
            rect.set(ui.min_rect());
        };
        frame_ctx(&ctx, Vec::new(), draw);
        assert_eq!(rect.get().height(), ROW_HEIGHT);
        frames(&ctx, click(rect.get().center()), draw);
        assert_eq!(chosen.get(), enabled.then_some(0), "enabled: {enabled}");
    }
}

/// A start link disabled with its `Ui` still says its hint on hover: why it cannot be
/// followed.
#[test]
fn a_disabled_link_still_says_its_hint() {
    use egui_kittest::kittest::Queryable;
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 80.0)).build_ui(|ui| {
        crate::layout::enabled(ui, false, |ui| welcome::link(ui, icon(), "Connect", Some("No server saved")));
    });
    harness.ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    harness.get_by_label("Connect").hover();
    harness.run_steps(3);
    let said = harness
        .output()
        .shapes
        .iter()
        .any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "No server saved"));
    assert!(said, "the hint shows over the disabled link");
}

/// The preferences window keeps its toggles on one line, stays open, and Escape closes it.
#[test]
fn the_preferences_window_closes_on_escape() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let bounds = Cell::new(Rect::NOTHING);
        let on = Cell::new(true);
        let open = Cell::new(true);
        let draw = |ui: &mut Ui| {
            let mut kept = open.get();
            preferences::window(ui.ctx(), "prefs", "Preferences", &mut kept, |ui| {
                let mut value = on.get();
                crate::controls::toggle(ui, &mut value, "Semantic Completion");
                on.set(value);
                bounds.set(ui.min_rect());
            });
            open.set(kept);
        };
        frame_ctx(&ctx, Vec::new(), draw);
        assert!(open.get());
        let shown = bounds.get();
        assert!(shown.width() > 80.0);
        assert!(shown.height() <= crate::look::CONTROL_HEIGHT * 2.0, "{shown:?}");
        frame_ctx(&ctx, vec![key(Key::Escape)], draw);
        assert!(!open.get(), "Escape closes it");
    }
}

/// The preferences window's close button and Escape both set `open` to false; shut, it is
/// not drawn.
#[test]
fn the_preferences_window_s_close_button_and_escape_set_open_to_false() {
    use egui_kittest::kittest::Queryable;
    for by_button in [true, false] {
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 600.0)).build_ui_state(
            |ui, open: &mut bool| {
                preferences::window(ui.ctx(), "prefs", "Preferences", open, |ui| {
                    ui.label("settings");
                });
            },
            true,
        );
        harness.run();
        assert!(harness.query_by_label("settings").is_some(), "open at first");
        if by_button {
            harness.get_by_label(&crate::words().text("trellis-close")).click();
        } else {
            harness.key_press(Key::Escape);
        }
        harness.run();
        assert!(!harness.state(), "closed by the button: {by_button}");
        assert!(harness.query_by_label("settings").is_none(), "shut, it is not drawn");
    }
}

/// Drawn in place, the preferences window stays in the page's column (no floating window of
/// its own) and fits a narrow one.
#[test]
fn the_preferences_window_drawn_in_place_stays_in_its_column() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let column = Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(300.0, 400.0));
        let drawn = Cell::new(Rect::NOTHING);
        let closed = Cell::new(false);
        let draw = |ui: &mut Ui| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(column));
            let close = preferences::inline(&mut child, "Preferences", |ui| {
                let mut value = true;
                crate::controls::toggle(ui, &mut value, "Semantic Completion");
            });
            closed.set(close.clicked());
            drawn.set(child.min_rect());
        };
        frame_ctx(&ctx, Vec::new(), draw);
        frame_ctx(&ctx, Vec::new(), draw);
        let shown = drawn.get();
        assert!(column.expand(0.5).contains_rect(shown), "{shown:?} in {column:?}");
        assert!(shown.width() > 200.0, "{shown:?}");
        assert!(shown.height() < crate::look::shell::PREFERENCES_SIZE / 2.0, "as tall as its settings: {shown:?}");
        assert!(ctx.memory(|memory| memory.area_rect(egui::Id::new("Preferences"))).is_none(), "no window");
        assert!(!closed.get(), "not closed unless its × is clicked");
    }
}

/// The preferences window cannot be folded to its title, and is as tall as its settings, not
/// the look's whole size.
#[test]
fn the_preferences_window_fits_its_settings_and_does_not_fold() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let draw = |ui: &mut Ui| {
            preferences::window(ui.ctx(), "prefs", "Preferences", &mut true, |ui| {
                let mut value = true;
                crate::controls::toggle(ui, &mut value, "Semantic Completion");
            });
        };
        let mut output = frame_ctx(&ctx, Vec::new(), draw);
        for _ in 0..2 {
            output = frame_ctx(&ctx, Vec::new(), draw);
        }
        let window =
            ctx.memory(|memory| memory.area_rect(egui::Id::new("prefs"))).expect("the preferences window was shown");
        assert!(window.height() < crate::look::shell::PREFERENCES_SIZE / 2.0, "{window:?}");
        // egui's fold button is a filled triangle: a closed path of three points.
        let triangle = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Path(path) if path.closed && path.points.len() == 3)
                && window.contains_rect(shape.shape.visual_bounding_rect())
        });
        assert!(!triangle, "no ▼ to fold the window");
    }
}
