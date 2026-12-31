//! The look's tokens: the widths of lines, the strengths of veils and mixes, the contrast
//! floors, and the spacing, radius, height and type scales with the sizes made from them.
//! The tokens of one domain are in its own module: [`chart`](super::chart),
//! [`annotate`](super::annotate), [`markdown`](super::markdown) and [`shell`](super::shell).
//! How they are named is in the [look's docs](super).

use egui::{Color32, Margin, Vec2};

use super::shell::{STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT};

/// The width of a border, a divider and an outline; under high contrast, of one as thick as
/// people with low vision need.
pub const LINE_WIDTH: f32 = 1.0;
/// See [`LINE_WIDTH`].
pub const LINE_WIDTH_HIGH: f32 = 2.0;
/// The width of the ring round what has the keyboard; under high contrast, of a bold one.
pub const FOCUS_WIDTH: f32 = 1.0;
/// See [`FOCUS_WIDTH`].
pub const FOCUS_WIDTH_HIGH: f32 = 3.0;
/// The width of a pressed button's border; under high contrast, twice the bold line.
pub const PRESS_WIDTH: f32 = 2.0;
/// See [`PRESS_WIDTH`].
pub const PRESS_WIDTH_HIGH: f32 = 2.0 * LINE_WIDTH_HIGH;
/// The width of an outline that calls for attention (a drop zone dragged over, a canvas
/// navigator's view): half again a line, under high contrast half again the bold line.
pub const EMPHASIS_WIDTH: f32 = 1.5 * LINE_WIDTH;
/// See [`EMPHASIS_WIDTH`].
pub const EMPHASIS_WIDTH_HIGH: f32 = 1.5 * LINE_WIDTH_HIGH;

/// How strong [`Palette::veil`](super::Palette::veil) is over a row or tool button under the
/// pointer, of 255.
pub const VEIL_HOVER: u8 = 0x14;
/// How strong the veil is over an item of a bar (the status bar, the menu bar) under the
/// pointer or opened.
pub const VEIL_BAR: u8 = 0x1A;
/// How strong the veil is over a tab's close button under the pointer.
pub const VEIL_CLOSE: u8 = 0x1F;
/// How strong the veil is over the title bar's command centre under the pointer.
pub const VEIL_FIELD: u8 = 0x0F;
/// How strong the veil is over every other row of a data table.
pub const VEIL_STRIPE: u8 = 0x0A;

