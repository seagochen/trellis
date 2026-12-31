//! Rows one picks from, one background for all of them (list, tree and quick rows): the accent's soft tint for the row chosen in a list with the keyboard,
//! the muted fill for the row chosen in a list without it, a veil under the pointer. The side
//! navigation's rows and groups, a part's title row and a section's foldable header, a
//! tree's rows, quick input's rows and rows of two lines.

use egui::{Color32, FontId, ImageSource, Rect, Response, Sense, Ui, UiBuilder, Vec2};

use super::{hover_fill, line, name_line, paint_line};
use crate::icons;
use crate::look::{
    BODY_SIZE, DETAIL_ROW_HEIGHT, Density, DisabledStyle, FOLD_LEAD, ICON_SIZE, Ink, LABEL_SIZE, Palette, RADIUS,
    SEPARATOR_ROOM, SMALL_SIZE, SPACE_M, SPACE_S, SPACE_XS, SPACE_XXS, TAG_MARGIN, TREE_INDENT, Tone, focus_ring_for,
};
use crate::text::{self, Shorten, elided_job};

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

/// A row of a side navigation, a tall row's height: `icon` and `label`, the current row
/// tinted with the accent; disabled where the look has a [`DisabledStyle`], drawn in it with
/// its label italic.
pub fn nav_item<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, label: &str, selected: bool) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), Density::of(ui).nav_row_height()), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label));
    row_background(ui, rect, selected, response.hovered() || response.has_focus());
    let (ink, icon_ink) = match DisabledStyle::of(ui) {
        Some(style) => (style.text, style.icon),
        None if selected => (palette.accent_ink, palette.accent_ink),
        None => (palette.text, palette.text_muted),
    };
    let centre = rect.left_center() + Vec2::new(SPACE_M + ICON_SIZE / 2.0, 0.0);
    icons::paint_raw(ui.painter(), Rect::from_center_size(centre, Vec2::splat(ICON_SIZE)), icon.into(), icon_ink);
    let galley = name_line(ui, label, BODY_SIZE);
    paint_line(ui, galley, rect.left() + NAV_TEXT_LEFT, rect, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The title of a foldable group of a side navigation, as tall as a [`nav_item`]: an arrow
/// (› folded, ⌄ open), the title, and while folded how many rows it holds. Disabled where the
/// look has a [`DisabledStyle`], drawn in it with its title italic.
pub fn nav_group(ui: &mut Ui, title: &str, rows: usize, folded: bool) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), Density::of(ui).nav_row_height()), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !folded, title));
    row_background(ui, rect, false, response.hovered() || response.has_focus());
    // The title lines up with the rows' names; the mark keeps the folding gap before it.
    let left = rect.left() + NAV_TEXT_LEFT - FOLD_LEAD;
    let (mark, ink) = match disabled {
        Some(style) => (Ink::Disabled, style.text),
        None => (Ink::Muted, palette.text_muted),
    };
    let text_left = icons::paint_fold_before(ui.painter(), left, rect.center().y, folded, mark);
    let text = if folded { format!("{title} ({rows})") } else { title.to_string() };
    let galley = name_line(ui, &text, BODY_SIZE);
    paint_line(ui, galley, text_left, rect, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A part's title row (a side bar's, as `EXPLORER`): `title` in small capitals at the left,
/// shortened as `shorten` says when it does not fit ([`Shorten::Abbreviate`] to its first
/// letters, as a part's name; [`Shorten::Elide`] keeping as much as fits, as a project's or a
/// file's name), `actions` (tool buttons, right to left) at the right. The whole title shows
/// on hover. The response is the whole row's.
pub fn part_title(ui: &mut Ui, title: &str, shorten: Shorten, actions: impl FnOnce(&mut Ui)) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).title_height()), Sense::hover());
    let response = response.on_hover_text(title);
    let right = trailing_ui(ui, rect, SPACE_S, actions);
    let text = text_rect(rect, rect.left() + HEADER_TEXT_LEFT, right);
    text::paint(ui.painter(), text, &title.to_uppercase(), LABEL_SIZE, Ink::Text, shorten);
    response
}

