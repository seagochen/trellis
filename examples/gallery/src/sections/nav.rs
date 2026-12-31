//! Navigation: tab bars, panel and editor tabs, segments and steps, a side navigation's rows,
//! tree rows and quick input's rows, menu entries, and the items of activity and status bars.

use egui::{Frame, Ui};
use trellis::egui::controls;
use trellis::egui::icons::Icon;
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Ink, Tone};
use trellis::egui::nav::{self, EditorTab, MenuItem, StatusEmphasis, TreeRow};
use trellis::egui::shell::{Part, StatusTone, Workbench};
use trellis::egui::text::Shorten;

use super::{boxed, caption, group};

/// What the page's navigation holds.
pub struct State {
    tab: usize,
    segment: usize,
    step: usize,
    page: usize,
    folded: bool,
    open_folder: bool,
    chosen_row: usize,
    editing: String,
    grid: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tab: 0,
            segment: 1,
            step: 1,
            page: 1,
            folded: false,
            open_folder: true,
            chosen_row: 2,
            editing: "untitled.rs".to_string(),
            grid: true,
        }
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Tabs, segments and steps", |ui| tabs(ui, state));
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(tokens::NAV_WIDTH + tokens::SPACE_XL);
            group(ui, "Side navigation", |ui| side(ui, state));
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            ui.set_width(tokens::shell::SIDE_BAR_WIDTH + tokens::SPACE_XL);
            group(ui, "Tree rows", |ui| tree(ui, state));
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            ui.set_width(tokens::shell::MENU_BAR_MENU_WIDTH + tokens::SPACE_XL);
            group(ui, "Menu entries", |ui| menu(ui, state));
        });
    });
    group(ui, "Activity and status bars", bars);
}

/// A tab bar, panel tabs, editor tabs, a segmented control and steps.
fn tabs(ui: &mut Ui, state: &mut State) {
    let pages = [(0, "Overview"), (1, "Images"), (2, "Classes"), (3, "Runs")];
    nav::tab_bar(ui, &mut state.tab, pages);
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        for (at, (label, count)) in
            [("Problems", Some(3)), ("Output", None), ("Terminal", None)].into_iter().enumerate()
        {
            if nav::tab(ui, label, count, state.page == at).clicked() {
                state.page = at;
            }
        }
    });
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let tabs = [("main.rs", true, false, false), ("lib.rs", false, true, false), ("theme.rs", false, false, true)];
        for (name, selected, dirty, conflict) in tabs {
            let tab = EditorTab {
                name,
                icon: Icon::FileCode.into(),
                tint: Ink::Accent,
                selected,
                pane_chosen: true,
                dirty,
                conflict,
            };
            nav::editor_tab(ui, &tab);
        }
    });
    caption(ui, "Editor tabs: shown, with changes not saved (the dot), changed elsewhere too (danger).");
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        nav::segmented(ui, &mut state.segment, [(0, "List"), (1, "Grid"), (2, "Board")]);
        ui.add_space(tokens::SPACE_XL);
        let steps = [(0, "Source"), (1, "Classes"), (2, "Split"), (3, "Review")];
        let at = state.step;
        nav::steps(ui, state.step, &steps, |step| step > at);
        if controls::Button::new("Next step").compact().show(ui).clicked() {
            state.step = (state.step + 1) % steps.len();
        }
    });
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        let options = [
            nav::Segment::new(0, "List"),
            nav::Segment::new(1, "Grid"),
            nav::Segment::new(2, "Board").disabled("A board needs classes first"),
        ];
        nav::segmented(ui, &mut state.segment, options);
        caption(ui, "One segment disabled alone, saying why on hover.");
    });
}

