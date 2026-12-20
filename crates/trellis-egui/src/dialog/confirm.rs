//! The question before a step: its title, what the step does (and any field it needs), the
//! go-ahead button and Cancel.

use egui::{Context, Id, Ui};

use super::{Decision, Dialog, DialogKind, DialogWidth, confirm_actions};
use crate::controls::{Button, ButtonVariant, secondary_button};

/// What a [`confirm`] dialog asks: its title, the button that goes ahead (in `variant`: a
/// danger outline unless the step is not destructive) and its width.
#[derive(Clone, Debug)]
pub struct ConfirmSpec {
    /// The question.
    pub title: String,
    /// What the go-ahead button says.
    pub confirm_label: String,
    /// The go-ahead button's look.
    pub variant: ButtonVariant,
    /// The dialog's width.
    pub width: DialogWidth,
}

impl ConfirmSpec {
    /// A destructive step's question, in the narrow width.
    pub fn new(title: impl Into<String>, confirm_label: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            confirm_label: confirm_label.into(),
            variant: ButtonVariant::DangerOutline,
            width: DialogWidth::Narrow,
        }
    }

    /// The same question for a step that is not destructive.
    pub fn primary(self) -> Self {
        Self { variant: ButtonVariant::Primary, ..self }
    }

    /// The same question in a dialog `width` wide.
    pub fn width(self, width: DialogWidth) -> Self {
        Self { width, ..self }
    }
}

/// A question before a step: `spec`'s title, `body` (what the step does, and any field it
/// needs; it answers whether the step can go ahead now), then the go-ahead button and Cancel.
/// Enter goes ahead when it can. [`Decision::Confirmed`] once gone ahead with,
/// [`Decision::Cancelled`] once cancelled (Cancel, Esc or the close button), [`Decision::Open`]
/// while open. It is a [`DialogKind::Form`]: a click beside it keeps it open with whatever was
/// typed.
pub fn confirm(ctx: &Context, id: impl Into<Id>, spec: ConfirmSpec, body: impl FnOnce(&mut Ui) -> bool) -> Decision {
    let mut answer = Decision::Open;
    let ConfirmSpec { title, confirm_label, variant, width } = spec;
    let dialog = Dialog::new(id, title).width(width).kind(DialogKind::Form).show(ctx, |dialog| {
        let ready = dialog.body(body);
        dialog.footer(|ui, enter| {
            answer = confirm_actions(
                ui,
                ready,
                enter,
                |ui| Button::new(confirm_label).variant(variant).show(ui),
                |ui| secondary_button(ui, crate::words().text("trellis-cancel")),
            );
        });
    });
    if answer == Decision::Open && dialog.cancelled {
        answer = Decision::Cancelled;
    }
    answer
}
