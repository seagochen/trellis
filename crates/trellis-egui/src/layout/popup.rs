//! The list inside a popup (a quick pick's rows, suggestions, a choice list, the
//! notifications), as tall as what it lists up to a cap and scrolled past it.

use egui::Ui;

/// `contents` scrolling in a popup: as tall as they are up to `max_height`, scrolled past it.
///
/// egui lays a popup's area out in the size it had the frame before, so a scroll area that
/// took its height from the room left could only ever shrink: filtered down to one row and
/// back, or closed and opened again, it would stay one row high and cut off the rest. Its
/// height here comes from the contents and `max_height` alone, whatever was shown before.
pub(crate) fn popup_scroll<R>(ui: &mut Ui, max_height: f32, contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical().max_height(max_height).min_scrolled_height(max_height).show(ui, contents).inner
}