/// A side navigation's group and items, a part's titles (a part's name abbreviated, a
/// project's elided) and a section header.
fn side(ui: &mut Ui, state: &mut State) {
    nav::part_title(ui, "EXPLORER", Shorten::Abbreviate, |ui| {
        controls::icon_action(ui, Icon::NewFile, "New file");
        controls::icon_action(ui, Icon::CollapseAll, "Collapse all");
    });
    nav::part_title(ui, "Survey of the northern coastline", Shorten::Elide, |ui| {
        controls::icon_action(ui, Icon::CollapseAll, "Collapse all");
    });
    nav::section_header(ui, "Open editors", Some("2 open"), &mut state.folded, |ui| {
        controls::icon_action(ui, Icon::ClearAll, "Close all");
    });
    if nav::nav_group(ui, "Project", 3, state.folded).clicked() {
        state.folded = !state.folded;
    }
    if !state.folded {
        for (at, (icon, label)) in
            [(Icon::Dashboard, "Overview"), (Icon::ImageStack, "Images"), (Icon::Tags, "Classes")]
                .into_iter()
                .enumerate()
        {
            if nav::nav_item(ui, icon, label, state.chosen_row == at).clicked() {
                state.chosen_row = at;
            }
        }
    }
}

/// Tree rows: a folder, files chosen, muted and in conflict, one loading, one being renamed,
/// and quick input's rows.
fn tree(ui: &mut Ui, state: &mut State) {
    let row = |depth, twistie, icon: Icon, text, tone, detail, selected| {
        TreeRow::new(icon, Ink::Muted, text)
            .depth(depth)
            .twistie(twistie)
            .tone(tone)
            .detail(detail)
            .selected(selected)
            .focused(true)
    };
    if row(0, Some(state.open_folder), Icon::Folder, "src", None, None, false).show(ui, |_, _| {}).clicked() {
        state.open_folder = !state.open_folder;
    }
    if state.open_folder {
        row(1, None, Icon::FileCode, "main.rs", None, None, true).show(ui, |_, _| {});
        row(1, None, Icon::FileCode, "lib.rs", Some(Tone::Danger), Some("conflict"), false).show(ui, |_, _| {});
        row(1, None, Icon::FileText, "target", Some(Tone::Muted), Some("ignored"), false).show(ui, |_, _| {});
        nav::rows::tree_loading_row(ui, 1);
        nav::rows::tree_row_editing(ui, &row(1, None, Icon::NewFile, "", None, None, false), &mut state.editing, false);
    }
    ui.add_space(tokens::SPACE_S);
    caption(ui, "Quick input's rows:");
    let tint = Ink::Muted;
    nav::quick_row(ui, Some((Icon::File.into(), tint)), "main.rs", Some("src"), None, true);
    nav::quick_row(ui, Some((Icon::Settings.into(), tint)), "Preferences", None, Some("Ctrl+,"), false);
    nav::quick_row(ui, None, "Go to line…", None, Some("Ctrl+G"), false);
    ui.add_space(tokens::SPACE_S);
    caption(ui, "Rows of two lines, tall enough for a finger, with an action:");
    for (name, place, selected) in
        [("GPU server", "me@gpu.example.org:22", true), ("Lab", "lab.example.org:2222", false)]
    {
        nav::detail_row(ui, (Icon::Server.into(), tint), name, Some(place), selected, |ui| {
            controls::IconAction::new(Icon::More, "More").tooltip().show(ui);
        });
    }
}

/// A menu as its popup shows it: a heading, items with keys, checked, disabled and dangerous,
/// a submenu and separators.
fn menu(ui: &mut Ui, state: &mut State) {
    layout::framed(ui, Frame::menu(ui.style()), |ui| {
        ui.set_width(tokens::shell::MENU_BAR_MENU_WIDTH);
        nav::menu_heading(ui, "File");
        MenuItem::new("New project…").keys("Ctrl+N").show(ui);
        MenuItem::new("Open…").keys("Ctrl+O").show(ui);
        nav::submenu_item(ui, "Open recent", |ui| {
            nav::menu_item(ui, "street-scenes");
            nav::menu_item(ui, "warehouse");
        });
        nav::menu_separator(ui);
        if MenuItem::new("Show grid").checked(state.grid).show(ui).clicked() {
            state.grid = !state.grid;
        }
        layout::enabled(ui, false, |ui| MenuItem::new("Export…").show(ui));
        nav::menu_separator(ui);
        nav::danger_menu_item(ui, "Delete project");
    });
}

