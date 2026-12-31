//! The gallery's window: Trellis's title bar (menus, command centre, theme), a workbench whose
//! side bar lists the pages and whose editing area shows the one chosen, and a status bar. A
//! PNG of a page has the same title bar over the page drawn whole, without the side bar.

use egui::{ScrollArea, Ui};
use trellis::egui::data::{self, QuickAnswer, QuickPick, QuickPopup};
use trellis::egui::icons::{self, Icon};
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Contrast, Density, Ink, Look, Material, Palette, SystemLook, Theme};
use trellis::egui::nav::{self, MenuItem, StatusEmphasis};
use trellis::egui::shell::{self, Part, SideWidth, Slot, StatusTone, TitleBar, Workbench, title_bar};
use trellis::egui::text::Shorten;
use trellis::i18n;

use crate::backdrop;
use crate::sections::{Pages, Section};

/// The window's size at start.
const WINDOW_SIZE: [f32; 2] = [1360.0, 900.0];
/// The window's least size.
const WINDOW_MIN: [f32; 2] = [960.0, 600.0];

/// The gallery: the page shown, every page's state, and how it is drawn.
pub struct Gallery {
    /// The page shown.
    pub section: Section,
    /// Drawn for a PNG: the page whole (no scrolling, no side bar).
    shot: bool,
    /// Where the page's content ended in the last frame: a PNG's height.
    pub bottom: f32,
    /// Whether the image loaders are installed.
    installed: bool,
    /// The look chosen (material and contrast).
    look: Look,
    /// Whether the look follows the system's settings (`Look::with_system`): never for a PNG,
    /// which stays the same on every system.
    follow_system: bool,
    /// What the system's settings asked for when last read: when the gallery started to follow
    /// them, and whenever its window gains focus while it does.
    system: SystemLook,
    /// The look installed, once it is.
    installed_look: Option<Look>,
    /// Quick pick over the pages, while open (the command centre opens it).
    quick: Option<QuickPick>,
    /// Every page's state.
    pages: Pages,
    /// Whether the window has the system's material behind it (Mica, Acrylic, vibrancy): glass
    /// then shows it, else the gallery's own backdrop. Never for a PNG, which stays the same
    /// on every system.
    system_backdrop: bool,
    /// Whether the system's material was last given in its dark kind (Mica has a light and a
    /// dark one): given again whenever the theme's darkness changes.
    backdrop_dark: bool,
}

impl Gallery {
    /// The gallery as the window shows it, on its first page.
    pub fn new() -> Self {
        Self {
            section: Section::Look,
            shot: false,
            bottom: 0.0,
            installed: false,
            look: Look::STANDARD,
            follow_system: false,
            system: SystemLook::default(),
            installed_look: None,
            quick: None,
            pages: Pages::default(),
            system_backdrop: false,
            backdrop_dark: false,
        }
    }

    /// The gallery as a PNG of `section` in `look` shows it.
    pub fn for_shot(section: Section, look: Look) -> Self {
        Self { section, shot: true, look, pages: Pages::for_shot(), ..Self::new() }
    }

    /// The gallery drawing the live page's GPU scene with `render_state` (eframe's, or the
    /// PNG renderer's).
    pub fn with_render_state(mut self, render_state: Option<trellis::egui::live::gpu::egui_wgpu::RenderState>) -> Self {
        if let Some(render_state) = render_state {
            self.pages.set_render_state(render_state);
        }
        self
    }

    /// The look to draw in: the one chosen, as the system's settings and the window allow
    /// while the gallery follows them.
    fn look_in_effect(&self) -> Look {
        if self.follow_system { self.look.with_system(self.system, self.system_backdrop) } else { self.look }
    }

    /// Install the SVG loader once, the look whenever another is in effect, and the fonts of
    /// the language in effect (installed again only when it changes). While the look follows
    /// the system, its settings are read again whenever the window gains focus.
    fn install(&mut self, ctx: &egui::Context) {
        if !self.installed {
            egui_extras::install_image_loaders(ctx);
            crate::scheme::install(ctx, false);
            self.installed = true;
        }
        let focused = ctx.input(|input| input.events.iter().any(|event| *event == egui::Event::WindowFocused(true)));
        if self.follow_system && focused {
            self.system = trellis::winframe::system_look();
        }
        let look = self.look_in_effect();
        if self.installed_look != Some(look) {
            look.install(ctx);
            self.installed_look = Some(look);
        }
        trellis::egui::fonts::install(ctx, &trellis::fonts::Choice::new(i18n::language()));
    }

