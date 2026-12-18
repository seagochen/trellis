//! A desktop program's shell, the same in every program built on Trellis: the
//! frame around what the program shows. The program gives its words, its icons, its menu
//! entries and what each part holds, through closures over a [`title_bar::Slot`] or a
//! [`workbench::Part`]; where things go, their sizes and colours are the shell's.
//!
//! - [`title_bar`]: the title bar a program draws: its layout ([`TitleBar`]), the window's
//!   buttons, the space that moves and maximizes it, the system's frame kept on Windows;
//! - [`sizing`]: the window's content at the size asked for around the caption Windows gives
//!   it;
//! - [`menu_bar`]: the menus' names in the title bar and their menus;
//! - [`command_centre`](mod@command_centre): the box in the title bar's middle;
//! - [`workbench`]: the status bar, activity bar, side bar, auxiliary bar, panel and editing
//!   area;
//! - [`panes`]: the editing area split into panes;
//! - [`welcome`]: a welcome page's column, heading, sections, start links and recent list;
//! - [`preferences`]: a preferences window whose changes apply at once.

pub mod command_centre;
pub mod menu_bar;
pub mod panes;
pub mod preferences;
pub mod sizing;
#[cfg(test)]
mod tests;
pub mod title_bar;
pub mod welcome;
pub mod workbench;

pub use command_centre::command_centre;
pub use menu_bar::{menu, menu_bar_item};
pub use panes::{MOST_PANES, Panes, Split};
pub use sizing::{Seen, Sizing, sizes_around_caption};
pub use title_bar::{Slot, TitleBar};
pub use workbench::{PanelShape, Part, SideWidth, StatusTone, Workbench};
