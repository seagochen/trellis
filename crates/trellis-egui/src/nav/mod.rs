//! Ways to move around a program, drawn in the look ([`crate::look`]): a program gives its
//! words, its icons and what each entry does; the rows, their states, sizes and accessible
//! names are drawn here.
//!
//! - [`menu`]: a menu's entries: items with a shortcut, a tick or the danger colour, submenus,
//!   group headings and separators;
//! - [`tabs`]: segmented controls, a flow's steps, tab rows with counts, editor tabs;
//! - [`rows`]: rows one picks from: a side navigation's rows and groups, a part's title, a
//!   section's foldable header, a tree's rows, quick input's rows, rows of two lines and the
//!   tool separator;
//! - [`bars`]: the activity bar's buttons and the status bar's items.

pub mod bars;
pub mod menu;
pub mod rows;
pub mod tabs;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Rect, Ui};

use crate::look::{BADGE_HEIGHT, DisabledStyle, LABEL_SIZE, MIX_INAPPLICABLE, Palette, SPACE_S, SPACE_XS, VEIL_HOVER};

pub use bars::{
    StatusEmphasis, activity_foot, activity_item, activity_item_inked, activity_text_item, status_item, status_spinner,
};
pub use menu::{
    MENU_CLOSE, MenuItem, danger_menu_item, menu_heading, menu_item, menu_popup, menu_separator, submenu_item,
};
pub use rows::{
    RowEdit, TREE_ICON_LEFT, TREE_ROW_LEAD, TREE_TWISTIE_LEFT, TreeRow, detail_row, nav_group, nav_item, part_title,
    quick_row, row_background, row_fill, section_header, tool_separator, tree_loading_row, tree_name_width,
    tree_row_editing, tree_row_trailing_room,
};
pub use tabs::{EditorTab, Segment, TabResponse, editor_tab, segmented, steps, tab, tab_bar};

/// `text` laid out on one line in `size`-point text, uncoloured: its colour is the one it is
/// painted in ([`paint_line`], or the ink given to `Painter::galley`), so a row may choose it
/// after its response (hovered, open) without laying the text out again.
pub(crate) fn line(ui: &Ui, text: &str, size: f32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::PLACEHOLDER)
}

/// The name of a part one acts on (a menu entry, a tab, a row) laid out as [`line`] does:
/// in the look's [`DisabledStyle`] while it has one ([`DisabledStyle::text_format`]).
pub(crate) fn name_line(ui: &Ui, text: &str, size: f32) -> Arc<Galley> {
    match DisabledStyle::of(ui) {
        Some(style) => {
            let format = style.text_format(FontId::proportional(size));
            ui.painter().layout_job(egui::text::LayoutJob::single_section(text.to_owned(), format))
        }
        None => line(ui, text, size),
    }
}

/// The width `text` takes as a name ([`name_line`]) in the look, enabled or disabled: the
/// wider of its upright line and, where the look has a [`DisabledStyle`], its italic one with
/// the lean of its last letter (which the galley's size leaves out), so a part keeps one width.
pub(crate) fn name_width(ui: &Ui, text: &str, size: f32) -> f32 {
    let upright = line(ui, text, size).size().x;
    Palette::of(ui).disabled_style().map_or(upright, |style| {
        let format = style.text_format(FontId::proportional(size));
        let italic = ui.painter().layout_job(egui::text::LayoutJob::single_section(text.to_owned(), format));
        upright.max(italic.size().x).max(italic.mesh_bounds.max.x)
    })
}

/// Paint `galley` (laid out by [`line`]) in `ink`, with its left end at `x`, centred on
/// `rect`'s middle.
pub(crate) fn paint_line(ui: &Ui, galley: Arc<Galley>, x: f32, rect: Rect, ink: Color32) {
    let at = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, ink);
}

/// Text that does not apply (a disabled entry, a step not reached), over `ground`.
fn faint(palette: &Palette, ground: Color32) -> Color32 {
    palette.faint(palette.text_muted, ground, MIX_INAPPLICABLE)
}

/// A row's hover fill: a veil over whatever the row is on.
fn hover_fill(palette: &Palette) -> Color32 {
    palette.veil(VEIL_HOVER)
}

/// Under high contrast, the bar at the left of a chosen row: chosen shows by a shape, not
/// only by its fill's colour. Nothing in the other looks.
fn paint_chosen_bar(ui: &Ui, rect: Rect) {
    let palette = Palette::of(ui);
    if palette.is_high_contrast() {
        let bar = Rect::from_min_size(rect.left_top(), egui::vec2(palette.focus_width(), rect.height()));
        ui.painter().rect_filled(bar.shrink2(egui::vec2(0.0, SPACE_XS)), 0.0, palette.accent_ink);
    }
}

/// Under high contrast, the bar under a chosen tab, a line's width over its bottom edge.
fn paint_chosen_underline(ui: &Ui, rect: Rect) {
    let palette = Palette::of(ui);
    if palette.is_high_contrast() {
        let bar = Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - palette.focus_width()), rect.max);
        ui.painter().rect_filled(bar.shrink2(egui::vec2(SPACE_S, 0.0)), 0.0, palette.accent_ink);
    }
}

/// What a count badge says: the count, or 99+ past ninety-nine.
fn badge_text(count: usize) -> String {
    if count > 99 { "99+".to_string() } else { count.to_string() }
}

/// The width [`badge`] takes for `count`.
fn badge_width(ui: &Ui, count: usize) -> f32 {
    let galley = line(ui, &badge_text(count), LABEL_SIZE);
    (galley.size().x + SPACE_S).max(BADGE_HEIGHT)
}

/// A count in a pill on the chrome (a tab's problems, a view's changes) with its left end at
/// `left`, centred on `y`: [`Palette::accent`] carrying [`Palette::on_accent`], as a primary
/// button does (a badge over a picture takes [`crate::look::Tone::solid`]). Its width.
fn badge(ui: &Ui, left: f32, y: f32, count: usize) -> f32 {
    let palette = Palette::of(ui);
    let width = badge_width(ui, count);
    let galley = line(ui, &badge_text(count), LABEL_SIZE);
    let pill = Rect::from_min_size(egui::pos2(left, y - BADGE_HEIGHT / 2.0), egui::vec2(width, BADGE_HEIGHT));
    ui.painter().rect_filled(pill, BADGE_HEIGHT / 2.0, palette.accent);
    ui.painter().galley(pill.center() - galley.size() / 2.0, galley, palette.on_accent);
    width
}