/// A nonnegative text region within a row, also when controls take all the room.
fn text_rect(row: Rect, left: f32, right: f32) -> Rect {
    let left = left.clamp(row.left(), row.right());
    Rect::from_min_max(egui::pos2(left, row.top()), egui::pos2(right.clamp(left, row.right()), row.bottom()))
}

/// Whether a row at `rect` shows more (its actions): while the pointer is over it, and always
/// where it is tapped, a finger never being over it first; never while `ui` is disabled.
fn shows_more(ui: &Ui, rect: Rect) -> bool {
    ui.is_enabled() && (Density::of(ui).is_touch() || ui.rect_contains_pointer(rect))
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
/// `actions` at the right while the pointer is over it (always where the look is laid out for
/// touch), their clicks not folding it. Disabled,
/// it neither folds nor shows its actions, and where the look has a [`DisabledStyle`] it is
/// drawn in it with its title italic.
pub fn section_header(
    ui: &mut Ui,
    title: &str,
    hint: Option<&str>,
    folded: &mut bool,
    actions: impl FnOnce(&mut Ui),
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).row_height()), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, !*folded, title));
    focus_ring_for(ui, &response, rect.shrink(0.5));
    let disabled = DisabledStyle::of(ui);
    let left = rect.left() + HEADER_TEXT_LEFT - FOLD_LEAD;
    let mark = if disabled.is_some() { Ink::Disabled } else { Ink::Text };
    let text_left = icons::paint_fold_before(ui.painter(), left, rect.center().y, *folded, mark);
    let over = shows_more(ui, rect);
    let right = if over { trailing_ui(ui, rect, SPACE_S, actions) } else { rect.right() - SPACE_S };
    let text = text_rect(rect, text_left, right);
    let ink = Ink::Text.resolve_ctx(ui.ctx());
    let capitals = title.to_uppercase();
    text::paint_name(ui.painter(), text, &capitals, LABEL_SIZE, ink, Shorten::Abbreviate, disabled);
    let response = response.on_hover_text(hint.unwrap_or(title));
    // Actions own their portion of the row and must not fold the section.
    if response.clicked() && ui.input(|input| input.pointer.interact_pos().is_none_or(|at| at.x <= right)) {
        *folded = !*folded;
    }
    response
}

/// A row of a tree or list across its whole width, a row's height: the arrow, the icon and
/// the name; filled under the pointer and when chosen. Built with its icon, the icon's ink and
/// its name, the rest set as needed, then drawn by [`TreeRow::show`].
#[must_use = "draw it with `show`"]
pub struct TreeRow<'a> {
    /// Levels below the tree's top.
    depth: usize,
    /// A folder's arrow: `Some(open)`; a leaf has none.
    twistie: Option<bool>,
    /// The row's icon (the program's).
    icon: ImageSource<'a>,
    /// The icon's colour.
    tint: Ink,
    /// The row's name.
    text: &'a str,
    /// What the name says beyond itself.
    tone: Option<Tone>,
    /// Faint text after the name.
    detail: Option<&'a str>,
    /// What hovering the row says when that is more than its name.
    hint: Option<&'a str>,
    /// The row chosen.
    selected: bool,
    /// Whether its list has the keyboard.
    focused: bool,
    /// How the name and the detail are shortened when they do not fit.
    shorten: Shorten,
}

impl<'a> TreeRow<'a> {
    /// A leaf at the tree's top saying `text` after `icon` (the program's) in `ink`: a palette
    /// slot, a tone, a colour of the program's scheme (a file's kind) or data. Not chosen, its
    /// list without the keyboard, its name abbreviated when it does not fit.
    pub fn new(icon: impl Into<ImageSource<'a>>, ink: Ink, text: &'a str) -> Self {
        Self {
            depth: 0,
            twistie: None,
            icon: icon.into(),
            tint: ink,
            text,
            tone: None,
            detail: None,
            hint: None,
            selected: false,
            focused: false,
            shorten: Shorten::Abbreviate,
        }
    }

