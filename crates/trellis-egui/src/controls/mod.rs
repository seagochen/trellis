//! The controls a program is built of, drawn in the look ([`crate::look`]): a program picks an
//! action's appearance and gives its words and icons; the states, sizes, focus ring and
//! accessible names are drawn here.
//!
//! - [`button`](mod@button): buttons by appearance ([`Button`]), frameless tool buttons
//!   ([`IconAction`]), the × that dismisses;
//! - [`link`]: links, alone or after an icon, the one way Trellis draws a link;
//! - [`combo`]: combo boxes, the one drop-down that picks a value, kept whole in a wrapping
//!   row, their lists made of menu items;
//! - [`field`]: labels, hints and errors, text and search inputs, path fields;
//! - [`number`]: a number typed or dragged, at a control's height;
//! - [`touch_text`]: any text edit answering a finger where the look is laid out for touch;
//! - [`chip`](mod@chip): small tinted tags, whole, cut or wrapped to a width, or painted where
//!   no widget is laid out;
//! - [`choice`]: sliders, continuous or over a few stops, toggles, captions that open a menu,
//!   and suggestion lists.

pub mod button;
pub mod chip;
pub mod choice;
pub mod combo;
pub mod field;
pub mod link;
pub mod number;
pub mod touch_text;

pub use button::{
    Button, ButtonVariant, IconAction, close_action, counted_action_width, danger_button, dismiss_button, icon_action,
    more_action, primary_button, secondary_button, wrap_before,
};
pub use chip::{Chip, paint_chip, tag_frame};
pub use choice::{Suggestion, slider, stepped_slider, suggestions, text_menu_button, toggle};
pub use combo::{ComboBox, combo_box, combo_option};
pub use field::{
    PathAction, PathFieldResponse, TextField, browse_field, field_error, field_hint, field_label, info, path_field,
    search_field, text_area, text_field,
};
pub use link::{icon_link, text_link};
pub use number::{NumberField, number_field};
pub use touch_text::{TextUse, show_text};
