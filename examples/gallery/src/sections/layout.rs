//! Layout: page headings, cards of each kind, a form of settings, a grid of figures, a card
//! grid, a board, overlays over a picture, a panel whose edge is dragged, an empty view and
//! paging.

use egui::{Id, Rect, RichText, Sense, Ui, UiBuilder, Vec2};
use trellis::egui::controls::{self, ButtonVariant};
use trellis::egui::icons::Icon;
use trellis::egui::layout::{self, Column, OverlayBarAction, OverlayCorner, Side, Splitter};
use trellis::egui::look::{self as tokens, Palette, Tone};
use trellis::egui::{empty, pager};

use super::{boxed, caption, group, sized};

/// What the page keeps: the board's columns, the choice card chosen, the pager's page, the
/// form's settings.
pub struct State {
    columns: Vec<Column<String>>,
    choice: usize,
    page: usize,
    folder: String,
    threads: u32,
    preview: bool,
}

impl Default for State {
    fn default() -> Self {
        let column = |title: &str, items: &[&str]| Column {
            title: title.to_string(),
            items: items.iter().map(|item| item.to_string()).collect(),
            empty: "Drop a card here".to_string(),
        };
        Self {
            columns: vec![
                column("To label", &["batch 07", "batch 08", "batch 09"]),
                column("In review", &["batch 05"]),
                column("Done", &[]),
            ],
            choice: 0,
            page: 2,
            folder: "/data/projects".to_string(),
            threads: 0,
            preview: true,
        }
    }
}

/// The pages the pager pages through.
const PAGES: usize = 5;

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Page headings", |ui| {
        layout::page_header(ui, "Street scenes", Some("12 480 images · 4 classes"), |_| {});
        layout::page_header(ui, "Runs", Some("page_header: actions at the right"), |ui| {
            controls::primary_button(ui, "New run");
        });
        ui.add_space(tokens::SPACE_S);
    });
    group(ui, "Cards", |ui| cards(ui, state));
    group(ui, "Form", |ui| form(ui, state));
    group(ui, "Grid of figures", figures);
    group(ui, "Card grid", |ui| {
        let items: Vec<String> = (1..=8).map(|at| format!("Project {at}")).collect();
        sized(ui, 220.0, |ui| {
            layout::card_grid(ui, &items, Vec2::new(200.0, 80.0), |ui, rect, item| grid_card(ui, rect, item));
        });
    });
    group(ui, "Board", |ui| board(ui, state));
    group(ui, "Overlays over a picture", overlays);
    group(ui, "Splitter", |ui| {
        caption(ui, "Drag the panel's edge: it stays between 120 and 360 points.");
        boxed(ui, 160.0, |ui| {
            Splitter::new("gallery-splitter", Side::Left, 200.0, 120.0..=360.0).show(ui, |ui| {
                ui.label("A panel whose edge is dragged.");
            });
            layout::inset(tokens::shell::PANEL_MARGIN).show(ui, |ui| ui.label("What is left."));
        });
    });
    group(ui, "Empty view and paging", |ui| {
        boxed(ui, 220.0, |ui| {
            empty::empty_state(
                ui,
                Some(Icon::ImageStack),
                Some("No images yet"),
                "Import a folder of images to begin.",
                |ui| {
                    controls::Button::new("Import").icon(Icon::Import).variant(ButtonVariant::Primary).show(ui);
                },
            );
        });
        ui.add_space(tokens::SPACE_S);
        ui.horizontal(|ui| {
            let caption = format!("Page {} of {PAGES}", state.page);
            let step = pager::pager(ui, caption, state.page > 1, state.page < PAGES, |ui, step, enabled| {
                let icon = if step == pager::Step::Previous { Icon::ChevronLeft } else { Icon::ChevronRight };
                layout::enabled(ui, enabled, |ui| controls::icon_action(ui, icon, &format!("{step:?}"))).inner.clicked()
            });
            match step {
                Some(pager::Step::Previous) => state.page -= 1,
                Some(pager::Step::Next) => state.page += 1,
                None => {}
            }
        });
    });
}

