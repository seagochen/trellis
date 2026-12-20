//! The gallery's pages, one per kind of part, and what each keeps between frames.

mod annotate;
mod canvas;
mod chart;
mod controls;
mod data;
mod dialog;
mod feedback;
mod files;
mod history;
mod icons;
mod layout;
mod live;
mod look;
mod markdown;
mod nav;
mod shell;
mod shortcuts;
mod text;

use egui::{Align, Layout, RichText, Sense, StrokeKind, Ui, UiBuilder, Vec2};
use trellis::egui::icons::Icon;
use trellis::egui::look::{self as tokens, Palette};

/// A page of the gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// The look: palettes, tones, type, spacing, radii and heights.
    Look,
    /// Buttons, tool buttons, fields, chips and choices.
    Controls,
    /// Banners, callouts, toasts, notices and the notification centre.
    Feedback,
    /// The dialog builder and the question before a step.
    Dialog,
    /// Text as people read it, and labels fitted to English's room.
    Text,
    /// Tabs, steps, navigation and tree rows, menu entries, bars' items.
    Nav,
    /// Page headings, cards, grids, boards, overlays, splitters, empty views.
    Layout,
    /// Bounded undo and redo.
    History,
    /// Long lists, the data table and quick pick.
    Data,
    /// Content panned and zoomed, fitted naturally or filling the view.
    Canvas,
    /// Chords, key caps, the table that changes them and the sheet that lists them.
    Shortcuts,
    /// The frame around a program.
    Shell,
    /// Markdown with formulas and diagrams.
    Markdown,
    /// The system's file dialogs.
    Files,
    /// Every icon at every size and state.
    Icons,
    /// Statistical charts over synthetic data.
    Chart,
    /// Live pictures: synthetic CPU frames and a cube rendered with wgpu.
    Live,
    /// Shapes drawn and edited over a synthetic picture, and a pixel brush built on canvas and texture.
    Annotate,
}

/// What the gallery knows of a page: one row of [`SECTIONS`].
struct SectionInfo {
    /// The page.
    section: Section,
    /// Its name in the navigation and its PNG's file name.
    name: &'static str,
    /// The Trellis module it shows and what is on it, under its title.
    about: &'static str,
    /// Its icon in the navigation.
    icon: Icon,
    /// Draw it with what it keeps between frames.
    show: fn(&mut Ui, &mut Pages),
}

/// Every page, in the gallery's order, which is also [`Section`]'s: a page is a variant and
/// a row here. A variant without its row is never constructed (a warning the checks deny),
/// one out of order fails [`IN_ORDER`].
const SECTIONS: &[SectionInfo] = &[
    SectionInfo {
        section: Section::Look,
        name: "look",
        about: "trellis::egui::look: every theme's palette, following the system, tones, line widths, the type, spacing and radius scales, heights",
        icon: Icon::Brush,
        show: |ui, _| look::show(ui),
    },
    SectionInfo {
        section: Section::Controls,
        name: "controls",
        about: "trellis::egui::controls: buttons, tool buttons, fields, chips, toggles, sliders, choices",
        icon: Icon::Pointer,
        show: |ui, pages| controls::show(ui, &mut pages.controls),
    },
    SectionInfo {
        section: Section::Feedback,
        name: "feedback",
        about: "trellis::egui::feedback: banners, callouts, wells, toasts, notices, notifications",
        icon: Icon::Bell,
        show: |ui, pages| feedback::show(ui, &mut pages.feedback),
    },
    SectionInfo {
        section: Section::Dialog,
        name: "dialog",
        about: "trellis::egui::dialog: the dialog builder, its widths and kinds, confirm",
        icon: Icon::Info,
        show: |ui, pages| dialog::show(ui, &mut pages.dialog),
    },
    SectionInfo {
        section: Section::Text,
        name: "text",
        about: "trellis::egui::text: held lines, names cut to fit, sizes, labels fitted",
        icon: Icon::TextSpan,
        show: |ui, _| text::show(ui),
    },
    SectionInfo {
        section: Section::Nav,
        name: "nav",
        about: "trellis::egui::nav: tabs, segments, steps, navigation and tree rows, menus, bar items",
        icon: Icon::SideBar,
        show: |ui, pages| nav::show(ui, &mut pages.nav),
    },
    SectionInfo {
        section: Section::Layout,
        name: "layout",
        about: "trellis::egui::layout: headings, cards, grids, boards, overlays, splitters, empty views",
        icon: Icon::Dashboard,
        show: |ui, pages| layout::show(ui, &mut pages.layout),
    },
    SectionInfo {
        section: Section::History,
        name: "history",
        about: "trellis::egui::history: bounded undo and redo",
        icon: Icon::History,
        show: |ui, pages| history::show(ui, &mut pages.history),
    },
    SectionInfo {
        section: Section::Data,
        name: "data",
        about: "trellis::egui::data: rows drawn only in view, the data table, quick pick",
        icon: Icon::Table,
        show: |ui, pages| data::show(ui, &mut pages.data),
    },
    SectionInfo {
        section: Section::Canvas,
        name: "canvas",
        about: "trellis::egui::canvas: viewports fitted as Fit::Natural and Fit::Fill, zoom buttons",
        icon: Icon::FitView,
        show: |ui, pages| canvas::show(ui, &mut pages.canvas),
    },
    SectionInfo {
        section: Section::Shortcuts,
        name: "shortcuts",
        about: "trellis::egui::shortcuts: chords, key caps, the bindings table, the shortcut sheet",
        icon: Icon::Keyboard,
        show: |ui, pages| shortcuts::show(ui, &mut pages.shortcuts),
    },
    SectionInfo {
        section: Section::Shell,
        name: "shell",
        about: "trellis::egui::shell: title bar, menu bar, command centre, workbench, welcome, preferences",
        icon: Icon::Panel,
        show: |ui, pages| shell::show(ui, &mut pages.shell),
    },
    SectionInfo {
        section: Section::Markdown,
        name: "markdown",
        about: "trellis::markdown: blocks, tables, code, formulas and Mermaid flowcharts",
        icon: Icon::FileText,
        show: |ui, _| markdown::show(ui),
    },
    SectionInfo {
        section: Section::Files,
        name: "files",
        about: "trellis::files: the system's file dialogs, opened without blocking the window",
        icon: Icon::Folder,
        show: |ui, pages| files::show(ui, &mut pages.files),
    },
    SectionInfo {
        section: Section::Icons,
        name: "icons",
        about: "trellis::egui::icons: every icon at 16, 20, 24 and 40 points, at rest, hovered, disabled",
        icon: Icon::ImageStack,
        show: |ui, _| icons::show(ui),
    },
    SectionInfo {
        section: Section::Chart,
        name: "chart",
        about: "trellis::chart: eleven kinds of statistical chart with hue, size and style, over synthetic data",
        icon: Icon::Notebook,
        show: |ui, pages| chart::show(ui, &mut pages.chart),
    },
    SectionInfo {
        section: Section::Live,
        name: "live",
        about: "trellis::egui::live: frames from any thread in a canvas, every status, a wgpu scene turned by dragging",
        icon: Icon::Play,
        show: |ui, pages| live::show(ui, &mut pages.live),
    },
    SectionInfo {
        section: Section::Annotate,
        name: "annotate",
        about: "trellis::annotate: shapes over a canvas, with the tools that draw and edit them; a pixel brush on canvas and texture",
        icon: Icon::Polygon,
        show: |ui, pages| annotate::show(ui, &mut pages.annotate),
    },
];

