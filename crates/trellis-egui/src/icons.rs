//! Icons drawn in white and tinted when drawn (homology#68): an SVG whose fills are white is
//! coloured whole by one tint, so one file serves every theme and state. The icons are the
//! program's (`egui::include_image!`); the program installs an SVG image loader
//! (`egui_extras::install_image_loaders` with its `svg` feature).

use egui::{Color32, ImageSource, Rect, Ui, Vec2};

/// Paint `icon` in `rect`, tinted `colour`.
pub fn paint(ui: &Ui, rect: Rect, icon: ImageSource<'_>, colour: Color32) {
    egui::Image::new(icon).tint(colour).fit_to_exact_size(rect.size()).paint_at(ui, rect);
}

/// `icon` `size` points square, tinted `colour`, to add as a widget.
pub fn image(icon: ImageSource<'_>, size: f32, colour: Color32) -> egui::Image<'_> {
    egui::Image::new(icon).tint(colour).fit_to_exact_size(Vec2::splat(size))
}
