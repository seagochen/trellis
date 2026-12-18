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
    /// Shapes, masks and selections drawn and edited over a synthetic picture.
    Annotate,
}

impl Section {
    /// Every page, in the gallery's order.
    pub const ALL: [Section; 18] = [
        Section::Look,
        Section::Controls,
        Section::Feedback,
        Section::Dialog,
        Section::Text,
        Section::Nav,
        Section::Layout,
        Section::History,
        Section::Data,
        Section::Canvas,
        Section::Shortcuts,
        Section::Shell,
        Section::Markdown,
        Section::Files,
        Section::Icons,
        Section::Chart,
        Section::Live,
        Section::Annotate,
    ];

    /// Its name in the navigation and its PNG's file name.
    pub fn name(self) -> &'static str {
        match self {
            Section::Look => "look",
            Section::Controls => "controls",
            Section::Feedback => "feedback",
            Section::Dialog => "dialog",
            Section::Text => "text",
            Section::Nav => "nav",
            Section::Layout => "layout",
            Section::History => "history",
            Section::Data => "data",
            Section::Canvas => "canvas",
            Section::Shortcuts => "shortcuts",
            Section::Shell => "shell",
            Section::Markdown => "markdown",
            Section::Files => "files",
            Section::Icons => "icons",
            Section::Chart => "chart",
            Section::Live => "live",
            Section::Annotate => "annotate",
        }
    }

    /// The Trellis module it shows and what is on it, under its title.
    pub fn about(self) -> &'static str {
        match self {
            Section::Look => {
                "trellis::egui::look: every theme's palette, tones, line widths, the type, spacing and radius scales, heights"
            }
            Section::Controls => {
                "trellis::egui::controls: buttons, tool buttons, fields, chips, toggles, sliders, choices"
            }
            Section::Feedback => "trellis::egui::feedback: banners, callouts, wells, toasts, notices, notifications",
            Section::Dialog => "trellis::egui::dialog: the dialog builder, its widths and kinds, confirm",
            Section::Text => "trellis::egui::text: held lines, names cut to fit, sizes, labels fitted",
            Section::Nav => "trellis::egui::nav: tabs, segments, steps, navigation and tree rows, menus, bar items",
            Section::Layout => {
                "trellis::egui::layout: headings, cards, grids, boards, overlays, splitters, empty views"
            }
            Section::History => "trellis::egui::history: bounded undo and redo",
            Section::Data => "trellis::egui::data: rows drawn only in view, the data table, quick pick",
            Section::Canvas => "trellis::egui::canvas: viewports fitted as Fit::Natural and Fit::Fill, zoom buttons",
            Section::Shortcuts => "trellis::egui::shortcuts: chords, key caps, the bindings table, the shortcut sheet",
            Section::Shell => {
                "trellis::egui::shell: title bar, menu bar, command centre, workbench, welcome, preferences"
            }
            Section::Markdown => "trellis::markdown: blocks, tables, code, formulas and Mermaid flowcharts",
            Section::Files => "trellis::files: the system's file dialogs, opened without blocking the window",
            Section::Icons => {
                "trellis::egui::icons: every icon at 16, 20, 24 and 40 points, at rest, hovered, disabled"
            }
            Section::Chart => {
                "trellis::chart: eleven kinds of statistical chart with hue, size and style, over synthetic data"
            }
            Section::Live => {
                "trellis::egui::live: frames from any thread in a canvas, every status, a wgpu scene turned by dragging"
            }
            Section::Annotate => {
                "trellis::annotate: shapes, a mask and a selection over a canvas, with the tools that draw and edit them"
            }
        }
    }

    /// Its icon in the navigation.
    pub fn icon(self) -> Icon {
        match self {
            Section::Look => Icon::Brush,
            Section::Controls => Icon::Pointer,
            Section::Feedback => Icon::Bell,
            Section::Dialog => Icon::Info,
            Section::Text => Icon::TextSpan,
            Section::Nav => Icon::SideBar,
            Section::Layout => Icon::Dashboard,
            Section::History => Icon::History,
            Section::Data => Icon::Table,
            Section::Canvas => Icon::FitView,
            Section::Shortcuts => Icon::Keyboard,
            Section::Shell => Icon::Panel,
            Section::Markdown => Icon::FileText,
            Section::Files => Icon::Folder,
            Section::Icons => Icon::ImageStack,
            Section::Chart => Icon::Notebook,
            Section::Live => Icon::Play,
            Section::Annotate => Icon::Polygon,
        }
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
        match section {
            Section::Look => look::show(ui),
            Section::Controls => controls::show(ui, &mut self.controls),
            Section::Feedback => feedback::show(ui, &mut self.feedback),
            Section::Dialog => dialog::show(ui, &mut self.dialog),
            Section::Text => text::show(ui),
            Section::Nav => nav::show(ui, &mut self.nav),
            Section::Layout => layout::show(ui, &mut self.layout),
            Section::History => history::show(ui, &mut self.history),
            Section::Data => data::show(ui, &mut self.data),
            Section::Canvas => canvas::show(ui, &mut self.canvas),
            Section::Shortcuts => shortcuts::show(ui, &mut self.shortcuts),
            Section::Shell => shell::show(ui, &mut self.shell),
            Section::Markdown => markdown::show(ui),
            Section::Files => files::show(ui, &mut self.files),
            Section::Icons => icons::show(ui),
            Section::Chart => chart::show(ui, &mut self.chart),
            Section::Live => live::show(ui, &mut self.live),
            Section::Annotate => annotate::show(ui, &mut self.annotate),
        }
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
/// given (panels, scroll areas, canvases): `add` draws in it, clipped to it.
fn boxed(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let rect = sized(ui, height, add);
    let palette = Palette::of(ui);
    ui.painter().rect_stroke(rect, tokens::RADIUS, palette.line(palette.border), StrokeKind::Outside);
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
