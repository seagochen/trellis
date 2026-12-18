//! Files: buttons that open the system's file dialogs, which answer in a later frame without
//! blocking the window. Nothing opens until a button is clicked.

use egui::{Id, Ui};
use trellis::egui::controls::{self, ButtonVariant};
use trellis::egui::icons::Icon;
use trellis::egui::look as tokens;
use trellis::files::{self, Dialog};

use super::{caption, group};

/// The dialogs the page opens, by the key their answer comes under.
const DIALOGS: [(&str, &str); 4] = [
    ("gallery-file", "Choose a file…"),
    ("gallery-files", "Choose files…"),
    ("gallery-folder", "Choose a folder…"),
    ("gallery-save", "Save as…"),
];

/// What the last dialog answered, and the path field's text.
#[derive(Default)]
pub struct State {
    answer: String,
    path: String,
}

/// The dialog a button opens.
fn dialog(key: &str) -> Dialog {
    match key {
        "gallery-files" => Dialog::files().title("Choose images").filter("Images", &["png", "jpg", "jpeg"]),
        "gallery-folder" => Dialog::folder().title("Choose a folder"),
        "gallery-save" => Dialog::save().title("Save the export").file_name("labels.json"),
        _ => Dialog::file().title("Choose a file"),
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    let ctx = ui.ctx().clone();
    files::poll(&ctx);
    group(ui, "The system's file dialogs", |ui| {
        caption(
            ui,
            "Each button opens the system's dialog (a sheet on macOS); the window keeps drawing until it answers.",
        );
        ui.horizontal(|ui| {
            for (key, label) in DIALOGS {
                let id = Id::new(key);
                let icon = if key == "gallery-save" { Icon::Export } else { Icon::FolderOpen };
                if controls::icon_text_button(ui, icon, label, ButtonVariant::Secondary).clicked() {
                    files::open(&ctx, id, dialog(key));
                }
                if let Some(chosen) = files::take(&ctx, id) {
                    let paths: Vec<String> =
                        chosen.into_paths().iter().map(|path| path.display().to_string()).collect();
                    state.answer = if paths.is_empty() { "Cancelled.".to_string() } else { paths.join("\n") };
                }
            }
        });
        ui.add_space(tokens::SPACE_S);
        let answer = if state.answer.is_empty() { "No answer yet." } else { state.answer.as_str() };
        caption(ui, answer);
    });
    group(ui, "A path field with Browse", |ui| {
        caption(ui, "controls::browse_field, its picker given by the program: here trellis::files.");
        controls::browse_field(
            ui,
            &mut state.path,
            "/path/to/images",
            tokens::DIALOG_MEDIUM_WIDTH,
            |ui, field, clicked| {
                files::path(ui.ctx(), files::beside(field), clicked, Dialog::folder)
                    .map(|path| path.display().to_string())
            },
        );
    });
}