    /// Draw a frame of the gallery in `ui`, the whole window's.
    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.install(&ctx);
        trellis::files::poll(&ctx);
        let palette = Palette::of(ui);
        let background = ctx.layer_painter(egui::LayerId::background());
        if palette.is_glass() && !self.system_backdrop {
            // No desktop shows through a window drawn here: a backdrop stands in for one.
            backdrop::paint(&background, ctx.content_rect(), &palette);
        }
        if self.shot {
            // A PNG's page has no panel under it: the page's ground (translucent in glass).
            background.rect_filled(ctx.content_rect(), 0.0, palette.page);
        }
        self.title_bar(ui);
        if self.shot {
            self.page(ui);
        } else {
            Workbench::new("gallery").status_bar(StatusTone::Plain).side_bar(SideWidth::Fixed(tokens::NAV_WIDTH)).show(
                ui,
                |ui, part| match part {
                    Part::Side => self.side(ui),
                    Part::Status => status(ui, self.section),
                    Part::Editor => {
                        ScrollArea::vertical()
                            .id_salt(self.section.name())
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.page(ui));
                    }
                    _ => {}
                },
            );
            title_bar::resize_edges(&ctx);
        }
        self.quick_ui(ui);
    }

    /// The title bar: the gallery's mark and menus, the command centre, the theme.
    fn title_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        TitleBar::new("gallery-title").centre().show(ui, |ui, slot| match slot {
            Slot::Leading => {
                ui.add(icons::image(Icon::Dashboard, tokens::ICON_SIZE, Ink::Accent));
                ui.add_space(tokens::SPACE_S);
                self.menus(ui);
            }
            Slot::Centre => {
                let width = ui.available_width();
                let text = format!("Trellis gallery · {}", self.section.name());
                if shell::command_centre(ui, Icon::Search, &text, width).clicked() {
                    self.quick = Some(QuickPick::with_text(""));
                }
            }
            Slot::Trailing => {
                let mut dark = ctx.theme() == egui::Theme::Dark;
                // The slot lays out right to left: Dark first reads Light, Dark.
                if nav::segmented(ui, &mut dark, [(true, "Dark"), (false, "Light")]).changed() {
                    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                }
            }
        });
    }

    /// The menu bar: pages, theme and language.
    fn menus(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        shell::menu(ui, "Page", |ui| {
            for section in Section::ALL {
                if MenuItem::new(section.name()).checked(self.section == section).show(ui).clicked() {
                    self.section = section;
                }
            }
        });
        shell::menu(ui, "Theme", |ui| {
            let dark = ctx.theme() == egui::Theme::Dark;
            for (theme, name, on) in [(egui::Theme::Light, "Light", !dark), (egui::Theme::Dark, "Dark", dark)] {
                if MenuItem::new(name).checked(on).show(ui).clicked() {
                    ctx.set_theme(theme);
                }
            }
            nav::menu_separator(ui);
            nav::menu_heading(ui, "Material");
            for (material, name) in [(Material::Solid, "Solid"), (Material::Glass, "Glass")] {
                let item = MenuItem::new(name).checked(self.look.material == material);
                // High contrast is always solid: glass waits until it is off.
                let standard = self.look.contrast == Contrast::Standard;
                if layout::enabled(ui, standard, |ui| item.show(ui)).inner.clicked() {
                    self.look.material = material;
                }
            }
            nav::menu_separator(ui);
            nav::menu_heading(ui, "Contrast");
            for (contrast, name) in [(Contrast::Standard, "Standard"), (Contrast::High, "High contrast")] {
                if MenuItem::new(name).checked(self.look.contrast == contrast).show(ui).clicked() {
                    self.look.contrast = contrast;
                }
            }
            nav::menu_separator(ui);
            let touch = Density::of(ui).is_touch();
            if MenuItem::new("Sizes for touch").checked(touch).show(ui).clicked() {
                if touch { Density::Pointer } else { Density::Touch }.install(&ctx);
            }
            nav::menu_separator(ui);
            // The system's high contrast and less transparency over the choice above, as
            // Look::with_system merges them; glass needs the system's material behind the window.
            if MenuItem::new("Follow the system").checked(self.follow_system).show(ui).clicked() {
                self.follow_system = !self.follow_system;
                self.system = trellis::winframe::system_look();
            }
        });
        shell::menu(ui, "Language", |ui| {
            for (code, name) in i18n::languages() {
                if MenuItem::new(name).checked(i18n::language() == code).show(ui).clicked() {
                    i18n::set_language(code);
                }
            }
        });
    }

    /// The side bar: a row for every page.
    fn side(&mut self, ui: &mut Ui) {
        nav::part_title(ui, "PAGES", Shorten::Abbreviate, |_| {});
        for section in Section::ALL {
            if nav::nav_item(ui, section.icon(), section.name(), self.section == section).clicked() {
                self.section = section;
            }
        }
    }

    /// The page shown, under its heading.
    fn page(&mut self, ui: &mut Ui) {
        layout::inset(tokens::WINDOW_MARGIN).show(ui, |ui| {
            layout::page_header(ui, self.section.name(), Some(self.section.about()), |_| {});
            ui.add_space(tokens::SPACE_L);
            self.pages.show(ui, self.section);
        });
        self.bottom = ui.min_rect().bottom();
    }

    /// Quick pick over the pages, while open.
    fn quick_ui(&mut self, ui: &mut Ui) {
        let Some(pick) = &mut self.quick else { return };
        let shown: Vec<Section> = Section::ALL
            .into_iter()
            .filter(|section| data::fuzzy_score(section.name(), &pick.text).is_some())
            .collect();
        let tint = Ink::Muted;
        let popup =
            QuickPopup { id: egui::Id::new("gallery-pages"), area: ui.ctx().content_rect(), hint: "Go to a page" };
        let answer = pick.show(ui, popup, shown.len(), |ui, selected, moved| {
            data::pick_rows(ui, &shown, selected, moved, "No page matches", |ui, section, chosen| {
                Some(nav::quick_row(
                    ui,
                    Some((section.icon().into(), tint)),
                    section.name(),
                    Some(section.about()),
                    None,
                    chosen,
                ))
            })
        });
        match answer {
            QuickAnswer::Open => {}
            QuickAnswer::Closed => self.quick = None,
            QuickAnswer::Chosen(at) => {
                if let Some(section) = shown.get(at) {
                    self.section = *section;
                }
                self.quick = None;
            }
        }
    }
}

