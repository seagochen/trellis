//! Long lists of which only the rows in view are laid out, so a list of a hundred thousand
//! rows scrolls as one of ten (an output panel, a file pane, a commit graph, a run log), and
//! the one row a list picks from.

use std::ops::Range;

use egui::{FontId, Response, ScrollArea, Sense, Ui};

use crate::nav::row_fill;

/// The rows of `area` in view out of `count`, each `row_height` high (item spacing aside),
/// drawn by `row` with its index; the range drawn, so a list that pages can ask for more
/// as its end comes into view.
pub fn virtual_rows(
    ui: &mut Ui,
    area: ScrollArea,
    row_height: f32,
    count: usize,
    mut row: impl FnMut(&mut Ui, usize),
) -> Range<usize> {
    area.show_rows(ui, row_height, count, |ui, range| {
        for index in range.clone() {
            row(ui, index);
        }
        range
    })
    .inner
}

/// The height of a line of text in `font`: a log's row.
pub fn text_row_height(ui: &Ui, font: &FontId) -> f32 {
    ui.fonts_mut(|fonts| fonts.row_height(font))
}

/// A row as wide as `ui`, `height` high, sensing `sense`, on the list's background: the
/// accent's soft tint when `selected` in a list with the keyboard (`focused`), the muted fill
/// when selected in one without, a veil under the pointer. Its response (its place is the
/// response's `rect`).
pub fn list_row(ui: &mut Ui, height: f32, sense: Sense, selected: bool, focused: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), sense);
    row_fill(ui, rect, selected, focused, response.hovered());
    response
}
