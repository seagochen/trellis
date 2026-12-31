//! The sizes and fixed colours of a program's shell: the title bar and its window buttons,
//! the command centre, the status bar, a workbench's side, auxiliary and panel areas, the menu
//! bar's menus, a welcome page and the preferences window.

use egui::{Color32, Margin};

use super::tokens::HEADLINE_SIZE;

/// The height of the title bar.
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// The height of the status bar.
pub const STATUS_BAR_HEIGHT: f32 = 24.0;
/// A workbench side bar's width at first. It holds a source-control branch row whole: a typical
/// branch name at [`TREE_NAME_MIN_WIDTH`](super::TREE_NAME_MIN_WIDTH) with the more button and sync
/// carrying its counts, and a short name with every action at [`ACTION_SIZE`](super::ACTION_SIZE)
/// buttons and [`LABEL_SIZE`](super::LABEL_SIZE) counts.
pub const SIDE_BAR_WIDTH: f32 = 280.0;
/// The least a workbench side bar is dragged to.
pub const SIDE_BAR_MIN_WIDTH: f32 = 170.0;
/// The strip of the editing area a side bar always leaves when the window narrows.
pub const EDITOR_MIN_WIDTH: f32 = 80.0;
/// The least width text is still read and edited in with a finger: a workbench laid out for touch
/// never leaves the editing area less, a bar covering it instead.
pub const EDITOR_TOUCH_WIDTH: f32 = 360.0;
/// A workbench auxiliary bar's width at first (an assistant at the right), and its least.
pub const AUXILIARY_WIDTH: f32 = 360.0;
/// See [`AUXILIARY_WIDTH`].
pub const AUXILIARY_MIN_WIDTH: f32 = 260.0;
/// A workbench panel's height at first (under the editing area), and the least it is dragged to.
pub const PANEL_HEIGHT: f32 = 200.0;
/// See [`PANEL_HEIGHT`].
pub const PANEL_MIN_HEIGHT: f32 = 90.0;
/// The room inside a workbench panel: its tab row runs to its top edge.
pub const PANEL_MARGIN: Margin = Margin { left: 8, right: 8, top: 0, bottom: 4 };
/// The least width of a menu bar's menu.
pub const MENU_BAR_MENU_WIDTH: f32 = 240.0;
/// The widest a title bar's command centre is, and the narrowest it is still shown.
pub const COMMAND_CENTRE_MAX_WIDTH: f32 = 600.0;
/// See [`COMMAND_CENTRE_MAX_WIDTH`].
pub const COMMAND_CENTRE_MIN_WIDTH: f32 = 120.0;
/// The share of the title bar's width the command centre takes, at most
/// [`COMMAND_CENTRE_MAX_WIDTH`].
pub const COMMAND_CENTRE_SHARE: f32 = 0.38;
/// A welcome page's title, its subtitle and a section's name.
pub const WELCOME_TITLE_SIZE: f32 = 32.0;
/// See [`WELCOME_TITLE_SIZE`].
pub const WELCOME_SUBTITLE_SIZE: f32 = HEADLINE_SIZE;
/// See [`WELCOME_TITLE_SIZE`].
pub const WELCOME_SECTION_SIZE: f32 = 19.0;
/// The widest a welcome page's column is.
pub const WELCOME_MAX_WIDTH: f32 = 960.0;
/// The side of a program's logo where it stands for the program: a welcome page, an About box.
pub const LOGO_SIZE: f32 = 64.0;
/// A preferences window's size at first.
pub const PREFERENCES_SIZE: f32 = 570.0;
/// The room macOS's three window buttons take at the title bar's left end.
pub const WINDOW_MAC_BUTTONS: f32 = 72.0;
/// The width of a title bar's window button.
pub const WINDOW_BUTTON_WIDTH: f32 = 44.0;
/// The most room a welcome page keeps above its column, however tall the page.
pub const WELCOME_TOP_MAX: f32 = 200.0;

/// A window's close button under the pointer, in both themes: red, as every system draws it.
pub const WINDOW_CLOSE_HOVER: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
/// A window's close button's mark on [`WINDOW_CLOSE_HOVER`].
pub const WINDOW_CLOSE_INK: Color32 = Color32::WHITE;
