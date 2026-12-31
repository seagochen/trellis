//! A welcome page's shell: a centred column a
//! share of the way down, a title and a line under it, sections, the links that start
//! something and the list of what was opened lately. The words, icons and what each entry
//! does are the program's.

use egui::{ImageSource, Response, RichText, Ui};

use crate::look::shell::{
    WELCOME_MAX_WIDTH, WELCOME_SECTION_SIZE, WELCOME_SUBTITLE_SIZE, WELCOME_TITLE_SIZE, WELCOME_TOP_MAX,
};
use crate::look::{Density, MENU_MAX_WIDTH, Palette, SPACE_M, SPACE_S, SPACE_XL, SPACE_XXL};
use crate::{controls, nav};

/// How many entries the recent list shows before its "more": VS Code's five.
pub const RECENT_SHOWN: usize = 5;

/// The page: a column at most [`WELCOME_MAX_WIDTH`] wide, centred, scrolled when taller than
/// the page, starting `top_share` of the page's height down (at least [`SPACE_XL`], at most
/// [`WELCOME_TOP_MAX`]); `contents` draws it.
pub fn page(ui: &mut Ui, id_salt: impl egui::AsIdSalt, top_share: f32, contents: impl FnOnce(&mut Ui)) {
    let top = (ui.available_height() * top_share).clamp(SPACE_XL, WELCOME_TOP_MAX);
    egui::ScrollArea::vertical().id_salt(id_salt).auto_shrink([false, false]).show(ui, |ui| {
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

/// A link that starts something: `icon` and `text` as a [`controls::icon_link`]; `hint` on
/// hover, also while disabled with the `Ui` ([`layout::enabled`](crate::layout::enabled)),
/// faint and inert: why it cannot be followed is the hint's to say.
pub fn link<'a>(ui: &mut Ui, icon: impl Into<ImageSource<'a>>, text: &str, hint: Option<&str>) -> Response {
    let response = controls::icon_link(ui, icon, text);
    match hint {
        Some(hint) => response.on_hover_text(hint).on_disabled_hover_text(hint),
        None => response,
    }
}

/// An entry of the recent list, a row high: a name as a [`controls::text_link`], then where it
/// is, muted, cut short when the row is too narrow. The link's response.
pub fn recent(ui: &mut Ui, name: &str, place: &str) -> Response {
    let palette = Palette::of(ui);
    let row = egui::Layout::left_to_right(egui::Align::Center);
    let height = Density::of(ui).row_height();
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), height), row, |ui| {
        ui.set_min_height(height);
        ui.spacing_mut().item_spacing.x = SPACE_M;
        let link = controls::text_link(ui, name);
        ui.add(egui::Label::new(RichText::new(place).color(palette.text_muted)).truncate().selectable(false));
        link
    })
    .inner
}

/// A link of the start list.
#[derive(Clone, Debug)]
pub struct Start<'a> {
    /// The program's icon for it.
    pub icon: ImageSource<'a>,
    /// What it says.
    pub label: String,
    /// What hovering it says (why it cannot be followed, when not `enabled`).
    pub hint: Option<String>,
    /// Whether it can be followed: the list draws it disabled
    /// ([`layout::enabled`](crate::layout::enabled)) when not.
    pub enabled: bool,
}

/// The links that start something, one under another; which was followed.
pub fn start_list(ui: &mut Ui, links: &[Start<'_>]) -> Option<usize> {
    let mut chosen = None;
    for (at, start) in links.iter().enumerate() {
        let followed = crate::layout::enabled(ui, start.enabled, |ui| {
            link(ui, start.icon.clone(), &start.label, start.hint.as_deref()).clicked()
        });
        if followed.inner {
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
    /// What hovering it says (its full path).
    pub hint: Option<String>,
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
        let response = match &entry.hint {
            Some(hint) => response.on_hover_text(hint),
            None => response,
        };
        if response.clicked() {
            chosen = Some(at);
        }
    }
    let Some((icon, words)) = more.filter(|_| entries.len() > RECENT_SHOWN) else { return chosen };
    let more = link(ui, icon, words, None);
    nav::menu_popup(&more).width(MENU_MAX_WIDTH).show(|ui| {
        for (at, entry) in entries.iter().enumerate() {
            if nav::menu_item(ui, &entry.full).clicked() {
                chosen = Some(at);
            }
        }
    });
    chosen
}