/// How far ([`mix`](super::mix)) a solid fill moves towards
/// [`Palette::shade`](super::Palette::shade) under the pointer.
pub const MIX_HOVER: f32 = 0.12;
/// How far a solid fill moves towards [`Palette::shade`](super::Palette::shade) pressed.
pub const MIX_PRESS: f32 = 0.24;
/// How far a pressed fill moves past its hovered one: a primary button's, a danger outline's.
pub const MIX_PRESS_STEP: f32 = 0.18;
/// How far a disabled mark (a tool button's icon, a link) fades into its ground
/// ([`Palette::faint`](super::Palette::faint)).
pub const MIX_FAINT: f32 = 0.5;
/// How far text that does not apply (a disabled entry, a step not reached) fades into its
/// ground.
pub const MIX_INAPPLICABLE: f32 = 0.45;
/// How opaque egui draws a disabled `Ui` (its `disabled_alpha`): egui's own.
pub const DISABLED_OPACITY: f32 = 0.5;
/// See [`DISABLED_OPACITY`]: under high contrast, where a disabled control is not faded at all
/// but drawn in its own colours ([`DisabledStyle`](super::DisabledStyle)), so nested disabled
/// parts never fade twice.
pub const DISABLED_OPACITY_HIGH: f32 = 1.0;
/// The ink of a disabled control under high contrast in the light theme: a dark violet at
/// [`TEXT_CONTRAST`] on every ground, apart from the text, the accent and the tones
/// ([`DisabledStyle`](super::DisabledStyle)).
pub const DISABLED_INK_HIGH: Color32 = Color32::from_rgb(0x5C, 0x40, 0x70);
/// See [`DISABLED_INK_HIGH`]: in the dark theme, a light violet.
pub const DISABLED_INK_HIGH_DARK: Color32 = Color32::from_rgb(0xB6, 0x9E, 0xC6);
/// The width of a disabled control's dashed edge under high contrast.
pub const DISABLED_EDGE_WIDTH: f32 = 1.5;
/// How long each dash of a disabled control's edge is under high contrast.
pub const DISABLED_DASH: f32 = 4.0;
/// How long the gap between two dashes of a disabled control's edge is.
pub const DISABLED_DASH_GAP: f32 = 3.0;
/// How many steps [`Palette::faint`](super::Palette::faint) may take back towards the ink to keep
/// it readable.
pub const FAINT_STEPS: u8 = 8;
/// How far a help icon at rest fades into the surface, until the pointer is over it.
pub const MIX_RESTING: f32 = 0.18;
/// How far a tag's colour is mixed into the surface for its fill
/// ([`Palette::tint`](super::Palette::tint)) in the light themes.
pub const MIX_TINT: f32 = 0.14;
/// See [`MIX_TINT`]: in the dark themes, where a fainter tint would not show.
pub const MIX_TINT_DARK: f32 = 0.28;
/// How many steps a tag's colour may take towards the text's colour to read on its tint
/// ([`Palette::tag_ink`](super::Palette::tag_ink)).
pub const TAG_INK_STEPS: u8 = 8;
/// How many steps a colour scheme's left-out value takes towards the theme's text, surface
/// or built-in value until it keeps the contract ([`scheme`](super::scheme)).
pub const SCHEME_STEPS: u8 = 16;
/// How opaque a glass theme's page, surface and muted grounds are: enough that text keeps
/// [`TEXT_CONTRAST`] and quieter text [`INK_CONTRAST`] over a white or a black desktop.
pub const GLASS_ALPHA: u8 = 208;

/// The least contrast of body text on every ground, and of every text under high contrast:
/// WCAG's AAA.
pub const TEXT_CONTRAST: f32 = 7.0;
/// The least contrast quieter text and every ink drawn as text (a tone's, the accent's, a
/// tag's) keep on the grounds they sit on, their own soft fills included: WCAG's AA. Under
/// high contrast they keep [`TEXT_CONTRAST`] ([`Palette::ink_floor`](super::Palette::ink_floor)).
pub const INK_CONTRAST: f32 = 4.5;
/// The least contrast a control's edge (an input's, a checkbox's, a key cap's), and under high
/// contrast every border, keeps against the grounds beside it: WCAG 1.4.11's for what
/// identifies a control.
pub const EDGE_CONTRAST: f32 = 3.0;
/// The least contrast a divider or a card's edge keeps against the grounds beside it outside
/// high contrast: they only group what is readable on its own (WCAG 1.4.11 asks nothing of
/// them) and stay quiet, but never vanish, a glass one over any desktop included.
pub const DIVIDER_CONTRAST: f32 = 1.1;

/// Behind caption and candidate bands over images: dark enough for white text over white.
pub const OVERLAY_BACKDROP: Color32 = Color32::from_black_alpha(170);
/// Corner radius of badges and pills drawn over images.
pub const OVERLAY_RADIUS: u8 = RADIUS_SMALL;
/// Text drawn on the overlay backdrop.
pub const OVERLAY_TEXT: Color32 = Color32::WHITE;
/// The tint that leaves a picture's colours as they are, for `Painter::image`.
pub const NO_TINT: Color32 = Color32::WHITE;

/// The spacing scale: every gap, margin and padding is one of these.
pub const SPACE_XXS: f32 = 2.0;
/// See [`SPACE_XXS`].
pub const SPACE_XS: f32 = 4.0;
/// See [`SPACE_XXS`].
pub const SPACE_S: f32 = 8.0;
/// See [`SPACE_XXS`].
pub const SPACE_M: f32 = 12.0;
/// See [`SPACE_XXS`].
pub const SPACE_L: f32 = 16.0;
/// See [`SPACE_XXS`].
pub const SPACE_XL: f32 = 24.0;
/// See [`SPACE_XXS`].
pub const SPACE_XXL: f32 = 32.0;

