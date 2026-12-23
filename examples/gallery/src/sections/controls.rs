//! Controls: every button variant at rest and disabled, the tool buttons, the fields, number
//! fields, chips (laid out, and painted where no widget is), toggles, sliders, choice lists,
//! a caption opening its own menu, and the same controls enabled and disabled side by side.

use egui::{Align2, Id, Key, Pos2, Rect, Sense, Slider, Ui, Vec2};
use trellis::chart::RangePicker;
use trellis::colormap::ValueHistogram;
use trellis::egui::controls::{self, ButtonVariant, Suggestion};
use trellis::egui::icons::Icon;
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Ink, Palette, Tone};
use trellis::egui::shortcuts::{self, Mods, Shortcut};
use trellis::egui::{canvas, nav, shell, words};

use super::{caption, group};
use crate::words::shortcut_words;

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
    detail: u8,
    suggestion: usize,
    port: u16,
    limit: f64,
    scale: f32,
    quality: usize,
    strength: usize,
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
            detail: 3,
            suggestion: 0,
            port: 8080,
            limit: 12.5,
            scale: 1.0,
            quality: 2,
            strength: 10,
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

/// The shortcuts whose keys the buttons show.
const SAVE: Shortcut = shortcuts::typed("gallery-save", &[shortcuts::chord(Key::S, Mods::Command)]);
/// See [`SAVE`].
const NEW_INSTANCE: Shortcut = shortcuts::keys("gallery-new-instance", &[shortcuts::plain(Key::N)]);
/// See [`SAVE`].
const FIND: Shortcut = shortcuts::typed("gallery-find", &[shortcuts::chord(Key::F, Mods::CommandShift)]);
/// See [`SAVE`].
const UNDO: Shortcut = shortcuts::keys("gallery-undo", &[shortcuts::chord(Key::Z, Mods::Command)]);
/// See [`SAVE`].
const REDO: Shortcut = shortcuts::keys("gallery-redo", &[shortcuts::chord(Key::Z, Mods::CommandShift)]);

