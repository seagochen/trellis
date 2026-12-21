//! Data shown a row at a time, drawn in the look ([`crate::look`]) with the rows of
//! [`crate::nav`]:
//!
//! - [`rows`]: long lists of which only the rows in view are laid out (a log, a file list,
//!   a commit graph), each row on the one list background;
//! - [`table`](mod@table): a table of text cells from a [`table::TableModel`], drawn by
//!   [`table()`]: sorting, editing with the column's values offered, rows marked added or
//!   removed;
//! - [`quick`]: quick pick, VS Code's box over the editor: a field, rows matched by
//!   [`quick::fuzzy_score`], ↑ ↓ to choose, Enter to take, Esc or a click elsewhere to close;
//!   or a box by a target, ending in a row that creates what is typed.

pub mod quick;
pub mod rows;
pub mod table;
#[cfg(test)]
mod tests;

pub use quick::{
    QuickAnswer, QuickPick, QuickPickOptions, QuickPicked, QuickPlacement, QuickPopup, fuzzy_score, moved, pick_rows,
};
pub use rows::{list_row, text_row_height, virtual_rows};
pub use table::{RowMark, Sort, TableAction, TableModel, TableState, suggestions, table};