/// Corner radii: of tags, key caps, badges and small parts.
pub const RADIUS_SMALL: u8 = 4;
/// Of controls: buttons, inputs, menus, tabs.
pub const RADIUS: u8 = 6;
/// Of cards, dialogs and windows.
pub const CARD_RADIUS: u8 = 8;

/// The height of a button, input or tab: one row of controls.
pub const CONTROL_HEIGHT: f32 = 28.0;
/// The height of a row of a tree, a list or a menu.
pub const ROW_HEIGHT: f32 = 24.0;
/// Side of a square tool button showing only an icon (`icon_action`), and the height of a
/// compact button over a canvas or in a bar.
pub const ACTION_SIZE: f32 = ROW_HEIGHT;
/// The least side of what a finger presses: a row, a tab, a button or a field of a program laid
/// out for touch ([`Density::Touch`](super::Density::Touch)).
pub const TOUCH_SIZE: f32 = 44.0;
/// Side of the small × that dismisses a notice or removes a row's thing.
pub const DISMISS_SIZE: f32 = 22.0;
/// The height of a slider's row: egui sizes the handle from it (a fifth each side of the centre).
pub const SLIDER_HEIGHT: f32 = 18.0;
/// The length of a stepped slider's tick under its rail, one at each stop.
pub const SLIDER_TICK: f32 = SPACE_XS;

/// The type scale: a page's title.
pub const TITLE_SIZE: f32 = 20.0;
/// An empty page's title, what the window waits for, a figure on a card.
pub const HEADLINE_SIZE: f32 = 18.0;
/// A card's, panel's or dialog's title.
pub const SECTION_SIZE: f32 = 15.0;
/// Body text, buttons and inputs: CJK glyphs need the half point.
pub const BODY_SIZE: f32 = 13.5;
/// Notes, hints and states: at 12 points CJK glyphs crowd.
pub const SMALL_SIZE: f32 = 12.5;
/// Captions of badges, counts and the status bar.
pub const LABEL_SIZE: f32 = 11.5;
/// Code and logs.
pub const CODE_SIZE: f32 = 13.0;
/// Text over images: at least 12 points so CJK glyphs stay legible.
pub const OVERLAY_SIZE: f32 = 12.0;

/// The inner margin of a text field people type in: with egui's 4 × 2, CJK glyphs touch
/// the border.
pub const FIELD_MARGIN: Margin = Margin::symmetric(8, 5);
/// A search box's.
pub const SEARCH_MARGIN: Margin = Margin::symmetric(12, 6);
/// Any text field's where fields are tapped ([`Density::Touch`](super::Density::Touch)): with a
/// line of body text, [`TOUCH_SIZE`] tall.
pub const FIELD_MARGIN_TOUCH: Margin = Margin::symmetric(12, 14);
/// The inner margin of a strip across a page or dialog: an error, a job.
pub const BANNER_MARGIN: Margin = Margin::symmetric(12, 8);
/// The padding around a tag's caption: a chip, a key cap.
pub const TAG_MARGIN: Margin = Margin::symmetric(6, 1);
/// The inner margin of a card.
pub const CARD_MARGIN: Margin = Margin::same(16);
/// The inner margin of a menu or popup.
pub const POPUP_MARGIN: Margin = Margin::same(4);
/// Room inside small boxes and strips: a view's tool strip, an attachment, a notebook cell.
pub const COMPACT_MARGIN: Margin = Margin::symmetric(SPACE_S as i8, SPACE_XS as i8);
/// Room around a line of words under a tool strip: a hint, a note, a legend.
pub const STRIP_MARGIN: Margin = Margin::symmetric(SPACE_S as i8, SPACE_XXS as i8);
/// The inner margin of a window or dialog.
pub const WINDOW_MARGIN: Margin = Margin::same(16);

