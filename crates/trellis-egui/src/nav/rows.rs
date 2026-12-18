//! Rows one picks from, one background for all of them (list, tree and quick rows): the accent's soft tint for the row chosen in a list with the keyboard,
//! the muted fill for the row chosen in a list without it, a veil under the pointer. The side
//! navigation's rows and groups, a part's title row and a section's foldable header, a
//! tree's rows and quick input's rows.

use egui::{Color32, FontId, ImageSource, Rect, Response, Sense, Ui, UiBuilder, Vec2};

use super::{hover_fill, line, paint_line};
use crate::icons;
use crate::icons::Icon;
use crate::look::{
    BODY_SIZE, ICON_SIZE, ICON_SMALL, LABEL_SIZE, NAV_ROW_HEIGHT, Palette, RADIUS, ROW_HEIGHT, SMALL_SIZE, SPACE_M,
    SPACE_S, SPACE_XS, SPACE_XXS, TAG_MARGIN, TITLE_BAR_HEIGHT, TREE_INDENT, Tone,
};
use crate::text::{paint_elided, paint_name, paint_whole};

/// Where a tree row's arrow starts, past its level's indent.
pub const TREE_TWISTIE_LEFT: f32 = SPACE_S;
/// Where a tree row's icon starts: after the arrow and a gap.
pub const TREE_ICON_LEFT: f32 = TREE_TWISTIE_LEFT + ICON_SIZE + SPACE_XS;
/// Where a tree row's name starts, past its level's indent: after the icon and a gap a step
/// under the small one (the room a branch's name keeps beside its actions).
pub const TREE_ROW_LEAD: f32 = TREE_ICON_LEFT + ICON_SIZE + SPACE_S - SPACE_XXS;

/// Where a title row's or a header's text starts: past the arrow's room.
const HEADER_TEXT_LEFT: f32 = SPACE_XXS + ICON_SIZE + SPACE_XXS;

/// Where a side navigation row's text starts, past its icon.
const NAV_TEXT_LEFT: f32 = SPACE_M + ICON_SIZE + SPACE_S;

/// The background of a row in a list one picks from (the side navigation, a work queue):
/// the accent's soft tint for the current row, a veil under the pointer.
pub fn row_background(ui: &Ui, rect: Rect, selected: bool, hovered: bool) {
    row_fill(ui, rect, selected, true, hovered);
}

/// A row's fill: chosen in a list with the keyboard (`focused`) or without, or hovered. The
/// one background of every list's rows: trees, quick picks, long virtual lists.
pub fn row_fill(ui: &Ui, rect: Rect, selected: bool, focused: bool, hovered: bool) {
    let palette = Palette::of(ui);
    let fill = match (selected, focused, hovered) {
        (true, true, _) => palette.accent_soft,
        (true, false, _) => palette.muted,
        (false, _, true) => hover_fill(&palette),
        (false, _, false) => return,
    };
    ui.painter().rect_filled(rect, RADIUS, fill);
    if selected {
        super::paint_chosen_bar(ui, rect);
    }
}

/// The outline of the row with the keyboard.
fn paint_focus(ui: &Ui, rect: Rect) {
    let palette = Palette::of(ui);
    crate::look::paint_focus_ring(ui.painter(), rect.shrink(0.5), &palette);
}

/// A folding arrow centred on `centre`: › folded, ⌄ open.
fn paint_arrow(ui: &Ui, centre: egui::Pos2, folded: bool, ink: Color32) {
    let arrow = if folded { Icon::ChevronRight } else { Icon::ChevronDown };
    crate::icons::paint(ui.painter(), Rect::from_center_size(centre, Vec2::splat(ICON_SMALL)), arrow, ink);
}

/// A row of a side navigation, a tall row's height: `icon` and `label`, the current row
/// tinted with the accent.
pub fn nav_item<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str, selected: bool) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), NAV_ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label));
    row_background(ui, rect, selected, response.hovered() || response.has_focus());
    let (ink, icon_ink) = if selected { (palette.accent, palette.accent) } else { (palette.text, palette.text_muted) };
    let centre = rect.left_center() + Vec2::new(SPACE_M + ICON_SIZE / 2.0, 0.0);
    icons::paint(ui.painter(), Rect::from_center_size(centre, Vec2::splat(ICON_SIZE)), icon.into(), icon_ink);
    let galley = line(ui, label, BODY_SIZE, ink);
    paint_line(ui, galley, rect.left() + NAV_TEXT_LEFT, rect, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The title of a foldable group of a side navigation, as tall as a [`nav_item`]: an arrow
/// (› folded, ⌄ open), the title, and while folded how many rows it holds.
pub fn nav_group(ui: &mut Ui, title: &str, rows: usize, folded: bool) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), NAV_ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !folded, title));
    row_background(ui, rect, false, response.hovered() || response.has_focus());
    paint_arrow(ui, rect.left_center() + Vec2::new(SPACE_M + ICON_SIZE / 2.0, 0.0), folded, palette.text_muted);
    let text = if folded { format!("{title} ({rows})") } else { title.to_string() };
    let galley = line(ui, &text, BODY_SIZE, palette.text_muted);
    paint_line(ui, galley, rect.left() + NAV_TEXT_LEFT, rect, palette.text_muted);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A part's title row (a side bar's, as `EXPLORER`): `title` in small capitals at the left,
