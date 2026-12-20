//! A board of columns of cards dragged between them, and a progress track.

use egui::{Response, RichText, Ui, UiBuilder};

use crate::look::{
    CARD_RADIUS, KANBAN_COLUMN_MIN_WIDTH, KANBAN_MIN_HEIGHT, PROGRESS_HEIGHT, Palette, SPACE_S, SPACE_XS,
};

/// One column of a board: its title, its cards' items, and what an empty one says.
pub struct Column<T> {
    /// The column's title, shown with its count.
    pub title: String,
    /// One card per item.
    pub items: Vec<T>,
    /// What an empty column says.
    pub empty: String,
}

/// A card dropped on a [`kanban`] column this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped<T> {
    /// The card's payload (see [`kanban_card`]).
    pub item: T,
    /// The index of the column it was dropped on.
    pub column: usize,
}

/// A board: `columns` side by side, each its title and count over a drop zone whose cards
/// (`card`, one per item) scroll on their own; `id_salt` keeps the columns' scroll positions.
/// What was dropped this frame: a card's payload (see [`kanban_card`]) and the column it was
/// dropped on.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn kanban<T: Clone + Send + Sync + 'static>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    columns: &[Column<T>],
    mut card: impl FnMut(&mut Ui, &T),
) -> Option<Dropped<T>> {
    let mut dropped = None;
    let count = columns.len().max(1) as f32;
    let gap = ui.spacing().item_spacing;
    // Whole points: egui places each column at a whole point, so a fraction would add up.
    let width = ((ui.available_width() - gap.x * (count - 1.0)) / count).floor().max(KANBAN_COLUMN_MIN_WIDTH);
    let height = ui.available_height().max(KANBAN_MIN_HEIGHT);
    // egui lays the drop zone out with this frame's border but paints it with the widgets'
    // resting one, or the pressed line under a dragged card: room for the wider of the two.
    let widgets = &ui.visuals().widgets;
    let mut border = widgets.inactive.bg_stroke;
    border.width = border.width.max(widgets.active.bg_stroke.width);
    let frame = egui::Frame::new()
        .fill(Palette::of(ui).muted)
        .stroke(border)
        .corner_radius(CARD_RADIUS)
        .inner_margin(SPACE_S as i8);
    let inner = frame.total_margin().sum();
    ui.horizontal_top(|ui| {
        for (index, column) in columns.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(width);
                let title = ui
                    .horizontal(|ui| {
                        ui.label(RichText::new(&column.title).strong());
                        ui.label(RichText::new(column.items.len().to_string()).weak());
                    })
                    .response
                    .rect
                    .height();
                // What is left below the title row, inside the zone's border and margin.
                let body = (height - title - gap.y - inner.y).max(0.0);
                let (_, payload) = ui.dnd_drop_zone::<T, ()>(frame, |ui| {
                    ui.set_width(width - inner.x);
                    ui.set_min_height(body);
                    column_cards(ui, (&id_salt, index), column, body, &mut card);
                });
                if let Some(item) = payload {
                    dropped = Some(Dropped { item: (*item).clone(), column: index });
                }
            });
        }
    });
    dropped
}

/// A column's cards in their own scroll area `height` tall, or what an empty one says.
fn column_cards<T>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    column: &Column<T>,
    height: f32,
    card: &mut impl FnMut(&mut Ui, &T),
) {
    egui::ScrollArea::vertical().id_salt(id_salt).auto_shrink([false, false]).max_height(height).show(ui, |ui| {
        if column.items.is_empty() {
            crate::text::note(ui, &column.empty);
        }
        for item in &column.items {
            card(ui, item);
            ui.add_space(SPACE_XS);
        }
    });
}

/// A board's card around `contents`, its text taking no pointer so a click or drag anywhere
/// on it reaches the card (its buttons stay on top). `draggable`, it carries `payload` to
/// another column; then its response, for the page's own extras (a context menu). The payload
/// names the card itself (the item, or its id), not its place in a column: the program's
/// columns may change while it is dragged.
pub fn kanban_card<T: Clone + Send + Sync + 'static>(
    ui: &mut Ui,
    payload: &T,
    draggable: bool,
    contents: impl FnOnce(&mut Ui),
) -> Option<Response> {
    let sense = if draggable { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
    let scoped = ui.scope_builder(UiBuilder::new().sense(sense), |ui| {
        super::card(ui, |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            contents(ui);
        })
    });
    if !draggable {
        return None;
    }
    let response = scoped.response.on_hover_cursor(egui::CursorIcon::Grab);
    response.dnd_set_drag_payload(payload.clone());
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    Some(response)
}

/// How far something is, as a track across the width: `fraction` of it in the accent, in the
/// success colour once `complete`, over the muted fill.
pub fn progress_track(ui: &mut Ui, fraction: f32, complete: bool) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), PROGRESS_HEIGHT), egui::Sense::hover());
    let radius = PROGRESS_HEIGHT / 2.0;
    ui.painter().rect_filled(rect, radius, palette.muted);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let fill = if complete { palette.success } else { palette.accent };
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * fraction, rect.height()));
        ui.painter().rect_filled(filled, radius, fill);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, format!("{:.0}%", fraction * 100.0))
    });
    response
}