    /// Levels below the tree's top.
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// A folder's arrow, open or shut (`Some(open)`); a leaf (`None`, as at first) has none.
    pub fn twistie(mut self, open: impl Into<Option<bool>>) -> Self {
        self.twistie = open.into();
        self
    }

    /// What the name says beyond itself: in the text colour without one (as at first), a
    /// tone's ink otherwise (muted for what does not apply, danger for a conflict).
    pub fn tone(mut self, tone: impl Into<Option<Tone>>) -> Self {
        self.tone = tone.into();
        self
    }

    /// Faint text after the name: a file's folder.
    pub fn detail(mut self, detail: impl Into<Option<&'a str>>) -> Self {
        self.detail = detail.into();
        self
    }

    /// What hovering the row says when that is more than its name (a path, a kind). Without
    /// it, the row says its full name when the name painted was shortened.
    pub fn hint(mut self, hint: impl Into<Option<&'a str>>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Whether the row is the one chosen (the file shown).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Whether the row's list has the keyboard.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// How the name is shortened when it does not fit: abbreviated to its first letters (as at
    /// first), its detail likewise; or [`Shorten::Elide`], keeping as much of the name as fits
    /// and ending in `…`, its detail shown only whole (a branch's row, whose name matters more
    /// than its upstream status).
    pub fn shorten(mut self, shorten: Shorten) -> Self {
        self.shorten = shorten;
        self
    }

    /// Draw the row with a measured trailing area (`trailing` given whether to show what
    /// the row offers: while the pointer is over it, always where the look is laid out for
    /// touch; `|_, _| {}` for none). Controls are laid out before the name, so they
    /// never overlap it. The response is the whole row's.
    pub fn show(self, ui: &mut Ui, trailing: impl FnOnce(&mut Ui, bool)) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).row_height()), Sense::click());
        row_fill(ui, rect, self.selected, self.focused, response.hovered());
        focus_ring_for(ui, &response, rect.shrink(0.5));
        let over = shows_more(ui, rect);
        let right = trailing_ui(ui, rect, SPACE_XS, |ui| trailing(ui, over));
        let indent = rect.left() + TREE_INDENT * self.depth as f32;
        paint_tree_lead(ui, rect, indent, &self);
        let shortened = self.paint_name(ui, rect, indent, right);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, self.selected, self.text)
        });
        match self.hint {
            Some(hint) if shortened && !hint.contains(self.text) => {
                response.on_hover_text(format!("{}\n{hint}", self.text))
            }
            Some(hint) => response.on_hover_text(hint),
            None if shortened => response.on_hover_text(self.text),
            None => response,
        }
    }

    /// Paint the name and the detail of the row `rect` between `indent`'s lead and `right`:
    /// whether the name was shortened.
    fn paint_name(&self, ui: &Ui, rect: Rect, indent: f32, right: f32) -> bool {
        // The row chosen in a list with the keyboard reads in the text colour, whatever its tone.
        let toned = self.tone.filter(|_| !(self.selected && self.focused));
        let disabled = DisabledStyle::of(ui);
        let ink = toned.map_or(Ink::Text, Ink::Tone).resolve_ctx(ui.ctx());
        let name_rect = text_rect(rect, indent + TREE_ROW_LEAD, right);
        // As `text::paint` decides it.
        let shortened = tree_name_width(ui, self.text) > name_rect.width();
        let name = text::paint_name(ui.painter(), name_rect, self.text, BODY_SIZE, ink, self.shorten, disabled);
        if let Some(detail) = self.detail {
            let detail_rect = text_rect(rect, name_rect.left() + name.width() + SPACE_S, right);
            // A detail is abbreviated as its name is; an elided name's detail shows only whole.
            let detail_shorten = if self.shorten == Shorten::Elide { Shorten::WholeOrNothing } else { self.shorten };
            text::paint(ui.painter(), detail_rect, detail, SMALL_SIZE, Ink::Muted, detail_shorten);
        }
        shortened
    }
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