/// The height of a bars' example: an activity bar of four items over a status bar.
const BARS_HEIGHT: f32 = 4.0 * tokens::ACTIVITY_SIZE + tokens::shell::STATUS_BAR_HEIGHT;

/// An activity bar's items and a status bar's in each emphasis, each in its bar: a workbench
/// with a plain status bar (Plain items, an Accent one), and one with an accent status bar
/// (OnAccent items), side by side; work in progress (a status spinner) in each.
fn bars(ui: &mut Ui) {
    ui.columns(2, |columns| {
        if let [plain, accent] = columns {
            caption(plain, "StatusTone::Plain: Plain items, and Accent (the remote indicator).");
            boxed(plain, BARS_HEIGHT, |ui| {
                Workbench::new("gallery-nav-plain").status_bar(StatusTone::Plain).activity_bar().show(
                    ui,
                    |ui, part| match part {
                        Part::Activity => {
                            nav::activity_item(ui, Icon::Files, "Explorer", None, true);
                            nav::activity_item(ui, Icon::Search, "Search", None, false);
                            nav::activity_item(ui, Icon::SourceControl, "Source control", Some(3), false);
                            nav::activity_item_inked(ui, (Icon::Remote.into(), Ink::Accent), "Connected", false);
                            nav::activity_text_item(ui, "Py", "Python", false);
                        }
                        Part::Status => {
                            nav::status_item(ui, Some(Icon::Remote.into()), "server-01", StatusEmphasis::Accent);
                            nav::status_item(ui, Some(Icon::Branch.into()), "main", StatusEmphasis::Plain);
                            nav::status_item(ui, Some(Icon::Error.into()), "0", StatusEmphasis::Plain);
                            nav::status_spinner(ui, StatusEmphasis::Plain);
                            nav::rows::tool_separator(ui);
                            nav::status_item(ui, None, "Ln 12, Col 4", StatusEmphasis::Plain);
                        }
                        _ => {}
                    },
                );
            });
            caption(accent, "StatusTone::Accent: OnAccent items, the status bar while debugging.");
            boxed(accent, BARS_HEIGHT, |ui| {
                Workbench::new("gallery-nav-accent").status_bar(StatusTone::Accent).show(ui, |ui, part| {
                    if part == Part::Status {
                        nav::status_item(ui, Some(Icon::Debug.into()), "Debugging", StatusEmphasis::OnAccent);
                        nav::status_item(ui, None, "Paused on breakpoint", StatusEmphasis::OnAccent);
                        nav::status_spinner(ui, StatusEmphasis::OnAccent);
                        nav::status_item(ui, None, "Checking", StatusEmphasis::OnAccent);
                    }
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::Shape;
    use trellis::egui::look::{self as tokens, Theme};

    use super::{State, show};
    use crate::sections::painted;

    /// The bars' example in every theme: items of every emphasis on the page, and a status bar
    /// in the accent as wide as its column.
    #[test]
    fn every_status_emphasis_shows_in_its_bar() {
        for theme in Theme::ALL {
            let mut state = State::default();
            let shapes = painted(theme, |ui| show(ui, &mut state));
            let shown = |wanted: &str| {
                shapes.iter().any(|(clip, shape)| {
                    matches!(shape, Shape::Text(text)
                        if text.galley.text() == wanted && clip.contains_rect(text.visual_bounding_rect()))
                })
            };
            for wanted in ["main", "server-01", "Debugging"] {
                assert!(shown(wanted), "{theme:?}: {wanted} is not on the page");
            }
            let accent = theme.palette().accent;
            let bar = |shape: &Shape| {
                matches!(shape, Shape::Rect(rect) if rect.fill == accent
                    && rect.rect.height() == tokens::shell::STATUS_BAR_HEIGHT
                    && rect.rect.width() > crate::shots::WIDTH / 4.0)
            };
            assert!(shapes.iter().any(|(clip, shape)| bar(shape) && clip.intersects(shape.visual_bounding_rect())));
        }
    }
}
