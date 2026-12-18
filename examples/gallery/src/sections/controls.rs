//! Controls: every button variant at rest and disabled, the tool buttons, the fields, chips,
//! toggles, sliders and choice lists.

use egui::{Slider, Ui, Vec2};
use trellis::egui::controls::{self, ButtonVariant, Suggestion};
use trellis::egui::icons::Icon;
use trellis::egui::look::{self as tokens, Palette};
use trellis::egui::words;

use super::{caption, group};

/// What the page's controls hold.
pub struct State {
    name: String,
    notes: String,
    search: String,
    path: String,
    on: bool,
    amount: f32,
    model: String,
    mode: String,
    size: String,
    suggestion: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            name: "Street scenes".to_string(),
            notes: "Two lines of notes,\nkept as typed.".to_string(),
            search: String::new(),
            path: "/data/images".to_string(),
            on: true,
            amount: 40.0,
            model: String::new(),
            mode: "detect".to_string(),
            size: "Medium".to_string(),
            suggestion: 0,
        }
    }
}

impl State {
    /// As a PNG shows it: something typed in the search field, so its suggestions show.
    pub fn for_shot() -> Self {
        Self { search: "re".to_string(), ..Self::default() }
    }
}

/// The suggestions offered under the search field, as (icon, label).
const SUGGESTIONS: [(Icon, &str); 4] =
    [(Icon::Refresh, "refresh"), (Icon::Redo, "redo"), (Icon::Remote, "remote"), (Icon::Replace, "replace")];

/// The choices of the choice menus, as (value, label).
fn choices() -> Vec<(String, String)> {
    [("detect", "Detection"), ("segment", "Segmentation"), ("caption", "Captioning")]
        .map(|(value, label)| (value.to_string(), label.to_string()))
        .to_vec()
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Buttons", buttons);
    group(ui, "Tool buttons", tools);
    group(ui, "Fields", |ui| fields(ui, state));
    group(ui, "Chips", chips);
    group(ui, "Toggles, sliders and choices", |ui| choosing(ui, state));
}

/// Every variant, at rest and disabled, and the buttons with icons.
fn buttons(ui: &mut Ui) {
    let trellis = words();
    ui.horizontal_wrapped(|ui| {
        for variant in ButtonVariant::ALL {
            controls::button(ui, format!("{variant:?}"), variant);
        }
    });
    ui.horizontal_wrapped(|ui| {
        for variant in ButtonVariant::ALL {
            controls::enabled_button(ui, false, format!("{variant:?}"), variant);
        }
        caption(ui, "disabled");
    });
    ui.horizontal_wrapped(|ui| {
        controls::icon_text_button(ui, Icon::Add, "New project", ButtonVariant::Primary);
        controls::icon_text_button(ui, Icon::Import, "Import", ButtonVariant::Secondary);
        controls::compact_button(ui, true, trellis.text("trellis-apply"), ButtonVariant::Secondary);
        controls::compact_button(ui, false, trellis.text("trellis-retry"), ButtonVariant::Secondary);
        controls::compact_icon_text_button(
            ui,
            true,
            Icon::Undo,
            trellis.text("trellis-edit"),
            ButtonVariant::Secondary,
        );
        controls::refresh(ui, Icon::Refresh, &trellis.text("trellis-refresh"), tokens::CONTROL_HEIGHT);
        controls::text_link(ui, "A text link");
    });
}

/// The frameless and square buttons of tool bars.
fn tools(ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        controls::icon_action(ui, Icon::Copy, "Copy").on_hover_text("icon_action");
        controls::icon_action_lit(ui, Icon::MatchCase, "Match case", true).on_hover_text("icon_action_lit, on");
        controls::tool_button(ui, true, Icon::Filter, "tool_button");
        controls::tool_button(ui, false, Icon::Trash, "tool_button, disabled");
        controls::counted_action(ui, Icon::Sync, "Sync", "3↓ 1↑");
        controls::close_action(ui, "Close");
        controls::more_action(ui, "More");
        controls::dismiss_button(ui, "Dismiss");
        let square = Vec2::splat(tokens::CONTROL_HEIGHT);
        controls::icon_button(ui, Icon::Play, "Play", ButtonVariant::Secondary, square);
        controls::icon_button(ui, Icon::Pause, "Pause", ButtonVariant::Primary, square);
        ui.add_enabled_ui(false, |ui| controls::icon_button(ui, Icon::Stop, "Stop", ButtonVariant::Secondary, square));
    });
    caption(ui, "Hover a button for its name; every one is named for screen readers, its icon hidden from them.");
}