/// A tree row `depth` deep that holds only a spinner: what a folder shows under it while its
/// listing is under way, where its first child's icon will be.
pub fn tree_loading_row(ui: &mut Ui, depth: usize) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).row_height()), Sense::hover());
    let x = rect.left() + TREE_INDENT * depth as f32 + TREE_ICON_LEFT;
    let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
    crate::feedback::Spinner::new().paint_at(ui, at);
    response
}

/// The arrow and icon of a tree row in `rect`, its level's indent at `indent`.
fn paint_tree_lead(ui: &Ui, rect: Rect, indent: f32, row: &TreeRow<'_>) {
    if let Some(open) = row.twistie {
        let ink = if DisabledStyle::of(ui).is_some() { Ink::Disabled } else { Ink::Text };
        let at = egui::pos2(indent + TREE_TWISTIE_LEFT + ICON_SIZE / 2.0, rect.center().y);
        icons::paint_fold(ui.painter(), at, !open, ink);
    }
    let centre = egui::pos2(indent + TREE_ICON_LEFT + ICON_SIZE / 2.0, rect.center().y);
    icons::paint(ui.painter(), Rect::from_center_size(centre, Vec2::splat(ICON_SIZE)), row.icon.clone(), row.tint);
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

/// A [`TreeRow`] whose name is a field being typed in (renaming in place): its arrow and
/// icon as the row's, `text` in a framed field where the name was, the name without its
/// suffix chosen. The field takes the keyboard when `focus`.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn tree_row_editing(ui: &mut Ui, row: &TreeRow<'_>, text: &mut String, focus: bool) -> RowEdit {
    let palette = Palette::of(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).row_height()), Sense::hover());
    let indent = rect.left() + TREE_INDENT * row.depth as f32;
    paint_tree_lead(ui, rect, indent, row);
    let left = indent + TREE_ICON_LEFT + ICON_SIZE + SPACE_XS;
    let field_rect = Rect::from_min_max(
        egui::pos2(left, rect.top() + 1.0),
        egui::pos2((rect.right() - SPACE_XS).max(left), rect.bottom() - 1.0),
    );
    // A frame given to a TextEdit replaces its margin: the frame carries it.
    let frame = egui::Frame::new().fill(palette.page).stroke(palette.line(palette.accent_ink)).inner_margin(TAG_MARGIN);
    let id = ui.next_auto_id().with("trellis-row-name");
    let response = ui.put(field_rect, |ui: &mut Ui| {
        let field = egui::TextEdit::singleline(&mut *text).font(FontId::proportional(BODY_SIZE)).frame(frame);
        crate::controls::show_text(ui, id, field, crate::controls::TextUse::Edited).response.response
    });
    if focus {
        response.request_focus();
        select_stem(ui, response.id, text);
    }
    // Taken, so a dialog around the tree does not close with it.
    if crate::input::take_key(ui, egui::Key::Escape) {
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
    crate::controls::field::select_chars(ui.ctx(), id, 0..text[..stem].chars().count());
}