/// shortened to its first letters when it does not fit, `actions` (tool buttons, right to
/// left) at the right.
pub fn part_title(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui)) {
    title_row(ui, title, actions, paint_name);
}

/// [`part_title`] for a title people write (a session's name): as much of it as fits, ending
/// in `…` when cut short.
pub fn part_title_elided(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui)) {
    title_row(ui, title, actions, paint_elided);
}

/// A part's title row, its text painted by `paint` in the room the actions leave.
fn title_row(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui), paint: fn(&Ui, &str, Rect, f32, Color32) -> f32) {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), TITLE_BAR_HEIGHT), Sense::hover());
    response.on_hover_text(title);
    let right = trailing_ui(ui, rect, SPACE_S, actions);
    let text = text_rect(rect, rect.left() + HEADER_TEXT_LEFT, right);
    paint(ui, &title.to_uppercase(), text, LABEL_SIZE, palette.text);
}

/// A nonnegative text region within a row, also when controls take all the room.
fn text_rect(row: Rect, left: f32, right: f32) -> Rect {
    let left = left.clamp(row.left(), row.right());
    Rect::from_min_max(egui::pos2(left, row.top()), egui::pos2(right.clamp(left, row.right()), row.bottom()))
}

/// Draw controls first and return the text's right boundary, keeping both in the row's clip.
fn trailing_ui(ui: &mut Ui, rect: Rect, padding: f32, actions: impl FnOnce(&mut Ui)) -> f32 {
    let tools = text_rect(rect, rect.left(), rect.right() - padding);
    let mut row =
        ui.new_child(UiBuilder::new().max_rect(tools).layout(egui::Layout::right_to_left(egui::Align::Center)));
    row.set_clip_rect(ui.clip_rect().intersect(tools));
    row.spacing_mut().item_spacing.x = SPACE_XXS;
    actions(&mut row);
    if row.min_rect().width() > 0.0 { (row.min_rect().left() - SPACE_XS).max(rect.left()) } else { tools.right() }
}

/// A section's header in a side bar (a folder, an outline): an arrow and `title` in small
/// capitals across the whole row, which fold or unfold it; `hint` on hover (else the title);
/// `actions` at the right while the pointer is over it, their clicks not folding it.
pub fn section_header(ui: &mut Ui, title: &str, hint: Option<&str>, folded: &mut bool, actions: impl FnOnce(&mut Ui)) {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !*folded, title));
    if response.has_focus() {
        paint_focus(ui, rect);
    }
    paint_arrow(ui, egui::pos2(rect.left() + SPACE_XXS + ICON_SIZE / 2.0, rect.center().y), *folded, palette.text);
    let over = ui.rect_contains_pointer(rect);
    let right = if over { trailing_ui(ui, rect, SPACE_S, actions) } else { rect.right() - SPACE_S };
    let text = text_rect(rect, rect.left() + HEADER_TEXT_LEFT, right);
    paint_name(ui, &title.to_uppercase(), text, LABEL_SIZE, palette.text);
    let response = match hint {
        Some(hint) if !hint.is_empty() => response.on_hover_text(hint),
        _ => response.on_hover_text(title),
    };
    // Actions own their portion of the row and must not fold the section.
    if response.clicked() && ui.input(|input| input.pointer.interact_pos().is_none_or(|at| at.x <= right)) {
        *folded = !*folded;
    }
}

/// What a tree's row shows.
pub struct TreeRow<'a> {
    /// Levels below the tree's top.
    pub depth: usize,
    /// A folder's arrow: `Some(open)`; a leaf has none.
    pub twistie: Option<bool>,
    /// The row's icon (the program's).
    pub icon: ImageSource<'a>,
    /// The icon's colour, from the program's colour set (a file's kind), made from the palette.
    pub tint: Color32,
    /// The row's name.
    pub text: &'a str,
    /// What the name says beyond itself: `None` in the text colour, a tone's ink otherwise
    /// (muted for what does not apply, danger for a conflict).
    pub tone: Option<Tone>,
    /// Faint text after the name: a file's folder.
    pub detail: Option<&'a str>,
    /// What hovering the row says when that is more than its name (a path, a kind). Without
    /// it, the row says its full name when the name painted was shortened.
    pub hint: Option<&'a str>,
    /// The row chosen (the file shown).
    pub selected: bool,
    /// Whether its list has the keyboard.
    pub focused: bool,
}

