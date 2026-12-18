//! A welcome page's shell: a centred column a
//! share of the way down, a title and a line under it, sections, the links that start
//! something and the list of what was opened lately. The words, icons and what each entry
//! does are the program's.

use egui::{ImageSource, Popup, Rect, Response, RichText, Sense, Ui, Vec2};

use crate::icons;
use crate::look::{
    BODY_SIZE, ICON_SIZE, MENU_MAX_WIDTH, Palette, ROW_HEIGHT, SPACE_M, SPACE_S, SPACE_XL, SPACE_XXL,
    WELCOME_MAX_WIDTH, WELCOME_SECTION_SIZE, WELCOME_SUBTITLE_SIZE, WELCOME_TITLE_SIZE, mix,
};
use crate::nav;

/// How many entries the recent list shows before its "more": VS Code's five.
pub const RECENT_SHOWN: usize = 5;

/// The most room above the column, however tall the page.
const TOP_MOST: f32 = 200.0;

/// The page: a column at most [`WELCOME_MAX_WIDTH`] wide, centred, scrolled when taller than
/// the page, starting `top_share` of the page's height down (at least [`SPACE_XL`], at most
/// 200 points); `contents` draws it.
pub fn page(ui: &mut Ui, id: &str, top_share: f32, contents: impl FnOnce(&mut Ui)) {
    let top = (ui.available_height() * top_share).clamp(SPACE_XL, TOP_MOST);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let width = ui.available_width().min(WELCOME_MAX_WIDTH);
        let side = ((ui.available_width() - width) / 2.0).max(SPACE_XL);
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_max_width(width - 2.0 * SPACE_XL);
                ui.add_space(top);
                contents(ui);
            });
        });
    });
}

/// The page's title, the line under it, muted, and the room before the sections; the line's
/// response (for its hover text).
pub fn heading(ui: &mut Ui, title: &str, subtitle: &str) -> Response {
    let palette = Palette::of(ui);
    ui.label(RichText::new(title).size(WELCOME_TITLE_SIZE).color(palette.text));
    let subtitle = ui.label(RichText::new(subtitle).size(WELCOME_SUBTITLE_SIZE).color(palette.text_muted));
    ui.add_space(SPACE_XXL);
    subtitle
}

/// A section's name (Start, Recent), the room under it.
pub fn section(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui);
    ui.label(RichText::new(text).size(WELCOME_SECTION_SIZE).color(palette.text));
    ui.add_space(SPACE_S);
}

/// A link that starts something: `icon` and `text` in the accent, a row high, underlined under
/// the pointer; `hint` on hover. Faint and inert unless `enabled`.
pub fn link(ui: &mut Ui, icon: ImageSource<'_>, text: &str, hint: &str, enabled: bool) -> Response {
    let palette = Palette::of(ui);
    let ink = if enabled { palette.accent } else { mix(palette.accent, palette.page, 0.5) };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let galley = nav::line(ui, text, BODY_SIZE, ink);
    let size = egui::vec2(ICON_SIZE + SPACE_S + galley.size().x, ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let icon_rect =
        Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - ICON_SIZE / 2.0), Vec2::splat(ICON_SIZE));
    icons::paint(ui.painter(), icon_rect, icon, ink);
    let at = egui::pos2(rect.left() + ICON_SIZE + SPACE_S, rect.center().y - galley.size().y / 2.0);
    let text_rect = Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, ink);
    if response.hovered() {
        ui.painter().hline(text_rect.x_range(), text_rect.bottom(), palette.line(ink));
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, enabled, text));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if hint.is_empty() { response } else { response.on_hover_text(hint).on_disabled_hover_text(hint) }
}

/// An entry of the recent list: a name as a link, then where it is, faint.
pub fn recent(ui: &mut Ui, name: &str, place: &str) -> Response {
    let palette = Palette::of(ui);
    let name_galley = nav::line(ui, name, BODY_SIZE, palette.accent);
    let place_galley = nav::line(ui, place, BODY_SIZE, palette.text_muted);
    let width = (name_galley.size().x + SPACE_M + place_galley.size().x).min(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), Sense::click());
    let at = egui::pos2(rect.left(), rect.center().y - name_galley.size().y / 2.0);
    let name_rect = Rect::from_min_size(at, name_galley.size());
    ui.painter().galley(at, name_galley, palette.accent);
    if response.hovered() {
        ui.painter().hline(name_rect.x_range(), name_rect.bottom(), palette.line(palette.accent));
    }
    let after = egui::pos2(name_rect.right() + SPACE_M, at.y);
    ui.painter().with_clip_rect(rect).galley(after, place_galley, palette.text_muted);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A link of the start list.
#[derive(Clone, Debug)]
pub struct Start<'a> {
    /// The program's icon for it.
    pub icon: ImageSource<'a>,
    /// What it says.
    pub label: String,
    /// What hovering it says (why it cannot be followed, when not `enabled`); empty for
    /// nothing.
    pub hint: String,
    /// Whether it can be followed.
    pub enabled: bool,
}

/// The links that start something, one under another; which was followed.
pub fn start_list(ui: &mut Ui, links: &[Start<'_>]) -> Option<usize> {
    let mut chosen = None;
    for (at, start) in links.iter().enumerate() {
        if link(ui, start.icon.clone(), &start.label, &start.hint, start.enabled).clicked() {
            chosen = Some(at);
        }
    }
    chosen
}

/// An entry of the recent list.
#[derive(Clone, Debug, Default)]
pub struct Recent {
    /// Its name, the link.
    pub name: String,
    /// Where it is, faint after the name.
    pub place: String,
    /// What hovering it says (its full path); empty for nothing.
    pub hint: String,
    /// What the "more" menu calls it, which lists every entry.
    pub full: String,
}

/// The list of what was opened lately: the first [`RECENT_SHOWN`] entries, `none` when there
/// are none, and when there are more and `more` is given, its link (icon and words) opening a
/// menu of every entry. Which entry was chosen.
pub fn recent_list(
    ui: &mut Ui,
    entries: &[Recent],
    none: &str,
    more: Option<(ImageSource<'_>, &str)>,
) -> Option<usize> {
    if entries.is_empty() {
        ui.label(RichText::new(none).color(Palette::of(ui).text_muted));
        return None;
    }
    let mut chosen = None;
    for (at, entry) in entries.iter().enumerate().take(RECENT_SHOWN) {
        let response = recent(ui, &entry.name, &entry.place);
        let response = if entry.hint.is_empty() { response } else { response.on_hover_text(&entry.hint) };
        if response.clicked() {
            chosen = Some(at);
        }
    }
    let Some((icon, words)) = more.filter(|_| entries.len() > RECENT_SHOWN) else { return chosen };
    let more = link(ui, icon, words, "", true);
    Popup::menu(&more).width(MENU_MAX_WIDTH).show(|ui| {
        for (at, entry) in entries.iter().enumerate() {
            if nav::menu_item(ui, &entry.full).clicked() {
                chosen = Some(at);
            }
        }
    });
    chosen
}