/// Whether row `at` of [`SECTIONS`] is the page whose variant is `at`, for every row: what
/// [`Section::info`] reads a page's row by.
const IN_ORDER: bool = {
    let mut at = 0;
    while at < SECTIONS.len() && SECTIONS[at].section as usize == at {
        at += 1;
    }
    at == SECTIONS.len()
};
const _: () = assert!(IN_ORDER, "SECTIONS must list the pages in Section's order, each once");

impl Section {
    /// Every page, in the gallery's order.
    pub const ALL: [Section; SECTIONS.len()] = {
        let mut all = [Section::Look; SECTIONS.len()];
        let mut at = 0;
        while at < SECTIONS.len() {
            all[at] = SECTIONS[at].section;
            at += 1;
        }
        all
    };

    /// Its row of [`SECTIONS`].
    fn info(self) -> &'static SectionInfo {
        // In range: every variant has its row, at its own index (IN_ORDER).
        &SECTIONS[self as usize]
    }

    /// Its name in the navigation and its PNG's file name.
    pub fn name(self) -> &'static str {
        self.info().name
    }

    /// The Trellis module it shows and what is on it, under its title.
    pub fn about(self) -> &'static str {
        self.info().about
    }

    /// Its icon in the navigation.
    pub fn icon(self) -> Icon {
        self.info().icon
    }
}

/// What every page keeps between frames.
#[derive(Default)]
pub struct Pages {
    controls: controls::State,
    feedback: feedback::State,
    dialog: dialog::State,
    nav: nav::State,
    layout: layout::State,
    history: history::State,
    data: data::State,
    canvas: canvas::State,
    shortcuts: shortcuts::State,
    shell: shell::State,
    files: files::State,
    chart: chart::State,
    live: live::State,
    annotate: annotate::State,
}

impl Pages {
    /// The pages as a PNG shows them: what a click opens in the window (a dialog, quick pick,
    /// suggestions) open already. The preferences window is drawn in place on its page, so
    /// nothing floats over that long page.
    pub fn for_shot() -> Self {
        Self {
            controls: controls::State::for_shot(),
            dialog: dialog::State::for_shot(),
            data: data::State::for_shot(),
            live: live::State::for_shot(),
            chart: chart::State::for_shot(),
            annotate: annotate::State::for_shot(),
            ..Self::default()
        }
    }

    /// Draw the live page's GPU scene with eframe's wgpu device and renderer.
    pub fn set_render_state(&mut self, render_state: trellis::egui::live::gpu::egui_wgpu::RenderState) {
        self.live.set_render_state(render_state);
    }