/// The status bar: the theme, the language and the page.
fn status(ui: &mut Ui, section: Section) {
    let theme = Theme::of(ui).label();
    nav::status_item(ui, Some(Icon::Brush.into()), theme, StatusEmphasis::Plain);
    nav::status_item(ui, None, i18n::language_name(i18n::language()), StatusEmphasis::Plain);
    nav::status_item(ui, Some(section.icon().into()), section.name(), StatusEmphasis::Plain);
}

impl Gallery {
    /// The kind of the system's material to give the window again, when the window has one
    /// and the theme's darkness (`dark`) is no longer the one it was given in: the material
    /// follows the theme, not the theme the window started in.
    fn backdrop_due(&mut self, dark: bool) -> Option<bool> {
        let due = self.system_backdrop && self.backdrop_dark != dark;
        if due {
            self.backdrop_dark = dark;
        }
        due.then_some(dark)
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        Gallery::ui(self, ui);
        if let Some(dark) = self.backdrop_due(ui.ctx().theme() == egui::Theme::Dark) {
            // Refused now, the window keeps the material it has: glass still shows it.
            let _ = trellis::winframe::apply_system_backdrop(frame, dark);
        }
    }

    /// Cleared to nothing over the system's material, so it shows through glass.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        if self.system_backdrop { [0.0; 4] } else { visuals.panel_fill.to_normalized_gamma_f32() }
    }
}

/// Open the gallery's window, until it closes.
pub fn run_window() -> eframe::Result {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Trellis gallery")
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size(WINDOW_MIN)
        // Transparent only where the system may have a material to show through it.
        .with_transparent(!trellis::winframe::preferred().is_empty());
    let options = eframe::NativeOptions { viewport: title_bar::viewport(viewport), ..Default::default() };
    eframe::run_native(
        "Trellis gallery",
        options,
        Box::new(|creation| {
            if title_bar::SYSTEM_FRAME {
                let ctx = creation.egui_ctx.clone();
                let _ = trellis::winframe::install(creation, move || ctx.request_repaint());
            }
            // The system's material behind the window where it has one; glass falls back to the
            // gallery's own backdrop where not (Linux, older systems).
            let dark = creation.egui_ctx.theme() == egui::Theme::Dark;
            let system_backdrop = trellis::winframe::apply_system_backdrop(creation, dark).is_ok();
            let gallery = Gallery { system_backdrop, backdrop_dark: dark, ..Gallery::new() };
            Ok(Box::new(gallery.with_render_state(creation.wgpu_render_state.clone())))
        }),
    )
}

#[cfg(test)]
mod tests {
    use trellis::egui::look::{Look, SystemLook};

    use super::Gallery;

    /// Following the system, the look chosen gives way to what the system asks and the window
    /// allows; not following, it stands.
    #[test]
    fn the_look_follows_the_system_only_when_asked() {
        let high_contrast = SystemLook { high_contrast: Some(true), reduce_transparency: None };
        let less_transparency = SystemLook { high_contrast: None, reduce_transparency: Some(true) };
        for (system, system_backdrop, followed) in [
            (SystemLook::default(), true, Look::GLASS),
            (high_contrast, true, Look::HIGH_CONTRAST),
            (less_transparency, true, Look::STANDARD),
            (SystemLook::default(), false, Look::STANDARD),
        ] {
            let mut gallery = Gallery { look: Look::GLASS, system, system_backdrop, ..Gallery::new() };
            assert_eq!(gallery.look_in_effect(), Look::GLASS, "{system:?}, not followed");
            gallery.follow_system = true;
            assert_eq!(gallery.look_in_effect(), followed, "{system:?}, backdrop {system_backdrop}");
        }
    }

    /// The system's material follows the theme: given again in the other kind when the theme's
    /// darkness changes, once; never where the window has none.
    #[test]
    fn the_system_s_material_is_given_again_when_the_theme_turns() {
        let mut gallery = Gallery { system_backdrop: true, backdrop_dark: false, ..Gallery::new() };
        assert_eq!(gallery.backdrop_due(false), None, "as given");
        assert_eq!(gallery.backdrop_due(true), Some(true), "turned dark");
        assert_eq!(gallery.backdrop_due(true), None, "given once");
        assert_eq!(gallery.backdrop_due(false), Some(false), "turned light");
        let mut without = Gallery::new();
        assert_eq!(without.backdrop_due(true), None, "no material to give again");
    }
}
