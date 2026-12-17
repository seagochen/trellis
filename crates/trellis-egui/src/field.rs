//! Form controls with spacing and text supplied by the application.
use crate::theme::Theme;
use egui::{Margin, TextBuffer, TextEdit, Ui};

/// A single-line input.
pub fn single(text: &mut dyn TextBuffer, margin: Margin) -> TextEdit<'_> {
    TextEdit::singleline(text).margin(margin)
}

/// A multiline input.
pub fn multiline(text: &mut dyn TextBuffer, margin: Margin) -> TextEdit<'_> {
    TextEdit::multiline(text).margin(margin)
}

/// A search input with a placeholder and requested width.
pub fn search(
    text: &mut dyn TextBuffer,
    hint: impl Into<egui::WidgetText>,
    width: f32,
    margin: Margin,
) -> TextEdit<'_> {
    single(text, margin).hint_text(hint).desired_width(width)
}

/// A wrapped hint or validation error below a field.
pub fn hint(ui: &mut Ui, text: &str, problem: bool, colours: Theme) {
    let colour = if problem { colours.danger } else { colours.text_muted };
    ui.add(egui::Label::new(egui::RichText::new(text).small().color(colour)).wrap());
}
