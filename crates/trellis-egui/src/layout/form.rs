//! A form of settings laid out in rows: each row's label in a column of its own
//! ([`FORM_LABEL_WIDTH`] wide, a long label wrapped within it), its controls lined up after it,
//! and what explains them (a hint, a second control) under the controls, past the label
//! column. The rows of every form start their controls at the same place, so a dialog of
//! settings reads as one column of labels and one of controls in every language.
//!
//! ```
//! # fn form(ui: &mut egui::Ui, threads: &mut String) {
//! use trellis_egui::controls::{field_hint, text_field};
//! use trellis_egui::layout::{form_indent, form_row};
//!
//! form_row(ui, "Inference threads", |ui| ui.add(text_field(threads)));
//! form_indent(ui, |ui| field_hint(ui, "0 uses every core.", false));
//! # }
//! ```
//!
//! Other grids (a table of figures, a matrix of switches) keep their cells apart by
//! [`GRID_GAP`](crate::look::GRID_GAP).

use egui::{Align, InnerResponse, Layout, RichText, Ui, Vec2};

use crate::look::{Density, FORM_LABEL_GAP, FORM_LABEL_WIDTH};

/// One row of a form: `label` (strong) in the label column, wrapped within it and level with
/// the first line of the controls, then the controls `content` draws, starting where every
/// row's controls start. What `content` gave, with the label's response, which a control can
/// be `labelled_by`.
pub fn form_row<R>(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let (label, inner) = ui
        .horizontal_top(|ui| {
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = FORM_LABEL_GAP;
            let label = ui
                .allocate_ui_with_layout(
                    Vec2::new(FORM_LABEL_WIDTH, Density::of(ui).control_height()),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_size(Vec2::new(FORM_LABEL_WIDTH, Density::of(ui).control_height()));
                        ui.add(egui::Label::new(RichText::new(label).strong()).wrap())
                    },
                )
                .inner;
            ui.spacing_mut().item_spacing.x = gap;
            (label, content(ui))
        })
        .inner;
    InnerResponse::new(inner, label)
}

/// What `content` draws under a [`form_row`]'s controls, starting where they start, one item
/// under another: a hint, a second line of controls. What `content` gave, with the
/// response of the whole indented line.
pub fn form_indent<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.horizontal_top(|ui| {
        ui.add_space(FORM_LABEL_WIDTH + FORM_LABEL_GAP);
        ui.vertical(content).inner
    })
}

#[cfg(test)]
mod tests {
    use egui::{Rect, Shape};

    use super::*;
    use crate::look::{Theme, contrast_ratio};

    /// Every row's controls start at one place, past the label column, a long label wrapped
    /// within it and a short one level with its controls; what goes under the controls starts
    /// there too; the labels read on the page in every theme. A row's response is its label's.
    #[test]
    fn a_form_s_controls_line_up_past_its_label_column_in_every_theme() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let ctx = crate::testing::in_theme(theme);
            let mut placed = [Rect::NOTHING; 3];
            let mut left = 0.0;
            let mut label = Rect::NOTHING;
            let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| {
                left = ui.min_rect().left();
                let mut text = String::new();
                let row = form_row(ui, "Name", |ui| ui.add(crate::controls::text_field(&mut text)).rect);
                (placed[0], label) = (row.inner, row.response.rect);
                let long = "A label much longer than its column, wrapped over lines";
                placed[1] = form_row(ui, long, |ui| crate::controls::secondary_button(ui, "Browse").rect).inner;
                placed[2] = form_indent(ui, |ui| ui.label("A hint under the controls").rect).inner;
            });
            let start = left + FORM_LABEL_WIDTH + FORM_LABEL_GAP;
            assert!(label.left() >= left - 0.5 && label.right() <= start, "{}: {label:?}", theme.label());
            for rect in placed {
                assert!((rect.left() - start).abs() < 0.5, "{}: {rect:?} starts at {start}", theme.label());
            }
            let labels: Vec<Rect> = crate::testing::shapes(&output.shapes)
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Text(text) if text.galley.text() != "A hint under the controls" => {
                        let ink = text.galley.job.sections[0].format.color;
                        let ink = if ink == egui::Color32::PLACEHOLDER { text.fallback_color } else { ink };
                        let ratio = contrast_ratio(ink, palette.page);
                        assert!(ratio >= palette.ink_floor(), "{}: {ratio:.2}", theme.label());
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .collect();
            let name = labels.iter().find(|rect| rect.left() < start && rect.height() < crate::look::CONTROL_HEIGHT);
            let name = name.expect("the short label");
            assert!(
                (name.center().y - placed[0].center().y).abs() <= 1.5,
                "{}: {name:?} {:?}",
                theme.label(),
                placed[0]
            );
            let long = labels.iter().find(|rect| rect.height() > name.height() * 1.5).expect("the long label");
            assert!(long.right() <= left + FORM_LABEL_WIDTH + 0.5, "{}: {long:?}", theme.label());
        }
    }
}
