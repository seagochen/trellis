//! Dialogs: the builder in each width and kind, with a body and its footer's buttons, and the
//! question asked before a step that cannot be undone.

use egui::{Id, Ui};
use trellis::egui::controls;
use trellis::egui::dialog::{self, ConfirmSpec, Dialog, DialogKind, DialogWidth};
use trellis::egui::look as tokens;
use trellis::egui::{nav, words};

use super::{caption, group};

/// Which dialogs are open, and how the builder's is set up.
pub struct State {
    open: bool,
    confirm: bool,
    width: DialogWidth,
    kind: DialogKind,
    name: String,
    answer: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            confirm: false,
            width: DialogWidth::Medium,
            kind: DialogKind::Form,
            name: "Street scenes".to_string(),
            answer: String::new(),
        }
    }
}

impl State {
    /// As a PNG shows it: the builder's dialog open.
    pub fn for_shot() -> Self {
        Self { open: true, ..Self::default() }
    }
}

/// Draw the page, and the dialogs open.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Dialog builder", |ui| {
        ui.horizontal(|ui| {
            let widths =
                [(DialogWidth::Narrow, "Narrow"), (DialogWidth::Medium, "Medium"), (DialogWidth::Wide, "Wide")];
            if let Some(width) = nav::segmented(ui, state.width, &widths) {
                state.width = width;
            }
            ui.add_space(tokens::SPACE_L);
            let kinds =
                [(DialogKind::Form, "Form"), (DialogKind::Explanation, "Explanation"), (DialogKind::Media, "Media")];
            if let Some(kind) = nav::segmented(ui, state.kind, &kinds) {
                state.kind = kind;
            }
        });
        caption(ui, "A form keeps what was typed when the backdrop is clicked; an explanation or a picture closes.");
        ui.horizontal(|ui| {
            if controls::primary_button(ui, "Open the dialog").clicked() {
                state.open = true;
            }
            if controls::danger_button(ui, "Ask before deleting").clicked() {
                state.confirm = true;
            }
            if !state.answer.is_empty() {
                caption(ui, &state.answer);
            }
        });
    });
    let ctx = ui.ctx().clone();
    if state.open {
        builder(&ctx, state);
    }
    if state.confirm {
        let spec = ConfirmSpec::new("Delete 3 images?", words().text("trellis-delete"));
        let answer = dialog::confirm(&ctx, Id::new("gallery-confirm"), spec, |ui| {
            ui.label("They go to the trash, with their labels.");
            true
        });
        if let Some(confirmed) = answer {
            state.confirm = false;
            state.answer = if confirmed { "Deleted." } else { "Kept." }.to_string();
        }
    }
}

/// The builder's dialog: a field in its body, Save and Cancel in its footer.
fn builder(ctx: &egui::Context, state: &mut State) {
    let trellis = words();
    let shown = Dialog::new(Id::new("gallery-dialog"), "Rename the project").width(state.width).kind(state.kind).show(
        ctx,
        |dialog| {
            dialog.body(|ui| {
                controls::field_label(ui, "Name", true);
                ui.add(controls::text_field(&mut state.name).desired_width(f32::INFINITY));
                controls::field_hint(ui, "Enter saves, Esc or the × closes without saving.", false);
            });
            let ready = !state.name.trim().is_empty();
            dialog.footer(|ui, enter| {
                dialog::confirm_actions(
                    ui,
                    ready,
                    enter,
                    |ui| {
                        controls::enabled_button(
                            ui,
                            ready,
                            trellis.text("trellis-save"),
                            controls::ButtonVariant::Primary,
                        )
                    },
                    |ui| controls::secondary_button(ui, trellis.text("trellis-cancel")),
                )
            })
        },
    );
    if shown.cancelled || shown.inner.is_some() {
        state.open = false;
        state.answer = match shown.inner {
            Some(true) => format!("Renamed to {}.", state.name),
            _ => "Not renamed.".to_string(),
        };
    }
}