/// A form of settings: labels in their column (a long one wrapped within it), the controls
/// lined up after them, a hint under the controls.
fn form(ui: &mut Ui, state: &mut State) {
    ui.vertical(|ui| {
        ui.set_width(tokens::DIALOG_MEDIUM_WIDTH);
        layout::form_row(ui, "Data folder", |ui| {
            ui.add(controls::text_field(&mut state.folder).desired_width(tokens::shell::SIDE_BAR_WIDTH));
        });
        layout::form_row(ui, "Inference threads", |ui| {
            ui.add(controls::number_field(&mut state.threads).range(0..=64));
        });
        layout::form_indent(ui, |ui| controls::field_hint(ui, "0 uses every core.", false));
        layout::form_row(ui, "Show a preview of each image while importing", |ui| {
            controls::toggle(ui, &mut state.preview, "Preview");
        });
    });
}

/// A grid of figures, its cells kept apart by the look's grid gap.
fn figures(ui: &mut Ui) {
    egui::Grid::new("gallery-figures").num_columns(3).spacing(tokens::GRID_GAP).show(ui, |ui| {
        for row in [["Class", "Images", "Boxes"], ["car", "4 210", "18 342"], ["person", "3 977", "9 105"]] {
            for cell in row {
                ui.label(cell);
            }
            ui.end_row();
        }
    });
}

/// A card, a folding card, stat tiles, a block to copy, choice and option cards.
fn cards(ui: &mut Ui, state: &mut State) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(tokens::DIALOG_NARROW_WIDTH);
            layout::card(ui, |ui| {
                layout::card_title(ui, "A card");
                ui.label("On the surface, with the card's margin and radius.");
            });
            ui.add_space(tokens::SPACE_S);
            layout::surface::collapsible_card(ui, "gallery-collapsible", "Advanced", Some("3 options"), |ui| {
                ui.label("What was folded away.");
            });
            ui.add_space(tokens::SPACE_S);
            layout::collapsing("Log").id_salt("gallery-collapsing").default_open(true).show(ui, |ui| {
                ui.label("A section folded under its title, marked with the look's chevron.");
            });
            ui.add_space(tokens::SPACE_S);
            layout::surface::copy_block(ui, "Command", "cargo run -p trellis-gallery");
        });
        ui.add_space(tokens::SPACE_XL);
        ui.vertical(|ui| {
            ui.set_width(tokens::DIALOG_MEDIUM_WIDTH);
            ui.horizontal(|ui| {
                layout::surface::stat_tile(ui, "Precision", "0.912");
                layout::surface::stat_tile(ui, "Recall", "0.874");
                layout::surface::stat_tile(ui, "mAP", "0.861");
            });
            ui.add_space(tokens::SPACE_S);
            // Columns give each card its own share, since a choice card fills the width it is given.
            ui.columns(2, |columns| {
                for (at, (ui, (title, about))) in columns
                    .iter_mut()
                    .zip([("From a folder", "Copy images in"), ("From a dataset", "COCO or YOLO")])
                    .enumerate()
                {
                    let chosen = layout::surface::choice_card(ui, state.choice == at, |ui| {
                        ui.label(RichText::new(title).strong());
                        caption(ui, about);
                    });
                    if chosen.clicked() {
                        state.choice = at;
                    }
                }
            });
            ui.add_space(tokens::SPACE_S);
            // Not selectable: never chosen, while the link in it still works.
            layout::ChoiceCard::new(false).selectable(false).show(ui, |ui| {
                ui.label(RichText::new("From a remote runner").strong());
                ui.horizontal(|ui| {
                    caption(ui, "No runner connected.");
                    controls::text_link(ui, "Connect one");
                });
            });
            ui.add_space(tokens::SPACE_S);
            layout::surface::option_card(ui, Icon::Export, "Export", "Write the labels in a dataset format");
            layout::enabled(ui, false, |ui| {
                layout::surface::option_card(ui, Icon::Merge, "Merge", "Not available for this project")
            });
        });
    });
}