/// Dialog widths: a question, a form, a wide form or table.
pub const DIALOG_NARROW_WIDTH: f32 = 380.0;
/// See [`DIALOG_NARROW_WIDTH`].
pub const DIALOG_MEDIUM_WIDTH: f32 = 560.0;
/// See [`DIALOG_NARROW_WIDTH`].
pub const DIALOG_WIDE_WIDTH: f32 = 860.0;

/// The room kept between a dialog and the window's edges.
pub const DIALOG_CLEARANCE: f32 = 64.0;
/// The height a dialog's title, padding and fixed footer take from its scrolling body.
pub const DIALOG_CHROME_HEIGHT: f32 = 180.0;
/// The height a dialog's footer takes below its body: its spacing, a button and the frame's
/// padding.
pub const DIALOG_FOOTER_ROOM: f32 = 64.0;

/// The widest a floating notice grows before its text wraps.
pub const TOAST_MAX_WIDTH: f32 = 460.0;
/// Side of the dot that gives a floating notice's tone.
pub const TOAST_DOT: f32 = 8.0;
/// How far over the window's bottom edge the lowest floating message stands: over a status
/// bar, by the gap that parts two messages.
pub const FLOOR_BASE: f32 = STATUS_BAR_HEIGHT + FLOOR_GAP;
/// The room between two floating messages stacked at the window's bottom.
pub const FLOOR_GAP: f32 = SPACE_S;

/// A choice list's narrowest width, and its widest and tallest before it scrolls.
pub const MENU_MIN_WIDTH: f32 = 120.0;
/// See [`MENU_MIN_WIDTH`].
pub const MENU_MAX_WIDTH: f32 = 320.0;
/// See [`MENU_MIN_WIDTH`].
pub const MENU_MAX_HEIGHT: f32 = 320.0;
/// The width of the notification centre's list, and its height before it scrolls.
pub const NOTIFICATIONS_WIDTH: f32 = 400.0;
/// See [`NOTIFICATIONS_WIDTH`].
pub const NOTIFICATIONS_HEIGHT: f32 = 360.0;
/// The width of a suggestion list under the text it completes, and its height before it scrolls.
pub const SUGGESTIONS_WIDTH: f32 = 360.0;
/// See [`SUGGESTIONS_WIDTH`].
pub const SUGGESTIONS_HEIGHT: f32 = 180.0;

