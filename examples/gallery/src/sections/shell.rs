//! The shell: the gallery's own window is the title bar, menu bar, command centre and workbench
//! Trellis gives a program; this page shows their parts alone, a whole workbench in a box,
//! split panes, a welcome page with a logo at the look's size, and the preferences window.

use egui::{RichText, Sense, Ui, Vec2};
use trellis::egui::controls;
use trellis::egui::icons::{self, Icon};
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Ink};
use trellis::egui::nav::{self, EditorTab, StatusEmphasis, TreeRow};
use trellis::egui::shell::welcome::{self, Recent, Start};
use trellis::egui::shell::{self, PanelShape, Panes, Part, SideWidth, Split, StatusTone, Workbench, preferences};

use super::{boxed, caption, group};

/// How the workbench in the box is shown, and whether the preferences window is open.
pub struct State {
    panel: PanelShape,
    status: StatusTone,
    split: Split,
    preferences: bool,
    autosave: bool,
    zoom: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            panel: PanelShape::Open,
            status: StatusTone::Plain,
            split: Split::Two,
            preferences: false,
            autosave: true,
            zoom: 100.0,
        }
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Title bar, menu bar and command centre", |ui| {
        caption(
            ui,
            "The gallery's window is drawn with TitleBar: menus in its leading slot, the command centre in its middle, the theme in its trailing slot, the window's buttons at its end.",
        );
        ui.horizontal(|ui| {
            for name in ["File", "Edit", "View"] {
                shell::menu_bar_item(ui, name);
            }
            ui.add_space(tokens::SPACE_XL);
            shell::command_centre(ui, Icon::Search, "street-scenes", tokens::shell::COMMAND_CENTRE_MAX_WIDTH / 2.0);
        });
    });
    group(ui, "Workbench", |ui| workbench(ui, state));
    group(ui, "Split panes", |ui| panes(ui, state));
    group(ui, "Welcome page", |ui| {
        boxed(ui, 440.0, welcome_page);
    });
    group(ui, "Preferences window", |ui| {
        caption(ui, "Drawn in place here (preferences::inline); the button opens it as its own window over the page.");
        ui.allocate_ui(egui::vec2(tokens::shell::PREFERENCES_SIZE, ui.available_height()), |ui| {
            preferences::inline(ui, "Preferences", |ui| settings(ui, state));
        });
        ui.add_space(tokens::SPACE_M);
        if controls::secondary_button(ui, "Open preferences").clicked() {
            state.preferences = true;
        }
    });
    if state.preferences {
        let ctx = ui.ctx().clone();
        state.preferences = preferences::window(&ctx, "gallery-preferences", "Preferences", |ui| settings(ui, state));
    }
}

/// The settings in the preferences window, in place and floating alike.
fn settings(ui: &mut Ui, state: &mut State) {
    controls::toggle(ui, &mut state.autosave, "Save after every change");
    ui.add_space(tokens::SPACE_S);
    controls::field_label(ui, "Interface zoom", false);
    controls::slider(ui, egui::Slider::new(&mut state.zoom, 50.0..=200.0).suffix(" %"));
    controls::field_hint(ui, "Each change applies at once; there is no OK or Cancel.", false);
}

/// A workbench in a box: status bar, activity bar, side bar, auxiliary bar, panel and editor.
fn workbench(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        let shapes = [(PanelShape::Folded, "Folded"), (PanelShape::Open, "Open"), (PanelShape::Maximized, "Maximized")];
        if let Some(shape) = nav::segmented(ui, state.panel, &shapes) {
            state.panel = shape;
        }
        ui.add_space(tokens::SPACE_L);
        if let Some(tone) =
            nav::segmented(ui, state.status, &[(StatusTone::Plain, "Plain"), (StatusTone::Accent, "Accent")])
        {
            state.status = tone;
        }
    });
    ui.add_space(tokens::SPACE_S);
    let emphasis = if state.status == StatusTone::Accent { StatusEmphasis::OnAccent } else { StatusEmphasis::Plain };
    boxed(ui, 440.0, |ui| {
        Workbench::new("gallery-workbench")
            .status_bar(state.status)
            .activity_bar()
            .side_bar(SideWidth::Dragged)
            .auxiliary_bar()
            .panel(state.panel)
            .show(ui, |ui, part| match part {
                Part::Status => {
                    nav::status_item(ui, Some(Icon::Branch.into()), "main", emphasis);
                    nav::status_item(ui, Some(Icon::Warning.into()), "2", emphasis);
                }
                Part::Activity => {
                    nav::activity_item(ui, Icon::Files, "Explorer", true, None);
                    nav::activity_item(ui, Icon::Search, "Search", false, None);
                    nav::activity_item(ui, Icon::SourceControl, "Source control", false, Some(2));
                }
                Part::Side => side(ui),
                Part::Auxiliary => {
                    nav::part_title(ui, "ASSISTANT", |_| {});
                    caption(ui, "The auxiliary bar, at the right.");
                }
                Part::Panel => {
                    ui.horizontal(|ui| {
                        nav::tab(ui, "Problems", true, Some(2));
                        nav::tab(ui, "Output", false, None);
                    });
                    caption(ui, "The panel: folded to its tabs, open, or maximized.");
                }
                Part::Editor => editor(ui),
            });
    });
}

