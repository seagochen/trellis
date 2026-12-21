//! History: a bounded undo stack over a list of shapes, its steps shown.

use egui::Ui;
use trellis::egui::controls::{self, ButtonVariant};
use trellis::egui::history::History;
use trellis::egui::icons::Icon;
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Ink};

use super::{caption, group};

/// How many steps this example keeps: few, so the bound shows.
const STEPS: usize = 5;

/// The shapes drawn, and the history of what they were.
pub struct State {
    shapes: Vec<String>,
    history: History<Vec<String>>,
    added: usize,
}

impl Default for State {
    fn default() -> Self {
        let mut state = Self { shapes: Vec::new(), history: History::new(STEPS), added: 0 };
        for _ in 0..3 {
            state.add();
        }
        state
    }
}

impl State {
    /// Add a shape, the list before kept for undo.
    fn add(&mut self) {
        self.history.record(self.shapes.clone());
        self.added += 1;
        self.shapes.push(format!("box {}", self.added));
    }
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Undo and redo", |ui| {
        caption(ui, &format!("History::new({STEPS}): at most {STEPS} steps back; a new step forgets what was undone."));
        ui.horizontal(|ui| {
            if controls::secondary_button(ui, "Add a shape").clicked() {
                state.add();
            }
            let can_undo = state.history.can_undo();
            let undo = layout::enabled(ui, can_undo, |ui| controls::icon_action(ui, Icon::Undo, "Undo")).inner;
            if undo.on_hover_text("Undo").clicked() {
                state.history.undo(&mut state.shapes);
            }
            let can_redo = state.history.can_redo();
            let redo = layout::enabled(ui, can_redo, |ui| controls::icon_action(ui, Icon::Redo, "Redo")).inner;
            if redo.on_hover_text("Redo").clicked() {
                state.history.redo(&mut state.shapes);
            }
            if controls::Button::new("Clear history").variant(ButtonVariant::DangerGhost).compact().show(ui).clicked() {
                state.history.clear();
            }
        });
        ui.add_space(tokens::SPACE_S);
        ui.horizontal_wrapped(|ui| {
            ui.label("Now:");
            for shape in &state.shapes {
                controls::Chip::new(shape.as_str(), Ink::Accent).show(ui);
            }
        });
        ui.add_space(tokens::SPACE_S);
        caption(ui, &format!("{} steps back:", state.history.steps().len()));
        for (at, step) in state.history.steps().iter().enumerate().rev() {
            caption(ui, &format!("{}. [{}]", at + 1, step.join(", ")));
        }
    });
}