/// A tall row of a side navigation (an icon and a page's name).
pub const NAV_ROW_HEIGHT: f32 = SPACE_XXL;
/// The height of a row of two lines (a name over where it is), tall enough for a finger.
pub const DETAIL_ROW_HEIGHT: f32 = ACTIVITY_SIZE;
/// How far a tree's level is set in past its parent's.
pub const TREE_INDENT: f32 = SPACE_S;
/// The room a tree row whose trailing controls can give way keeps for its name before them.
pub const TREE_NAME_MIN_WIDTH: f32 = 100.0;
/// The side of an activity bar's button, and the bar's width.
pub const ACTIVITY_SIZE: f32 = 48.0;
/// A tab's height in a tab strip (the editor's tabs), as a part's title row.
pub const TAB_HEIGHT: f32 = TITLE_BAR_HEIGHT;
/// The least width of an editor tab.
pub const TAB_MIN_WIDTH: f32 = 120.0;
/// The least width of a segment of a segmented control, and of a step.
pub const SEGMENT_MIN_WIDTH: f32 = 104.0;
/// The least width of a step of a flow.
pub const STEP_MIN_WIDTH: f32 = 72.0;
/// The height of a count badge (on a tab, on an activity button).
pub const BADGE_HEIGHT: f32 = ICON_SIZE;
/// Where a menu item's text starts, past the room for its tick.
pub const MENU_TEXT_INSET: f32 = SPACE_XL + SPACE_XXS;
/// The height of a progress track.
pub const PROGRESS_HEIGHT: f32 = 6.0;
/// The height of a single-line bar over a picture.
pub const OVERLAY_BAR_HEIGHT: f32 = 22.0;
/// The width of a form's label column ([`crate::layout::form_row`]): room for a long label in
/// any language, wrapped within it.
pub const FORM_LABEL_WIDTH: f32 = 160.0;
/// The room between a form's label column and its controls.
pub const FORM_LABEL_GAP: f32 = SPACE_S;
/// The room between the cells of a grid (a table of figures, a matrix of switches), across and
/// down.
pub const GRID_GAP: Vec2 = Vec2::new(SPACE_L, SPACE_S - SPACE_XXS);
/// The least width of a number field ([`crate::controls::number_field`]): room for a few digits
/// and a short unit.
pub const NUMBER_FIELD_WIDTH: f32 = 64.0;
/// The least width of a board's column, and the least height of a board.
pub const KANBAN_COLUMN_MIN_WIDTH: f32 = 220.0;
/// The least height of a board.
pub const KANBAN_MIN_HEIGHT: f32 = 320.0;
/// The least width of a stat tile.
pub const STAT_TILE_MIN_WIDTH: f32 = 120.0;
/// How tall the fade over the foot of a scroll area with more below is.
pub const FADE_HEIGHT: f32 = SPACE_XXL + SPACE_XS;
/// The width of a data table's row number column.
pub const TABLE_NUMBER_WIDTH: f32 = 56.0;
/// The narrowest a data table's column starts.
pub const TABLE_COLUMN_MIN_WIDTH: f32 = 64.0;
/// The widest a data table's column starts.
pub const TABLE_COLUMN_MAX_WIDTH: f32 = 320.0;
/// The widest a quick pick's box is, and the narrowest.
pub const QUICK_WIDTH: f32 = 600.0;
/// See [`QUICK_WIDTH`].
pub const QUICK_MIN_WIDTH: f32 = 240.0;
/// How many rows a quick pick's list shows before it scrolls.
pub const QUICK_ROWS: f32 = 14.0;
/// The height of the bar under a canvas.
pub const VIEW_BAR_HEIGHT: f32 = 40.0;
/// The width of the zoom's percentage between the zoom buttons.
pub const ZOOM_PERCENT_WIDTH: f32 = 56.0;
/// The room kept around content fitted into a canvas, on each side.
pub const CANVAS_FIT_MARGIN: f32 = SPACE_XL;
/// How tall a canvas's navigator map is at most.
pub const NAVIGATOR_MAX_HEIGHT: f32 = 170.0;
/// The room inside a label drawn on a canvas, across and down.
pub const CANVAS_LABEL_PAD: Vec2 = Vec2::new(SPACE_XS, SPACE_XXS);
/// The least size of text drawn at a canvas's zoom ([`crate::canvas::View::font`]): a glyph
/// still drawn when the content is zoomed far out.
pub const CANVAS_TEXT_MIN_SIZE: f32 = 4.0;
/// The greatest size of text drawn at a canvas's zoom: a glyph still fits the font atlas when
/// the content is zoomed far in.
pub const CANVAS_TEXT_MAX_SIZE: f32 = 128.0;
/// The width of the keys column in a shortcut table, the same in every group.
pub const SHORTCUT_KEYS_WIDTH: f32 = 240.0;
/// The room kept at the right of a shortcut row for its reset button.
pub const SHORTCUT_RESET_WIDTH: f32 = 90.0;
/// The least width of a shortcut's description.
pub const SHORTCUT_ACTION_MIN_WIDTH: f32 = 80.0;
/// A page's side navigation, its edge fixed (a project's sections).
pub const NAV_WIDTH: f32 = 216.0;