/// The choices of the combo boxes, as (value, label).
fn choices() -> [(String, &'static str); 3] {
    [("detect", "Detection"), ("segment", "Segmentation"), ("caption", "Captioning")]
        .map(|(value, label)| (value.to_string(), label))
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Buttons", buttons);
    group(ui, "Tool buttons", tools);
    group(ui, "Fields", |ui| fields(ui, state));
    group(ui, "Number fields", |ui| numbers(ui, state));
    group(ui, "Chips", chips);
    group(ui, "Painted chips", painted_chips);
    group(ui, "Toggles, sliders and choices", |ui| choosing(ui, state));
    group(ui, "Enabled and disabled", disabled);
}

/// Every variant, at rest and disabled, the buttons with icons, and buttons with the keys of
/// their shortcut (normal, after an icon, compact, disabled).
fn buttons(ui: &mut Ui) {
    let trellis = words();
    ui.horizontal_wrapped(|ui| {
        for variant in ButtonVariant::ALL {
            controls::Button::new(format!("{variant:?}")).variant(variant).show(ui);
        }
    });
    ui.horizontal_wrapped(|ui| {
        for variant in ButtonVariant::ALL {
            layout::enabled(ui, false, |ui| controls::Button::new(format!("{variant:?}")).variant(variant).show(ui));
        }
        caption(ui, "disabled");
    });
    ui.horizontal_wrapped(|ui| {
        controls::Button::new("New project").icon(Icon::Add).variant(ButtonVariant::Primary).show(ui);
        controls::Button::new("Import").icon(Icon::Import).show(ui);
        controls::Button::new(trellis.text("trellis-apply")).compact().show(ui);
        // `add_enabled` keeps it in the wrapping row, which a scope of its own would leave.
        ui.add_enabled(false, controls::Button::new(trellis.text("trellis-retry")).compact());
        controls::Button::new(trellis.text("trellis-edit")).icon(Icon::Undo).compact().show(ui);
        let refresh = trellis.text("trellis-refresh");
        controls::Button::icon_only(Icon::Refresh, &refresh).show(ui).on_hover_text(&refresh);
        controls::text_link(ui, "A text link");
    });
    // The keys of each button's shortcut after its words, written by `shortcuts::keys_text`.
    let keys = |shortcut: &Shortcut| shortcuts::keys_text(shortcut, shortcut_words);
    ui.horizontal_wrapped(|ui| {
        controls::Button::new("Save").keys(keys(&SAVE)).variant(ButtonVariant::Primary).show(ui);
        controls::Button::new("New instance").icon(Icon::Add).keys(keys(&NEW_INSTANCE)).show(ui);
        controls::Button::new("Find").keys(keys(&FIND)).compact().show(ui);
        controls::Button::new("Undo").icon(Icon::Undo).keys(keys(&UNDO)).compact().show(ui);
        ui.add_enabled(false, controls::Button::new("Redo").icon(Icon::Redo).keys(keys(&REDO)).compact());
        caption(ui, "with the keys of their shortcut");
    });
}

/// The frameless and square buttons of tool bars.
fn tools(ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        controls::icon_action(ui, Icon::Copy, "Copy").on_hover_text("icon_action");
        controls::IconAction::new(Icon::MatchCase, "Match case")
            .selected(true)
            .show(ui)
            .on_hover_text("IconAction, selected");
        controls::IconAction::new(Icon::Filter, "IconAction with a tooltip").tooltip().show(ui);
        layout::enabled(ui, false, |ui| {
            controls::IconAction::new(Icon::Trash, "IconAction with a tooltip, disabled").tooltip().show(ui)
        });
        for (icon, label) in [
            (Icon::Refresh, "Refresh"),
            (Icon::Sync, "Sync"),
            (Icon::Transfer, "Transfer"),
            (Icon::Pull, "Pull"),
            (Icon::Push, "Push"),
        ] {
            controls::icon_action(ui, icon, label).on_hover_text(label);
        }
        controls::IconAction::new(Icon::Sync, "Sync").counts("3↓ 1↑").show(ui);
        controls::close_action(ui, "Close");
        controls::more_action(ui, "More");
        controls::dismiss_button(ui, "Dismiss");
        let square = Vec2::splat(tokens::CONTROL_HEIGHT);
        controls::Button::icon_only(Icon::Play, "Play").min_size(square).show(ui);
        controls::Button::icon_only(Icon::Pause, "Pause").variant(ButtonVariant::Primary).min_size(square).show(ui);
        layout::enabled(ui, false, |ui| controls::Button::icon_only(Icon::Stop, "Stop").min_size(square).show(ui));
    });
    caption(ui, "Hover a button for its name; every one is named for screen readers, its icon hidden from them.");
}

/// The fields with their labels, a hint, a problem (the field outlined in danger, why under it)
/// and a help icon beside a label.
fn fields(ui: &mut Ui, state: &mut State) {
    let field_width = tokens::DIALOG_NARROW_WIDTH;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(field_width);
            controls::field_label(ui, "Project name", true);
            let name = ui.add(controls::text_field(&mut state.name).desired_width(field_width));
            controls::field_error(ui, name.rect, "A project with this name exists already.");
            ui.add_space(tokens::SPACE_S);
            controls::field_label(ui, "Notes", false);
            ui.add(controls::text_area(&mut state.notes).desired_width(field_width).desired_rows(2));
            controls::field_hint(ui, "Shown on the project's card.", false);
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
            ui.horizontal(|ui| {
                controls::field_label(ui, "Image folder", false);
                controls::info(ui, Icon::Info, "A contextual help icon beside its field's label: its text on hover.");
            });
            let browse = words().text("trellis-browse");
            controls::path_field(ui, &mut state.path, "/path/to/images", &browse, false, true);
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
    ui.horizontal_wrapped(|ui| {
        controls::Chip::new("car", Ink::Accent).show(ui);
        controls::Chip::new("person", Ink::Tone(Tone::Success)).icon(Icon::Tag).show(ui);
        controls::Chip::new("needs review", Ink::Tone(Tone::Warning)).icon(Icon::Warning).show(ui);
        controls::Chip::new("rejected", Ink::Tone(Tone::Danger)).show(ui);
        controls::Chip::new("a class name far too long for its chip", Ink::Accent).max_width(140.0).show(ui);
    });
    ui.add_space(tokens::SPACE_S);
    controls::Chip::new("a chip whose long text wraps onto a second line inside its width", Ink::Tone(Tone::Success))
        .max_width(220.0)
        .wrap()
        .show(ui);
}

