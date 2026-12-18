//! Icons: every icon of the set, by name, at 16, 20, 24 and 40 points, at rest, hovered and
//! disabled, inked as the tool buttons ink them (24 and up with the depth copy).

use egui::{Align2, Color32, FontId, Rect, Sense, Ui, Vec2};
use trellis::egui::icons::{self, Icon};
use trellis::egui::look::{self as tokens, Palette};

use super::{caption, group};

/// The sizes every icon is drawn at.
const SIZES: [f32; 4] = [16.0, 20.0, 24.0, 40.0];
/// A cell's width: the four sizes side by side.
const CELL_WIDTH: f32 = 148.0;
/// A state's row: as tall as the largest size and its depth copy.
const ROW: f32 = 44.0;

/// The states drawn, as (name, fill behind, ink), as `controls::icon_action` draws them.
fn states(palette: &Palette) -> [(&'static str, Option<Color32>, Color32); 3] {
    [
        ("rest", None, palette.text_muted),
        ("hover", Some(palette.muted), palette.text),
        ("disabled", None, tokens::mix(palette.text_muted, palette.surface, tokens::MIX_FAINT)),
    ]
}

/// Draw the page.
pub fn show(ui: &mut Ui) {
    let palette = Palette::of(ui);
    let label = FontId::proportional(tokens::LABEL_SIZE);
    group(ui, &format!("{} icons", Icon::ALL.len()), |ui| {
        caption(
            ui,
            "Each cell: the icon's name, then at rest, hovered and disabled, each at 16, 20, 24 and 40 points.",
        );
        let columns =
            ((ui.available_width() + tokens::SPACE_S) / (CELL_WIDTH + tokens::SPACE_S)).floor().max(1.0) as usize;
        let height = tokens::LABEL_SIZE + tokens::SPACE_XS + ROW * 3.0;
        for row in Icon::ALL.chunks(columns) {
            let width = ui.available_width();
            let (strip, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            for (column, icon) in row.iter().enumerate() {
                let left = strip.left() + column as f32 * (CELL_WIDTH + tokens::SPACE_S);
                let cell = Rect::from_min_size(egui::pos2(left, strip.top()), Vec2::new(CELL_WIDTH, height));
                paint_cell(ui, cell, *icon, &palette, &label);
            }
            ui.add_space(tokens::SPACE_M);
        }
    });
}

/// One icon's cell: its name, and its three states at the four sizes.
fn paint_cell(ui: &Ui, cell: Rect, icon: Icon, palette: &Palette, label: &FontId) {
    let painter = ui.painter();
    painter.text(cell.left_top(), Align2::LEFT_TOP, icon.name(), label.clone(), palette.text);
    let mut top = cell.top() + tokens::LABEL_SIZE + tokens::SPACE_XS;
    for (_, fill, ink) in states(palette) {
        let mut left = cell.left();
        for size in SIZES {
            let rect = Rect::from_min_size(egui::pos2(left, top + (ROW - size) / 2.0), Vec2::splat(size));
            if let Some(fill) = fill {
                painter.rect_filled(rect.expand(tokens::SPACE_XXS), tokens::RADIUS_SMALL, fill);
            }
            icons::paint(painter, rect, icon, ink);
            left += size + tokens::SPACE_S;
        }
        top += ROW;
    }
}