/// The side bar's explorer.
fn side(ui: &mut Ui) {
    nav::part_title(ui, "EXPLORER", |ui| {
        controls::icon_action(ui, Icon::NewFile, "New file");
    });
    let tint = Ink::Muted;
    for (depth, twistie, icon, text, selected) in [
        (0, Some(true), Icon::Folder, "src", false),
        (1, None, Icon::FileCode, "main.rs", true),
        (1, None, Icon::FileCode, "app.rs", false),
        (0, None, Icon::FileText, "README.md", false),
    ] {
        let row = TreeRow {
            depth,
            twistie,
            icon: icon.into(),
            tint,
            text,
            tone: None,
            detail: None,
            hint: None,
            selected,
            focused: false,
        };
        nav::tree_row(ui, &row);
    }
}

/// The editing area: its tabs and some text.
fn editor(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (name, selected) in [("main.rs", true), ("app.rs", false)] {
            let tab = EditorTab {
                name,
                icon: Icon::FileCode.into(),
                tint: Ink::Accent,
                selected,
                pane_chosen: true,
                dirty: !selected,
                conflict: false,
            };
            nav::editor_tab(ui, &tab);
        }
    });
    // The editing area is edge to edge (a code editor draws its own gutter); its text keeps
    // the panel's margin.
    layout::inset(tokens::shell::PANEL_MARGIN).show(ui, |ui| {
        ui.add_space(tokens::SPACE_S);
        ui.label(RichText::new("fn main() {\n    trellis_gallery::run();\n}").monospace());
    });
}

/// The editing area split into panes.
fn panes(ui: &mut Ui, state: &mut State) {
    if let Some(split) =
        nav::segmented(ui, state.split, &[(Split::One, "One"), (Split::Two, "Two"), (Split::Four, "Four")])
    {
        state.split = split;
    }
    ui.add_space(tokens::SPACE_S);
    boxed(ui, 160.0, |ui| {
        Panes::new(ui, state.split).show(ui, |ui, pane| {
            layout::inset(tokens::shell::PANEL_MARGIN).show(ui, |ui| {
                ui.label(format!("Pane {}", pane + 1));
            });
        });
    });
}

/// A welcome page: its heading, the links that start something, and what was opened lately.
fn welcome_page(ui: &mut Ui) {
    welcome::page(ui, "gallery-welcome", 0.08, |ui| {
        // The gallery has no logo of its own: an icon in the accent stands in, at a logo's size.
        let (logo, _) = ui.allocate_exact_size(Vec2::splat(tokens::shell::LOGO_SIZE), Sense::hover());
        icons::paint(ui.painter(), logo, Icon::Dashboard, Ink::Accent);
        welcome::heading(ui, "Trellis", "The frame every program shares");
        ui.columns(2, |columns| {
            if let [left, right] = columns {
                welcome::section(left, "Start");
                let starts = [
                    Start {
                        icon: Icon::NewFile.into(),
                        label: "New file…".to_string(),
                        hint: String::new(),
                        enabled: true,
                    },
                    Start {
                        icon: Icon::FolderOpen.into(),
                        label: "Open folder…".to_string(),
                        hint: String::new(),
                        enabled: true,
                    },
                    Start {
                        icon: Icon::Remote.into(),
                        label: "Connect to a server…".to_string(),
                        hint: "No server saved".to_string(),
                        enabled: false,
                    },
                ];
                welcome::start_list(left, &starts);
                welcome::section(right, "Recent");
                let recent: Vec<Recent> = ["street-scenes", "warehouse", "trellis", "editor", "notes", "survey"]
                    .iter()
                    .map(|name| Recent {
                        name: name.to_string(),
                        place: format!("~/projects/{name}"),
                        hint: String::new(),
                        full: format!("~/projects/{name}"),
                    })
                    .collect();
                welcome::recent_list(right, &recent, "Nothing opened yet", Some((Icon::More.into(), "More…")));
            }
        });
    });
}
