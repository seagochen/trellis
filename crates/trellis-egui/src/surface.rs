//! Full-width surfaces with caller-supplied colours and content.
use egui::{Align, Color32, Frame, Layout, Margin, RichText, Stroke, Ui};

/// Padding around the message and its actions.
pub const BANNER_MARGIN: Margin = Margin::symmetric(12, 8);

/// Rounded card with a one-point border.
pub fn card_frame(fill: Color32, border: Color32, radius: u8, margin: Margin) -> Frame {
    Frame::new().fill(fill).stroke(Stroke::new(1.0, border)).corner_radius(radius).inner_margin(margin)
}

/// Use the available width inside the frame, after borders and padding.
pub fn card<R>(ui: &mut Ui, frame: Frame, contents: impl FnOnce(&mut Ui) -> R) -> R {
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// A wrapping message and inline actions. Reserve the right edge for the
/// optional dismiss button before measuring the remaining row.
pub fn banner(
    ui: &mut Ui,
    fill: Color32,
    ink: Color32,
    text: impl Into<RichText>,
    actions: impl FnOnce(&mut Ui),
    dismiss: Option<impl FnOnce(&mut Ui) -> bool>,
) -> bool {
    let text = text.into();
    card(ui, Frame::new().fill(fill).inner_margin(BANNER_MARGIN), |ui| {
        let line = |ui: &Ui| egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        let row = |ui: &mut Ui| {
            ui.allocate_ui_with_layout(line(ui), Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
                if !text.is_empty() {
                    ui.add(egui::Label::new(text.color(ink)).wrap());
                }
                actions(ui);
            });
        };
        if let Some(close) = dismiss {
            ui.allocate_ui_with_layout(line(ui), Layout::right_to_left(Align::Center), |ui| {
                let clicked = close(ui);
                row(ui);
                clicked
            })
            .inner
        } else {
            row(ui);
            false
        }
    })
}