/// A row of quick input's list: an icon in its ink, `text`, `detail` faint after it (a
/// file's folder) and `keys` faint at the right (a command's), filled when `selected`.
/// Disabled where the look has a [`DisabledStyle`], its text and keys are drawn in it, the
/// text italic.
pub fn quick_row(
    ui: &mut Ui,
    icon: Option<(ImageSource<'_>, Ink)>,
    text: &str,
    detail: Option<&str>,
    keys: Option<&str>,
    selected: bool,
) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), Density::of(ui).row_height()), Sense::click());
    row_background(ui, rect, selected, response.hovered());
    let mut x = rect.left() + SPACE_S;
    if let Some((icon, tint)) = icon {
        let at = Rect::from_center_size(egui::pos2(x + ICON_SIZE / 2.0, rect.center().y), Vec2::splat(ICON_SIZE));
        icons::paint(ui.painter(), at, icon, tint);
        x += ICON_SIZE + SPACE_S;
    }
    let keys_galley = keys.map(|keys| line(ui, keys, SMALL_SIZE));
    let keys_width = keys_galley.as_ref().map_or(0.0, |galley| galley.size().x + 2.0 * SPACE_S);
    let font = FontId::proportional(BODY_SIZE);
    let mut job = egui::text::LayoutJob::default();
    let (name, ink, keys_ink) = match disabled {
        Some(style) => (style.text_format(font), style.text, style.text),
        None => (egui::TextFormat::simple(font, palette.text), palette.text, palette.text_muted),
    };
    job.append(text, 0.0, name);
    if let Some(detail) = detail {
        job.append(detail, SPACE_S, egui::TextFormat::simple(FontId::proportional(SMALL_SIZE), palette.text_muted));
    }
    let galley = elided_job(ui.painter(), job, (rect.right() - x - keys_width - SPACE_S).max(0.0));
    paint_line(ui, galley, x, rect, ink);
    if let Some(galley) = keys_galley {
        let x = rect.right() - SPACE_S - galley.size().x;
        paint_line(ui, galley, x, rect, keys_ink);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text));
    response
}

/// A row of two lines, [`DETAIL_ROW_HEIGHT`] tall: `icon` in its ink, `text` over `detail`
/// faint (a server over its address, a folder over where it is), each elided at its end when
/// too long; without a `detail` the name alone, in the middle. `trailing` controls (right to
/// left) are at the right, drawn first so that no text runs under them. Filled when
/// `selected`. Disabled where the look has a [`DisabledStyle`], its name is drawn in it,
/// italic. The response is the row's, the controls' room left out.
pub fn detail_row(
    ui: &mut Ui,
    icon: (ImageSource<'_>, Ink),
    text: &str,
    detail: Option<&str>,
    selected: bool,
    trailing: impl FnOnce(&mut Ui),
) -> Response {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), DETAIL_ROW_HEIGHT), Sense::hover());
    let id = ui.next_auto_id().with("trellis-detail-row");
    let right = trailing_ui(ui, rect, SPACE_XS, trailing);
    let response = ui.interact(Rect::from_min_max(rect.min, egui::pos2(right, rect.bottom())), id, Sense::click());
    row_background(ui, response.rect, selected, response.hovered());
    focus_ring_for(ui, &response, response.rect.shrink(0.5));
    let (icon, tint) = icon;
    let at = egui::pos2(rect.left() + SPACE_M + ICON_SIZE / 2.0, rect.center().y);
    icons::paint(ui.painter(), Rect::from_center_size(at, Vec2::splat(ICON_SIZE)), icon, tint);
    let left = rect.left() + NAV_TEXT_LEFT;
    let room = (right - SPACE_S - left).max(0.0);
    let disabled = DisabledStyle::of(ui);
    let font = FontId::proportional(BODY_SIZE);
    let ink = disabled.map_or(palette.text, |style| style.text);
    let name = match disabled {
        Some(style) => style.text_format(font),
        None => egui::TextFormat::simple(font, ink),
    };
    let faint = egui::TextFormat::simple(FontId::proportional(SMALL_SIZE), palette.text_muted);
    let lines = [(Some(text), name, ink), (detail, faint, palette.text_muted)];
    let lines: Vec<_> = lines
        .into_iter()
        .filter_map(|(words, format, ink)| {
            let job = egui::text::LayoutJob::single_section(words?.to_owned(), format);
            Some((elided_job(ui.painter(), job, room), ink))
        })
        .collect();
    let height: f32 = lines.iter().map(|(galley, _)| galley.size().y).sum();
    let mut top = rect.center().y - height / 2.0;
    for (galley, ink) in lines {
        let next = top + galley.size().y;
        ui.painter().galley(egui::pos2(left, top), galley, ink);
        top = next;
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text));
    response
}

/// A thin upright line between groups of tool buttons.
pub fn tool_separator(ui: &mut Ui) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(SEPARATOR_ROOM, ICON_SIZE), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), palette.line(palette.border_strong));
    response
}