/// The fields with their labels, hints and problems.
fn fields(ui: &mut Ui, state: &mut State) {
    let field_width = tokens::DIALOG_NARROW_WIDTH;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(field_width);
            controls::field_label(ui, "Project name", true);
            ui.add(controls::text_field(&mut state.name).desired_width(field_width));
            controls::field_hint(ui, "Shown on the project's card and in the title bar.", false);
            ui.add_space(tokens::SPACE_S);
            controls::field_label(ui, "Notes", false);
            ui.add(controls::text_area(&mut state.notes).desired_width(field_width).desired_rows(2));
            controls::field_hint(ui, "A project with this name exists already.", true);
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            ui.set_width(field_width);
            controls::field_label(ui, "Search", false);
            let search = ui.add(controls::search_field(&mut state.search, "Search commands", field_width));
            if !state.search.is_empty() {
                // The list is open in the gallery's picture: keep its room, so it covers no field.
                let rows = suggestions(ui, state, search.rect);
                let room = rows as f32 * tokens::ROW_HEIGHT + tokens::CONTROL_HEIGHT + tokens::SPACE_L;
                ui.add_space(room);
            }
            ui.add_space(tokens::SPACE_S);
            controls::field_label(ui, "Image folder", false);
            let browse = words().text("trellis-browse");
            controls::path_field(ui, &mut state.path, "/path/to/images", &browse, false, true);
            ui.add_space(tokens::SPACE_S);
            controls::info(ui, Icon::Info, "A contextual help icon: its text on hover.");
        });
    });
}

/// The suggestions under the search field at `anchor` that match what is typed; how many.
fn suggestions(ui: &mut Ui, state: &mut State, anchor: egui::Rect) -> usize {
    let typed = state.search.to_lowercase();
    let items: Vec<Suggestion<'_>> = SUGGESTIONS
        .iter()
        .filter(|(_, label)| label.starts_with(typed.as_str()))
        .map(|&(icon, label)| Suggestion { icon: icon.into(), label })
        .collect();
    let count = items.len();
    if count == 0 {
        return 0;
    }
    let selected = state.suggestion.min(count - 1);
    let id = ui.id().with("gallery-suggestions");
    if let Some(chosen) = controls::suggestions(ui, id, anchor, items, selected, Some("Enter to complete")) {
        state.suggestion = chosen;
    }
    count
}

/// Chips of each kind.
fn chips(ui: &mut Ui) {
    let palette = Palette::of(ui);
    ui.horizontal_wrapped(|ui| {
        controls::chip(ui, "car", palette.accent_ink, None);
        controls::chip(ui, "person", palette.success, Some(Icon::Tag.into()));
        controls::chip(ui, "needs review", palette.warning, Some(Icon::Warning.into()));
        controls::chip(ui, "rejected", palette.danger, None);
        controls::chip_fitted(ui, "a class name far too long for its chip", palette.accent_ink, None, 140.0);
    });
    ui.add_space(tokens::SPACE_S);
    controls::chip_wrapped(
        ui,
        "a chip whose long text wraps onto a second line inside its width",
        palette.success,
        None,
        220.0,
    );
}

/// The toggle, sliders and choice menus.
fn choosing(ui: &mut Ui, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        controls::toggle(ui, &mut state.on, "Show hidden files");
        ui.add_space(tokens::SPACE_L);
        controls::slider(ui, Slider::new(&mut state.amount, 0.0..=100.0).text("Opacity"));
        let mut fixed = 60.0_f32;
        controls::slider_enabled(ui, false, Slider::new(&mut fixed, 0.0..=100.0).text("disabled"));
    });
    ui.add_space(tokens::SPACE_S);
    ui.horizontal_wrapped(|ui| {
        let choices = choices();
        controls::choice_menu(ui, "gallery-choice", &mut state.model, "Pick a task", &choices);
        controls::text_choice_menu(ui, "gallery-text-choice", &mut state.mode, "Task", &choices);
        let sizes = ["Small", "Medium", "Large"].map(|size| (size.to_string(), size));
        controls::combo_box(ui, "gallery-combo", state.size.clone()).choose(ui, &mut state.size, sizes);
    });
}