/// A card filling `rect`, a cell of the card grid, titled `title`.
fn grid_card(ui: &mut Ui, rect: Rect, title: &str) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        layout::card(ui, |ui| {
            // What is left inside the card's border and margin, whatever the theme's line.
            ui.set_min_height(ui.available_height());
            layout::card_title(ui, title);
            caption(ui, "320 images");
        });
    });
}

/// A board of three columns whose cards are dragged between them.
fn board(ui: &mut Ui, state: &mut State) {
    caption(ui, "Drag a card to another column.");
    let mut dropped = None;
    sized(ui, tokens::KANBAN_MIN_HEIGHT, |ui| {
        dropped = layout::kanban(ui, "gallery-board", &state.columns, |ui, item| {
            layout::kanban_card(ui, item, true, |ui| {
                ui.label(item.as_str());
                layout::progress_track(ui, 0.4, false);
            });
        });
    });
    if let Some(layout::Dropped { item, column: to }) = dropped {
        for column in &mut state.columns {
            column.items.retain(|kept| kept != &item);
        }
        if let Some(column) = state.columns.get_mut(to) {
            column.items.push(item);
        }
    }
    ui.add_space(tokens::SPACE_S);
    ui.horizontal(|ui| {
        ui.set_width(tokens::DIALOG_NARROW_WIDTH);
        layout::progress_track(ui, 1.0, true);
    });
    caption(ui, "progress_track, complete.");
}

/// A stand-in picture with badges, a name bar, an action bar and a caption over it.
fn overlays(ui: &mut Ui) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        for at in 0..3 {
            let size = Vec2::new(360.0, 202.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, tokens::RADIUS_SMALL, palette.canvas);
            painter.circle_filled(rect.center(), rect.height() / 4.0, palette.overlay_neutral);
            if at == 0 {
                layout::overlay_badge(ui, rect, OverlayCorner::TopLeft, "Reviewed", Tone::Success, None);
                layout::overlay_badge(ui, rect, OverlayCorner::TopRight, "3", Tone::Info, Some(Icon::Tag.into()));
                layout::paint_overlay_bar(&painter, rect, "IMG_0042.jpg");
            } else if at == 1 {
                layout::overlay_badge(ui, rect, OverlayCorner::TopLeft, "Rejected", Tone::Danger, None);
                let action = OverlayBarAction {
                    id: Id::new("gallery-overlay-action"),
                    text: "Use",
                    clickable: true,
                    hover_text: Some("Use this caption"),
                };
                layout::overlay_action_bar(ui, rect, "Candidate 2 of 4", Some(action));
            } else {
                layout::overlay_badge(ui, rect, OverlayCorner::TopRight, "Muted", Tone::Muted, None);
                layout::paint_overlay_caption(
                    &painter,
                    rect,
                    "A cyclist waits at a crossing in the rain.",
                    tokens::OVERLAY_SIZE,
                );
            }
            ui.add_space(tokens::SPACE_L);
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, Rect, Shape, Vec2};
    use trellis::egui::look::Theme;

    use super::grid_card;

    /// The bounds of every shape painted, nested ones included.
    fn painted(shapes: &[egui::epaint::ClippedShape]) -> Vec<Rect> {
        fn walk(shape: &Shape, out: &mut Vec<Rect>) {
            match shape {
                Shape::Vec(list) => list.iter().for_each(|inner| walk(inner, out)),
                other => out.push(other.visual_bounding_rect()),
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|clipped| walk(&clipped.shape, &mut out));
        out
    }

    /// A card in a cell of the grid keeps to its cell in every theme, its border whole where
    /// high contrast widens it.
    #[test]
    fn a_grid_card_keeps_to_its_cell_in_every_theme() {
        let cell = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(240.0, 80.0));
        for theme in Theme::ALL {
            let ctx = egui::Context::default();
            theme.install(&ctx);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                grid_card(ui, cell, "Project 1");
            });
            output.textures_delta.clear();
            for bounds in painted(&output.shapes).into_iter().filter(|bounds| bounds.is_positive()) {
                assert!(cell.expand(0.01).contains_rect(bounds), "{theme:?}: {bounds:?} leaves the cell {cell:?}");
            }
        }
    }
}
