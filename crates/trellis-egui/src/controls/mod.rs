//! The controls a program is built of, drawn in the look ([`crate::look`]): a program picks an
//! action's appearance and gives its words and icons; the states, sizes, focus ring and
//! accessible names are drawn here.
//!
//! - [`button`](mod@button): buttons by appearance, icon and tool buttons, the × that dismisses;
//! - [`link`]: links, alone or after an icon, the one way Trellis draws a link;
//! - [`combo`]: combo boxes kept whole in a wrapping row, their lists made of menu items;
//! - [`field`]: labels, hints and errors, text and search inputs, path fields;
//! - [`number`]: a number typed or dragged, at a control's height;
//! - [`chip`](mod@chip): small tinted tags, whole, cut or wrapped to a width, or painted where
//!   no widget is laid out;
//! - [`choice`]: sliders, toggles, choice lists, captions that open a menu, and suggestion
//!   lists.

pub mod button;
pub mod chip;
pub mod choice;
pub mod combo;
pub mod field;
pub mod link;
pub mod number;

pub use button::{
    ButtonVariant, button, close_action, compact_button, compact_icon_text_button, counted_action,
    counted_action_width, danger_button, dismiss_button, enabled_button, icon_action, icon_action_lit, icon_button,
    icon_text_button, more_action, primary_button, refresh, secondary_button, styled, tool_button, wrap_before,
};
pub use chip::{chip, chip_fitted, chip_wrapped, paint_chip, tag_frame};
pub use choice::{
    Suggestion, choice_menu, selection_popup, slider, slider_enabled, suggestions, text_choice_menu, text_menu_button,
    toggle,
};
pub use combo::{ComboBox, combo_box, combo_option};
pub use field::{
    PathAction, browse_field, field_error, field_hint, field_label, info, path_field, search_field, text_area,
    text_field,
};
pub use link::{icon_link, text_link};
pub use number::{NumberField, number_field};