/// A row of a tree or list across its whole width, a row's height: the arrow, the icon and
/// the name; filled under the pointer and when chosen. Its response is the whole row's.
pub fn tree_row(ui: &mut Ui, row: &TreeRow<'_>) -> Response {
    tree_row_with_trailing(ui, row, |_, _| {})
}

/// The width `text` takes as a tree row's name, unshortened.
pub fn tree_name_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(BODY_SIZE), Color32::PLACEHOLDER).size().x
}

/// The width a tree row `width` wide at `depth` can give its trailing area while still
/// leaving `name` for its name. Callers whose controls can move elsewhere (into a menu)
/// measure against it before drawing, so the row never squeezes its name out.
pub fn tree_row_trailing_room(width: f32, depth: usize, name: f32) -> f32 {
    let lead = TREE_ROW_LEAD + TREE_INDENT * depth as f32;
    // The trailing area's own padding at the right and its gap before the name.
    (width - SPACE_XS - SPACE_XS - lead - name).max(0.0)
}

/// How a tree row shortens a name that does not fit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shortening {
    /// The first letters and `...` ([`crate::text::abbreviated`]); a detail the same way.
    Abbreviate,
    /// As much of the name as fits, then `…`; a detail that does not fit whole is left out.
    Elide,
}

/// A tree row `depth` deep that holds only a spinner: what a folder shows under it while its
/// listing is under way, where its first child's icon will be.
pub fn tree_loading_row(ui: &mut Ui, depth: usize) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let x = rect.left() + TREE_INDENT * depth as f32 + TREE_ICON_LEFT;
    let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
    egui::Spinner::new().size(ICON_SIZE).paint_at(ui, at);
}

/// A tree row with a measured trailing area (`trailing` given whether the pointer is over the
/// row). Controls are laid out before its name, so they never overlap it.
pub fn tree_row_with_trailing(ui: &mut Ui, row: &TreeRow<'_>, trailing: impl FnOnce(&mut Ui, bool)) -> Response {
    tree_row_shortened(ui, row, Shortening::Abbreviate, trailing)
}

/// A [`tree_row_with_trailing`] whose name, when it does not fit, keeps as much of itself as
/// fits and ends in `…`, and whose detail shows only when it fits whole: a branch's row, whose
/// name matters more than its upstream status.
pub fn tree_row_elided_with_trailing(ui: &mut Ui, row: &TreeRow<'_>, trailing: impl FnOnce(&mut Ui, bool)) -> Response {
    tree_row_shortened(ui, row, Shortening::Elide, trailing)
}

/// The arrow and icon of a tree row in `rect`, its level's indent at `indent`.
fn paint_tree_lead(ui: &Ui, rect: Rect, indent: f32, row: &TreeRow<'_>) {
    let palette = Palette::of(ui);
    if let Some(open) = row.twistie {
        paint_arrow(ui, egui::pos2(indent + TREE_TWISTIE_LEFT + ICON_SIZE / 2.0, rect.center().y), !open, palette.text);
    }
    let centre = egui::pos2(indent + TREE_ICON_LEFT + ICON_SIZE / 2.0, rect.center().y);
    icons::paint(ui.painter(), Rect::from_center_size(centre, Vec2::splat(ICON_SIZE)), row.icon.clone(), row.tint);
}

/// A tree row with a measured trailing area, its name and detail shortened by `shortening`.
fn tree_row_shortened(
    ui: &mut Ui,
    row: &TreeRow<'_>,
    shortening: Shortening,
    trailing: impl FnOnce(&mut Ui, bool),
) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    row_fill(ui, rect, row.selected, row.focused, response.hovered());
    if response.has_focus() {
        paint_focus(ui, rect);
    }
    let over = ui.rect_contains_pointer(rect);
    let right = trailing_ui(ui, rect, SPACE_XS, |ui| trailing(ui, over));
    let indent = rect.left() + TREE_INDENT * row.depth as f32;
    paint_tree_lead(ui, rect, indent, row);
    // The row chosen in a list with the keyboard reads in the text colour, whatever its tone.
    let toned = row.tone.filter(|_| !(row.selected && row.focused));
    let ink = toned.map_or(palette.text, |tone| tone.ink(&palette));
    let name_rect = text_rect(rect, indent + TREE_ROW_LEAD, right);
    // As `paint_name` and `paint_elided` decide it.
    let shortened = tree_name_width(ui, row.text) > name_rect.width();
    let width = match shortening {
        Shortening::Abbreviate => paint_name(ui, row.text, name_rect, BODY_SIZE, ink),
        Shortening::Elide => paint_elided(ui, row.text, name_rect, BODY_SIZE, ink),
    };
    if let Some(detail) = row.detail.filter(|detail| !detail.is_empty()) {
        let detail_rect = text_rect(rect, name_rect.left() + width + SPACE_S, right);
        if shortening == Shortening::Abbreviate {
            paint_name(ui, detail, detail_rect, SMALL_SIZE, palette.text_muted);
        } else {
            paint_whole(ui, detail, detail_rect, SMALL_SIZE, palette.text_muted);
        }
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, row.selected, row.text));
    match row.hint {
        Some(hint) if shortened && !hint.contains(row.text) => response.on_hover_text(format!("{}\n{hint}", row.text)),
        Some(hint) => response.on_hover_text(hint),
        None if shortened => response.on_hover_text(row.text),
        None => response,
    }
}

