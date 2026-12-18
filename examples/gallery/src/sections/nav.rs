//! Navigation: tab bars, panel and editor tabs, segments and steps, a side navigation's rows,
//! tree rows and quick input's rows, menu entries, and the items of activity and status bars.

use egui::{Frame, Ui};
use trellis::egui::controls;
use trellis::egui::icons::Icon;
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Palette, Tone};
use trellis::egui::nav::{self, EditorTab, MenuItem, StatusEmphasis, TreeRow};

use super::{caption, group};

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
            ui.set_width(tokens::SIDE_BAR_WIDTH + tokens::SPACE_XL);
            group(ui, "Tree rows", |ui| tree(ui, state));
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            ui.set_width(tokens::MENU_BAR_MENU_WIDTH + tokens::SPACE_XL);
            group(ui, "Menu entries", |ui| menu(ui, state));
        });
    });
    group(ui, "Activity and status bars", bars);
}

/// A tab bar, panel tabs, editor tabs, a segmented control and steps.
fn tabs(ui: &mut Ui, state: &mut State) {
    let pages = [(0, "Overview"), (1, "Images"), (2, "Classes"), (3, "Runs")];
    if let Some(tab) = nav::tab_bar(ui, state.tab, &pages) {
        state.tab = tab;
    }
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        for (at, (label, count)) in
            [("Problems", Some(3)), ("Output", None), ("Terminal", None)].into_iter().enumerate()
        {
            if nav::tab(ui, label, state.page == at, count).clicked() {
                state.page = at;
            }
        }
    });
    ui.add_space(tokens::SPACE_S);
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let tabs = [("main.rs", true, false, false), ("lib.rs", false, true, false), ("theme.rs", false, false, true)];
        for (name, selected, dirty, conflict) in tabs {
            let tab = EditorTab {
                name,
                icon: Icon::FileCode.into(),
                tint: palette.accent_ink,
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
        if let Some(segment) = nav::segmented(ui, state.segment, &[(0, "List"), (1, "Grid"), (2, "Board")]) {
            state.segment = segment;
        }
        ui.add_space(tokens::SPACE_XL);
        let steps = [(0, "Source"), (1, "Classes"), (2, "Split"), (3, "Review")];
        let at = state.step;
        nav::steps(ui, state.step, &steps, |step| step > at);
        if controls::compact_button(ui, true, "Next step", controls::ButtonVariant::Secondary).clicked() {
            state.step = (state.step + 1) % steps.len();
        }
    });
}

/// A side navigation's group and items, a part's title and a section header.
fn side(ui: &mut Ui, state: &mut State) {
    nav::part_title(ui, "EXPLORER", |ui| {
        controls::icon_action(ui, Icon::NewFile, "New file");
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
    let palette = Palette::of(ui);
    let row = |depth, twistie, icon: Icon, text, tone, detail, selected| TreeRow {
        depth,
        twistie,
        icon: icon.into(),
        tint: palette.text_muted,
        text,
        tone,
        detail,
        hint: None,
        selected,
        focused: true,
    };
    if nav::tree_row(ui, &row(0, Some(state.open_folder), Icon::Folder, "src", None, None, false)).clicked() {
        state.open_folder = !state.open_folder;
    }
    if state.open_folder {
        nav::tree_row(ui, &row(1, None, Icon::FileCode, "main.rs", None, None, true));
        nav::tree_row(ui, &row(1, None, Icon::FileCode, "lib.rs", Some(Tone::Danger), Some("conflict"), false));
        nav::tree_row(ui, &row(1, None, Icon::FileText, "target", Some(Tone::Muted), Some("ignored"), false));
        nav::rows::tree_loading_row(ui, 1);
        nav::rows::tree_row_editing(ui, &row(1, None, Icon::NewFile, "", None, None, false), &mut state.editing, false);
    }
    ui.add_space(tokens::SPACE_S);
    caption(ui, "Quick input's rows:");
    let tint = palette.text_muted;
    nav::quick_row(ui, Some((Icon::File.into(), tint)), "main.rs", "src", "", true);
    nav::quick_row(ui, Some((Icon::Settings.into(), tint)), "Preferences", "", "Ctrl+,", false);
    nav::quick_row(ui, None, "Go to line…", "", "Ctrl+G", false);
}

/// A menu as its popup shows it: a heading, items with keys, checked, disabled and dangerous,
/// a submenu and separators.
fn menu(ui: &mut Ui, state: &mut State) {
    layout::framed(ui, Frame::menu(ui.style()), |ui| {
        ui.set_width(tokens::MENU_BAR_MENU_WIDTH);
        nav::menu_heading(ui, "File");
        MenuItem::new("New project…").keys("Ctrl+N").show(ui);
        MenuItem::new("Open…").keys("Ctrl+O").show(ui);
        nav::submenu_item(ui, "Open recent", true, |ui| {
            nav::menu_item(ui, "street-scenes");
            nav::menu_item(ui, "warehouse");
        });
        nav::menu_separator(ui);
        if MenuItem::new("Show grid").checked(state.grid).show(ui).clicked() {
            state.grid = !state.grid;
        }
        MenuItem::new("Export…").enabled(false).show(ui);
        nav::menu_separator(ui);
        nav::danger_menu_item(ui, "Delete project");
    });
}

/// An activity bar's items and a status bar's in each emphasis.
fn bars(ui: &mut Ui) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        let frame = layout::outlined_frame(ui, palette.surface, palette.border);
        layout::framed(ui, frame, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.vertical(|ui| {
                nav::activity_item(ui, Icon::Files, "Explorer", true, None);
                nav::activity_item(ui, Icon::Search, "Search", false, None);
                nav::activity_item(ui, Icon::SourceControl, "Source control", false, Some(3));
                nav::activity_text_item(ui, "Py", "Python", false);
            });
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            let frame = layout::outlined_frame(ui, palette.surface, palette.border);
            layout::framed(ui, frame, |ui| {
                ui.horizontal(|ui| {
                    nav::status_item(ui, Some(Icon::Branch.into()), "main", StatusEmphasis::Plain);
                    nav::status_item(ui, Some(Icon::Error.into()), "0", StatusEmphasis::Plain);
                    nav::rows::tool_separator(ui);
                    nav::status_item(ui, Some(Icon::Remote.into()), "server-01", StatusEmphasis::Accent);
                    nav::status_item(ui, None, "Ln 12, Col 4", StatusEmphasis::Plain);
                });
            });
            caption(ui, "Plain, and Accent (the remote indicator).");
            ui.add_space(tokens::SPACE_S);
            let frame = layout::outlined_frame(ui, palette.accent, palette.accent);
            layout::framed(ui, frame, |ui| {
                ui.horizontal(|ui| {
                    nav::status_item(ui, Some(Icon::Debug.into()), "Debugging", StatusEmphasis::OnAccent);
                    nav::status_item(ui, None, "Paused on breakpoint", StatusEmphasis::OnAccent);
                });
            });
            caption(ui, "OnAccent: a status bar in the accent while debugging.");
        });
    });
}