/// How close to a window's edge the pointer resizes it, for a program that draws its frame.
pub const RESIZE_EDGE: f32 = 5.0;
/// Half the room a dragged edge can be grabbed in, either side of its line.
pub const EDGE_GRAB: f32 = SPACE_XS - LINE_WIDTH;
/// The room a thin upright or level separator takes across: a tool strip's, a menu's.
pub const SEPARATOR_ROOM: f32 = SPACE_S + LINE_WIDTH;
/// The box a help icon (`controls::info`) takes, round the icon.
pub const INFO_BOX: Vec2 = Vec2::new(ICON_SIZE + SPACE_XS, ICON_SIZE + SPACE_S);
/// The room a choice list keeps past its widest entry: the tick, the margins and a scroll bar.
pub const CHOICE_ROOM: f32 = 3.0 * ICON_SIZE;
/// The room after a counted tool button's counts.
pub const COUNTED_PADDING: f32 = 3.0;
/// How far a counted tool button's counts start inside its icon square: a point after the
/// icon, in the square's own margin, so the counts take little of a crowded row.
pub const COUNTED_OVERLAP: f32 = (ACTION_SIZE - ICON_SIZE) / 2.0 - LINE_WIDTH;
/// Side of the soft circle behind an empty view's icon, and of the icon in it.
pub const EMPTY_BADGE: f32 = 88.0;
/// See [`EMPTY_BADGE`].
pub const EMPTY_BADGE_ICON: f32 = 48.0;

/// The corner radius of a chip.
pub const CHIP_RADIUS: u8 = RADIUS_SMALL;
/// A chip's total padding across, and down.
pub const CHIP_PAD_X: f32 = 2.0 * TAG_MARGIN.left as f32;
/// See [`CHIP_PAD_X`].
pub const CHIP_PAD_Y: f32 = 2.0 * TAG_MARGIN.top as f32;
/// The side of a chip's leading icon.
pub const CHIP_ICON_SIZE: f32 = 11.0;
/// The room between a chip's icon and its caption.
pub const CHIP_ICON_GAP: f32 = 3.0;

/// How far a corner status badge over a picture sits in from its edges.
pub const OVERLAY_BADGE_INSET: f32 = SPACE_XS;
/// The room inside a corner status badge, across and down.
pub const OVERLAY_BADGE_PAD: Vec2 = Vec2::new(6.0, 2.0);
/// The room between a badge's icon and its text.
pub const OVERLAY_BADGE_ICON_GAP: f32 = SPACE_XS;
/// How opaque a badge's border, tinted with its ink, is (of 255): it parts the badge from a
/// light or dark photo.
pub const OVERLAY_BADGE_BORDER_ALPHA: u8 = 56;
/// The room across inside a single-line bar over a picture.
pub const OVERLAY_BAR_PAD_X: f32 = 6.0;
/// The room inside an action pill in a bar over a picture, across and down.
pub const OVERLAY_PILL_PAD: Vec2 = Vec2::new(5.0, 1.5);
/// How far a pill sits in from the bar's right end, and the least room above and below it.
pub const OVERLAY_PILL_INSET: f32 = SPACE_XXS;
/// The least room between a bar's text and its pill.
pub const OVERLAY_PILL_GAP: f32 = SPACE_XS;
/// The most of a picture's height a wrapped caption bar covers.
pub const OVERLAY_CAPTION_SHARE: f32 = 0.4;

/// Side of an icon in a control, of one in a tag, and of a large one (an activity bar's).
pub const ICON_SIZE: f32 = 16.0;
/// See [`ICON_SIZE`].
pub const ICON_SMALL: f32 = 12.0;
/// The room from a folding mark's left edge to the title it folds: the mark
/// ([`ICON_SMALL`]) and a gap. Every folding title keeps it ([`crate::icons::paint_fold_before`]),
/// egui's collapsing headers too (their indent).
pub const FOLD_LEAD: f32 = ICON_SMALL + SPACE_XS;
/// See [`ICON_SIZE`].
pub const ICON_LARGE: f32 = 24.0;
/// The smallest side an icon is drawn with its depth: smaller, the lighter copy would blur the
/// line art (16 points has no room for it).
pub const ICON_DEPTH_MIN: f32 = ICON_LARGE;
/// How far an icon's depth copy lies down and right, as a share of the icon's side (1.2 units
/// of its 24 grid).
pub const ICON_DEPTH_SHIFT: f32 = 1.2 / 24.0;
/// How strong an icon's depth copy is against its ink.
pub const ICON_DEPTH_OPACITY: f32 = 0.3;