/// What happened to a tree row's name field ([`tree_row_editing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEdit {
    /// Still being typed.
    Editing,
    /// Enter, or the field left: take the name.
    Done,
    /// Esc: keep the old name.
    Cancelled,
}

/// A [`tree_row`] whose name is a field being typed in (renaming in place): its arrow and
/// icon as the row's, `text` in a framed field where the name was, the name without its
/// suffix chosen. The field takes the keyboard when `focus`.
pub fn tree_row_editing(ui: &mut Ui, row: &TreeRow<'_>, text: &mut String, focus: bool) -> RowEdit {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let indent = rect.left() + TREE_INDENT * row.depth as f32;
    paint_tree_lead(ui, rect, indent, row);
    let left = indent + TREE_ICON_LEFT + ICON_SIZE + SPACE_XS;
    let field_rect = Rect::from_min_max(
        egui::pos2(left, rect.top() + 1.0),
        egui::pos2((rect.right() - SPACE_XS).max(left), rect.bottom() - 1.0),
    );
    // A frame given to a TextEdit replaces its margin: the frame carries it.
    let frame = egui::Frame::new().fill(palette.page).stroke(palette.line(palette.accent)).inner_margin(TAG_MARGIN);
    let field = egui::TextEdit::singleline(text).font(FontId::proportional(BODY_SIZE)).frame(frame);
    let response = ui.put(field_rect, field);
    if focus {
        response.request_focus();
        select_stem(ui, response.id, text);
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        return RowEdit::Cancelled;
    }
    if response.lost_focus() && !focus {
        return RowEdit::Done;
    }
    RowEdit::Editing
}

/// Choose `text` without its suffix in the field `id`.
fn select_stem(ui: &Ui, id: egui::Id, text: &str) {
    let stem = text.rfind('.').filter(|at| *at > 0).unwrap_or(text.len());
    let chars = text[..stem].chars().count();
    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
        let range = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(chars));
        state.cursor.set_char_range(Some(range));
        state.store(ui.ctx(), id);
    }
}

/// A row of quick input's list: an icon in its colour, `text`, `detail` faint after it (a
/// file's folder) and `keys` faint at the right (a command's), filled when `selected`.
pub fn quick_row(
    ui: &mut Ui,
    icon: Option<(ImageSource<'_>, Color32)>,
    text: &str,
    detail: &str,
    keys: &str,
    selected: bool,
) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    row_background(ui, rect, selected, response.hovered());
    let mut x = rect.left() + SPACE_S;
    if let Some((icon, tint)) = icon {
        let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
        icons::paint(ui.painter(), at, icon, tint);
        x += ICON_SIZE + SPACE_S;
    }
    let keys_galley = (!keys.is_empty()).then(|| line(ui, keys, SMALL_SIZE, palette.text_muted));
    let keys_width = keys_galley.as_ref().map_or(0.0, |galley| galley.size().x + 2.0 * SPACE_S);
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0.0, egui::TextFormat::simple(FontId::proportional(BODY_SIZE), palette.text));
    if !detail.is_empty() {
        job.append(detail, SPACE_S, egui::TextFormat::simple(FontId::proportional(SMALL_SIZE), palette.text_muted));
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - x - keys_width - SPACE_S).max(0.0));
    let galley = ui.painter().layout_job(job);
    paint_line(ui, galley, x, rect, palette.text);
    if let Some(galley) = keys_galley {
        let x = rect.right() - SPACE_S - galley.size().x;
        paint_line(ui, galley, x, rect, palette.text_muted);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text));
    response
}

/// A thin upright line between groups of tool buttons.
pub fn tool_separator(ui: &mut Ui) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(SPACE_S + 1.0, ICON_SIZE), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), palette.line(palette.border_strong));
}
