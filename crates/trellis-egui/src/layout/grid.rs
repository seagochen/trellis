//! Cards in as many columns as fit: each at least a
//! least width, all of a row as wide, the gap the spacing scale's.

use egui::{Rect, Sense, Ui, Vec2};

use crate::look::{SPACE_L, SPACE_XXS};

/// How many cards at least `least` wide fit across `width` with the grid's gap, and their
/// width.
pub fn grid_columns(width: f32, least: f32) -> (usize, f32) {
    let columns = (((width + SPACE_L) / (least + SPACE_L)).floor() as usize).max(1);
    (columns, ((width - SPACE_L * (columns - 1) as f32) / columns as f32).max(1.0))
}

/// `items` in a scrolling grid of cards at least `cell.x` wide and `cell.y` tall, each drawn
/// by `card` in its rect (room kept at the edges for a hover shadow).
pub fn card_grid<T>(ui: &mut Ui, items: &[T], cell: Vec2, mut card: impl FnMut(&mut Ui, Rect, &T)) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(SPACE_XXS);
        let width = ui.available_width() - 2.0 * SPACE_XXS;
        let (columns, card_width) = grid_columns(width, cell.x);
        for row in items.chunks(columns) {
            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, cell.y), Sense::hover());
            for (column, item) in row.iter().enumerate() {
                let left = row_rect.left() + SPACE_XXS + column as f32 * (card_width + SPACE_L);
                let rect = Rect::from_min_size(egui::pos2(left, row_rect.top()), Vec2::new(card_width, cell.y));
                card(ui, rect, item);
            }
            ui.add_space(SPACE_L);
        }
    });
}