/// Number fields: a whole number in its range, a size with its unit and one decimal, a factor
/// with a sign before it, and one that cannot be changed now.
fn numbers(ui: &mut Ui, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Port");
        ui.add(controls::number_field(&mut state.port).range(1..=u16::MAX));
        ui.add_space(tokens::SPACE_L);
        ui.label("Cache limit");
        ui.add(controls::number_field(&mut state.limit).range(1.0..=512.0).speed(0.5).decimals(1).suffix(" GB"));
        ui.add_space(tokens::SPACE_L);
        ui.label("Scale");
        ui.add(controls::number_field(&mut state.scale).range(0.0..=4.0).speed(0.05).decimals(2).prefix("× "));
        ui.add_space(tokens::SPACE_L);
        let mut fixed = 3_u32;
        // `add_enabled` keeps it in the wrapping row; the field takes its disabled look itself.
        ui.add_enabled(false, controls::number_field(&mut fixed).suffix(" threads"));
        caption(ui, "disabled");
    });
    caption(ui, "Drag across to change a number (Shift for finer steps), or click to type one.");
}

/// Chips painted with a painter alone: a row of tags drawn by hand, each placed by its left
/// middle and the row cut at its end, and a tag in a tool button's corner.
fn painted_chips(ui: &mut Ui) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(tokens::DIALOG_NARROW_WIDTH, tokens::ROW_HEIGHT), Sense::hover());
    let painter = ui.painter_at(row);
    let tags = [
        ("main", Ink::Accent, Some(Icon::Branch)),
        ("origin/main", Ink::Tone(Tone::Success), Some(Icon::Remote)),
        ("v2.0", Ink::Tone(Tone::Warning), Some(Icon::Tag)),
        ("a branch whose name runs past the row", Ink::Muted, None),
    ];
    let mut left = row.left();
    for (text, colour, icon) in tags {
        let room = Rect::from_min_max(egui::pos2(left, row.top()), row.max);
        let chip = controls::paint_chip(&painter, room, Align2::LEFT_CENTER, text, colour, icon.map(Into::into));
        left = chip.right() + tokens::SPACE_XS;
        if left >= row.right() {
            break;
        }
    }
    ui.horizontal(|ui| {
        let square = Vec2::splat(tokens::ACTIVITY_SIZE);
        let tool = controls::Button::icon_only(Icon::Polygon, "Polygon").min_size(square).show(ui);
        let corner = tool.rect.shrink(tokens::SPACE_XXS);
        controls::paint_chip(ui.painter(), corner, Align2::RIGHT_BOTTOM, "Pro", Ink::Accent, None);
        caption(ui, "A painted chip in a tool button's corner.");
    });
}

/// The stops of the short stepped slider.
const QUALITIES: [&str; 4] = ["Draft", "Normal", "Fine", "Best"];

/// The toggle, sliders (continuous, and stepped over a short and a dense scale at a narrow and
/// a wide width), combo boxes (plain, compact, empty) and a caption opening a slider.
fn choosing(ui: &mut Ui, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        controls::toggle(ui, &mut state.on, "Show hidden files");
        ui.add_space(tokens::SPACE_L);
        controls::slider(ui, Slider::new(&mut state.amount, 0.0..=100.0).text("Opacity"));
        let mut fixed = 60.0_f32;
        layout::enabled(ui, false, |ui| controls::slider(ui, Slider::new(&mut fixed, 0.0..=100.0).text("disabled")));
    });
    ui.add_space(tokens::SPACE_S);
    let percents: Vec<String> = (0..=20).map(|stop| format!("{}%", stop * 5)).collect();
    for (width, name) in [(tokens::FORM_LABEL_WIDTH, "narrow"), (tokens::DIALOG_NARROW_WIDTH, "wide")] {
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = width;
            controls::stepped_slider(ui, &mut state.quality, &QUALITIES);
            ui.add_space(tokens::SPACE_L);
            controls::stepped_slider(ui, &mut state.strength, &percents);
            caption(ui, name);
        });
        ui.add_space(tokens::SPACE_XS);
    }
    ui.horizontal(|ui| {
        let mut fixed = 1;
        layout::enabled(ui, false, |ui| controls::stepped_slider(ui, &mut fixed, &QUALITIES));
        caption(ui, "disabled");
    });
    ui.add_space(tokens::SPACE_S);
    ui.horizontal_wrapped(|ui| {
        controls::combo_box("gallery-choice").placeholder("Pick a task").choose(ui, &mut state.model, choices());
        controls::combo_box("gallery-text-choice").placeholder("Task").compact().choose(ui, &mut state.mode, choices());
        // The same caption opening the program's own menu: here a slider.
        let detail = controls::text_menu_button(ui, &format!("Detail {}", state.detail), "Detail");
        nav::menu_popup(&detail).show(|ui| controls::slider(ui, Slider::new(&mut state.detail, 1..=9).text("Detail")));
        let sizes = ["Small", "Medium", "Large"].map(|size| (size.to_string(), size));
        controls::combo_box("gallery-combo").choose(ui, &mut state.size, sizes);
        // Nothing to choose from: disabled, showing its placeholder.
        let mut none = String::new();
        controls::combo_box("gallery-empty-combo").placeholder("No models").choose(
            ui,
            &mut none,
            [] as [(String, &str); 0],
        );
    });
}