    /// Draw `section`.
    pub fn show(&mut self, ui: &mut Ui, section: Section) {
        (section.info().show)(ui, self);
    }
}

/// A titled group of examples, the next one a large step below.
fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let palette = Palette::of(ui);
    ui.label(RichText::new(title).size(tokens::SECTION_SIZE).strong().color(palette.text));
    ui.add_space(tokens::SPACE_S);
    add(ui);
    ui.add_space(tokens::SPACE_XL);
}

/// A muted line saying what an example shows.
fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(Palette::of(ui).text_muted));
}

/// A box `height` tall across the page, outlined, for parts that take all the room they are
/// given (panels, scroll areas, canvases): `add` draws in it, clipped to it. The outline is
/// square like the clip, so a part that fills its room shows nothing past the outline.
fn boxed(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let rect = sized(ui, height, add);
    let palette = Palette::of(ui);
    ui.painter().rect_stroke(rect, 0.0, palette.line(palette.border), StrokeKind::Outside);
}

/// `add` in a space as wide as what is left and `height` high, on the page itself (what sits
/// on a page, such as a card grid or a board, has no box around it); the space.
fn sized(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let mut inside = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    inside.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut inside);
    rect
}

/// What `show` paints in `theme` on a screen as wide as a PNG's, laid out over two frames:
/// every shape, nested ones apart, with the rectangle it is clipped to.
#[cfg(test)]
fn painted(theme: tokens::Theme, mut show: impl FnMut(&mut Ui)) -> Vec<(egui::Rect, egui::Shape)> {
    fn walk(clip: egui::Rect, shape: egui::Shape, out: &mut Vec<(egui::Rect, egui::Shape)>) {
        match shape {
            egui::Shape::Vec(list) => list.into_iter().for_each(|inner| walk(clip, inner, out)),
            other => out.push((clip, other)),
        }
    }
    let ctx = egui::Context::default();
    theme.install(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(crate::shots::WIDTH, 4000.0));
    let input = || egui::RawInput { screen_rect: Some(screen), ..Default::default() };
    let mut output = egui::FullOutput::default();
    for _ in 0..2 {
        output.textures_delta.clear();
        output = ctx.run_ui(input(), &mut show);
    }
    output.textures_delta.clear();
    let mut out = Vec::new();
    output.shapes.into_iter().for_each(|clipped| walk(clipped.clip_rect, clipped.shape, &mut out));
    out
}

/// The fill of the first filled rectangle painted after each canvas's ground (a rectangle in
/// `canvas` taller than a view bar, whose ground is the same colour) among `shapes`: the
/// picture each canvas shows.
#[cfg(test)]
fn pictures_on_canvas(shapes: &[(egui::Rect, egui::Shape)], canvas: egui::Color32) -> Vec<egui::Color32> {
    let filled: Vec<(egui::Rect, egui::Color32)> = shapes
        .iter()
        .filter_map(|(_, shape)| match shape {
            egui::Shape::Rect(rect) if rect.fill != egui::Color32::TRANSPARENT => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect();
    let ground = |(rect, fill): (egui::Rect, egui::Color32)| fill == canvas && rect.height() > tokens::VIEW_BAR_HEIGHT;
    filled.windows(2).filter(|pair| ground(pair[0])).map(|pair| pair[1].1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--only` and the PNG files find a page by its name: no two alike, none empty.
    #[test]
    fn every_page_has_a_name_of_its_own_and_says_what_it_shows() {
        let mut names: Vec<&str> = Section::ALL.map(Section::name).to_vec();
        assert!(Section::ALL.iter().all(|section| !section.name().is_empty() && !section.about().is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Section::ALL.len(), "no two alike");
    }

    /// A box's outline has the corners of what fills it, since a part is clipped to the box's
    /// rectangle: a canvas's ground in every theme shows nothing past the outline.
    #[test]
    fn a_box_s_outline_has_the_corners_of_what_fills_it() {
        for theme in tokens::Theme::ALL {
            let ctx = egui::Context::default();
            theme.install(&ctx);
            let mut inside = egui::Rect::NOTHING;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                boxed(ui, 200.0, |ui| {
                    inside = ui.max_rect();
                    trellis::egui::canvas::Canvas::default().show(
                        ui,
                        Vec2::new(64.0, 48.0),
                        trellis::egui::canvas::Pan::Secondary,
                    );
                });
            });
            output.textures_delta.clear();
            let rects: Vec<egui::epaint::RectShape> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.rect == inside => Some(rect.clone()),
                    _ => None,
                })
                .collect();
            let outline = rects.iter().find(|rect| !rect.stroke.is_empty()).expect("the box's outline");
            let ground = rects.iter().find(|rect| rect.fill == theme.palette().canvas).expect("the canvas's ground");
            assert_eq!(outline.corner_radius, ground.corner_radius, "{theme:?}");
        }
    }

    #[test]
    fn every_page_is_its_own_row() {
        for (at, section) in Section::ALL.into_iter().enumerate() {
            assert_eq!(section as usize, at);
            assert_eq!(section.info().section, section);
        }
    }
}
