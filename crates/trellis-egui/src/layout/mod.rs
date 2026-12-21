//! How a page is laid out, drawn in the look ([`crate::look`]):
//!
//! - [`enabled`]: the one entry that disables a part of a page;
//! - [`page`](mod@page): a page's fixed heading over a body that scrolls or fills the rest;
//! - [`heading`]: page and card titles;
//! - [`surface`]: cards, outlined boxes and wells, room around contents, a narrowed column, foldable cards and
//!   sections, stat tiles,
//!   copyable text, the fade over a scroll area with more below, cards chosen by a click;
//! - [`grid`]: cards in as many columns as fit;
//! - [`form`]: a form's rows, labels in a column of their own and controls lined up after them;
//! - [`kanban`](mod@kanban): a board of columns of cards, and a progress track;
//! - [`overlay`]: badges, caption bars and action bars over a picture;
//! - [`splitter`]: panels whose edge is dragged, and a bare edge to drag.

mod enabled;
pub mod form;
pub mod grid;
pub mod heading;
pub mod kanban;
pub mod overlay;
pub mod page;
mod popup;
pub mod splitter;
pub mod surface;
#[cfg(test)]
mod tests;

pub use enabled::enabled;
pub use form::{form_indent, form_row};
pub use grid::{card_grid, grid_columns};
pub use heading::{card_title, page_header};
pub use kanban::{Column, Dropped, kanban, kanban_card, progress_track};
pub use overlay::{
    OverlayBarAction, OverlayCorner, overlay_action_bar, overlay_badge, paint_overlay_bar, paint_overlay_caption,
};
pub use page::{Body, Page};
pub(crate) use popup::popup_scroll;
pub use splitter::{Side, Splitter, drag_edge};
pub use surface::{
    ChoiceCard, card, card_frame, choice_card, collapsible_card, collapsing, copy_block, framed, inset, more_below,
    narrow, option_card, outlined_frame, stat_tile, well,
};