/// The same controls enabled, then disabled with `layout::enabled`: framed controls, an egui
/// text field, a toggle, a combo box, a number field, tool buttons, a link, a segmented
/// control, tabs and menu entries, with a note that keeps its ink. Under high contrast the
/// disabled ones keep 7:1 in the look's disabled colour, their edges dashed, their words
/// italic and ⊘ after a menu entry; elsewhere egui fades them.
fn disabled(ui: &mut Ui) {
    for on in [true, false] {
        layout::enabled(ui, on, |ui| {
            ui.horizontal_wrapped(|ui| {
                controls::primary_button(ui, "Save");
                controls::secondary_button(ui, "Export…");
                let mut name = "run-042".to_string();
                ui.add(controls::text_field(&mut name).desired_width(tokens::NUMBER_FIELD_WIDTH));
                let mut autosave = true;
                controls::toggle(ui, &mut autosave, "Autosave");
                let mut format = "png".to_string();
                let formats = [("png", "PNG"), ("tiff", "TIFF")].map(|(value, label)| (value.to_string(), label));
                controls::combo_box(if on { "gallery-on-format" } else { "gallery-off-format" })
                    .choose(ui, &mut format, formats);
                let mut threads = 4_u32;
                ui.add(controls::number_field(&mut threads).suffix(" threads"));
            });
            ui.horizontal_wrapped(|ui| {
                controls::icon_action(ui, Icon::Refresh, "Refresh");
                controls::Button::icon_only(Icon::Stop, "Stop").show(ui);
                controls::text_link(ui, "Details");
                let mut view = 0;
                nav::segmented(ui, &mut view, [(0, "Overview"), (1, "Log")]);
                let mut tab = 0;
                nav::tab_bar(ui, &mut tab, [(0, "Overview"), (1, "Log")]);
            });
            layout::narrow(ui, tokens::shell::MENU_BAR_MENU_WIDTH, |ui| {
                nav::MenuItem::new("Open…").keys("Ctrl+O").show(ui);
                nav::MenuItem::new("Export…").keys("Ctrl+E").show(ui);
            });
            ui.label("A note in the part: not a control, it keeps its ink under high contrast.");
        });
        caption(ui, if on { "enabled" } else { "disabled" });
        ui.add_space(tokens::SPACE_M);
    }
    ui.columns(2, |columns| {
        for (ui, on) in columns.iter_mut().zip([true, false]) {
            layout::enabled(ui, on, |ui| drawn_parts(ui, on));
            caption(ui, if on { "enabled" } else { "disabled" });
        }
    });
}

/// The parts Trellis draws itself, enabled (`on`) or not: navigation rows, a tree row, a quick
/// pick's row, an editor tab, the bars' items, the title bar's menu and command centre, a
/// folding card, an action pill over a picture, a canvas, a range picker and a board. Under
/// high contrast the disabled ones are in the look's disabled colour, dashed where they have
/// an edge or a frame and with their words italic; the views keep their content readable.
fn drawn_parts(ui: &mut Ui, on: bool) {
    let salt = |name: &str| format!("gallery-{name}-{on}");
    nav::nav_item(ui, Icon::Files, "Images", false);
    nav::nav_group(ui, "Project", 3, true);
    let mut folded = false;
    nav::section_header(ui, "Outline", None, &mut folded, |_| {});
    nav::TreeRow::new(Icon::Folder, Ink::Text, "src").twistie(true).show(ui, |_, _| {});
    nav::quick_row(ui, Some((Icon::File.into(), Ink::Muted)), "main.rs", Some("src"), Some("Ctrl+P"), false);
    ui.horizontal(|ui| {
        let tab = nav::EditorTab {
            name: "main.rs",
            icon: Icon::FileCode.into(),
            tint: Ink::Accent,
            selected: false,
            pane_chosen: true,
            dirty: false,
            conflict: false,
        };
        nav::editor_tab(ui, &tab);
        nav::activity_item(ui, Icon::Search, "Search", None, false);
        nav::status_item(ui, Some(Icon::Branch.into()), "main", nav::StatusEmphasis::Plain);
        shell::menu_bar_item(ui, "File");
        shell::command_centre(ui, Icon::Search, "street-scenes", tokens::shell::COMMAND_CENTRE_MAX_WIDTH / 3.0);
    });
    ui.add_space(tokens::SPACE_S);
    layout::collapsible_card(ui, salt("card"), "Advanced", Some("3 options"), |_| {});
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width() / 2.0, PICTURE_HEIGHT), Sense::hover());
        ui.painter().rect_filled(rect, tokens::RADIUS_SMALL, Palette::of(ui).canvas);
        let action =
            layout::OverlayBarAction { id: Id::new(salt("pill")), text: "Use", clickable: true, hover_text: None };
        layout::overlay_action_bar(ui, rect, "Candidate 2 of 4", Some(action));
        ui.vertical(|ui| {
            ui.set_height(PICTURE_HEIGHT);
            let shown = canvas::Canvas::default().show(ui, Vec2::new(4.0, 3.0), canvas::Pan::Primary).view;
            let sun = shown.rect_to_screen(Rect::from_min_size(Pos2::new(1.5, 1.0), Vec2::splat(1.0)));
            ui.painter_at(shown.rect).rect_filled(sun, tokens::RADIUS, Palette::of(ui).accent);
        });
    });
    ui.add_space(tokens::SPACE_S);
    let values: Vec<f64> = (0..200).map(|at| f64::from(at % 50) + f64::from(at / 50)).collect();
    let mut range = (8.0, 40.0);
    RangePicker::new(&ValueHistogram::new(&values)).show(ui, salt("range"), &mut range);
    ui.add_space(tokens::SPACE_S);
    let columns = [("To do", "Label 40 images"), ("Done", "Train a model")].map(|(title, card)| layout::Column {
        title: title.to_string(),
        items: vec![card.to_string()],
        empty: "Nothing here".to_string(),
    });
    super::sized(ui, tokens::KANBAN_MIN_HEIGHT, |ui| {
        layout::kanban(ui, salt("board"), &columns, |ui, item| {
            layout::kanban_card(ui, item, true, |ui| {
                ui.label(item.as_str());
            });
        });
    });
}

/// How tall the picture under the action pill and the canvas beside it are.
const PICTURE_HEIGHT: f32 = 96.0;

#[cfg(test)]
mod tests {
    use egui::{Rect, Shape};
    use trellis::egui::look::Theme;

    use super::{State, show};
    use crate::sections::painted;

    /// The name field's problem in every theme: the field outlined in the danger colour, and
    /// why under it, before the next field's label.
    #[test]
    fn the_name_field_s_problem_is_outlined_and_said_under_it() {
        for theme in Theme::ALL {
            let mut state = State::default();
            let shapes = painted(theme, |ui| show(ui, &mut state));
            let text = |wanted: &str| {
                shapes.iter().find_map(|(_, shape)| match shape {
                    Shape::Text(text) if text.galley.text() == wanted => Some(text.visual_bounding_rect()),
                    _ => None,
                })
            };
            let found = (text("Street scenes"), text("A project with this name exists already."), text("Notes"));
            let (Some(name), Some(why), Some(notes)) = found else { panic!("{theme:?}: {found:?}") };
            assert!(name.bottom() < why.top() && why.bottom() < notes.top(), "{theme:?}: {name:?} {why:?} {notes:?}");
            let palette = theme.palette();
            let outlined = |rect: &Rect| rect.contains_rect(name);
            assert!(
                shapes.iter().any(|(_, shape)| matches!(shape, Shape::Rect(rect)
                    if rect.stroke == palette.line(palette.danger) && outlined(&rect.rect))),
                "{theme:?}: the field outlined in danger"
            );
        }
    }
}
