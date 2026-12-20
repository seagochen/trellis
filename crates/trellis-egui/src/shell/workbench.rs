//! The workbench's skeleton: the status bar across the foot, the activity bar down the left edge,
//! the side bar beside it, the auxiliary bar at the right, the panel under the editing area and
//! the editing area itself. Where each part goes, its size, its colours, its edge and the room
//! it leaves the others are the workbench's; what is in each part is the program's
//! ([`Part`]). The window's title bar, when the program draws it, comes before
//! ([`super::title_bar::TitleBar`]).

use egui::{Frame, Id, Ui};

use crate::layout::{Side, Splitter};
use crate::look::{
    ACTIVITY_SIZE, AUXILIARY_MIN_WIDTH, AUXILIARY_WIDTH, EDITOR_MIN_WIDTH, PANEL_HEIGHT, PANEL_MARGIN,
    PANEL_MIN_HEIGHT, Palette, SIDE_BAR_MIN_WIDTH, SIDE_BAR_WIDTH, SPACE_XXS, STATUS_BAR_HEIGHT, TAB_HEIGHT,
};

/// A part of the workbench the program fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The status bar across the window's foot: a row of items, left to right, centred.
    Status,
    /// The activity bar down the left edge: the views' buttons, top to bottom, touching.
    Activity,
    /// The side bar beside the activity bar: a view (files, search, a page's navigation).
    Side,
    /// The auxiliary bar at the right (an assistant).
    Auxiliary,
    /// The panel under the editing area: its tab row, and below it the tab shown unless
    /// folded.
    Panel,
    /// The editing area: what is left.
    Editor,
}

/// The status bar's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusTone {
    /// The surface, as the bars around it.
    #[default]
    Plain,
    /// The accent, while something takes over the window (a debugging session); its items
    /// then use [`crate::nav::StatusEmphasis::OnAccent`].
    Accent,
}

/// How wide the side bar is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SideWidth {
    /// Its edge dragged, [`SIDE_BAR_WIDTH`] at first and never under [`SIDE_BAR_MIN_WIDTH`],
    /// always leaving the editing area [`EDITOR_MIN_WIDTH`].
    Dragged,
    /// This wide, its edge fixed (a page's navigation).
    Fixed(f32),
}

/// How the panel under the editing area is shown. Each is a panel of its own, so that
/// folding or maximizing it keeps the height it had open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelShape {
    /// Folded down to its tab row.
    Folded,
    /// As tall as it is dragged, between [`PANEL_MIN_HEIGHT`] and all but a tab row of the
    /// editing area.
    Open,
    /// All but a tab row of the editing area, so that another file can still be chosen.
    Maximized,
}

/// The workbench's parts shown this frame and how; built each frame and [`Workbench::show`]n.
#[derive(Clone, Debug)]
pub struct Workbench {
    id: String,
    status: Option<StatusTone>,
    activity: bool,
    side: Option<SideWidth>,
    auxiliary: bool,
    panel: Option<PanelShape>,
}

impl Workbench {
    /// A workbench of the editing area alone; each part's panel is kept under an id made from
    /// `id` ([`Self::id`]).
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), status: None, activity: false, side: None, auxiliary: false, panel: None }
    }

    /// Show the status bar, in `tone`.
    pub fn status_bar(mut self, tone: StatusTone) -> Self {
        self.status = Some(tone);
        self
    }

    /// Show the activity bar.
    pub fn activity_bar(mut self) -> Self {
        self.activity = true;
        self
    }

    /// Show the side bar, `width` wide.
    pub fn side_bar(mut self, width: SideWidth) -> Self {
        self.side = Some(width);
        self
    }

    /// Show the auxiliary bar at the right, its edge dragged ([`AUXILIARY_WIDTH`] at first,
    /// never under [`AUXILIARY_MIN_WIDTH`]), always leaving the editing area
    /// [`EDITOR_MIN_WIDTH`].
    pub fn auxiliary_bar(mut self) -> Self {
        self.auxiliary = true;
        self
    }

    /// Show the panel under the editing area, as `shape` says.
    pub fn panel(mut self, shape: PanelShape) -> Self {
        self.panel = Some(shape);
        self
    }

    /// The id `part`'s egui panel is kept under (the open panel's; the folded one adds
    /// `-folded`, the maximized one `-maximized`): `{id}-status`, `{id}-activity`, `{id}-side`,
    /// `{id}-auxiliary`, `{id}-panel`, `{id}-editor`.
    pub fn id(&self, part: Part) -> Id {
        Id::new(self.name(part))
    }

    /// See [`Self::id`].
    fn name(&self, part: Part) -> String {
        let suffix = match part {
            Part::Status => "status",
            Part::Activity => "activity",
            Part::Side => "side",
            Part::Auxiliary => "auxiliary",
            Part::Panel => "panel",
            Part::Editor => "editor",
        };
        format!("{}-{suffix}", self.id)
    }

    /// Draw the parts shown in what `ui` has left, in this order: the status bar, the activity
    /// bar, the side bar, the auxiliary bar, the panel and the editing area; `part` fills each.
    #[expect(
        clippy::disallowed_methods,
        reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
    )]
    pub fn show(self, ui: &mut Ui, mut part: impl FnMut(&mut Ui, Part)) {
        let palette = Palette::of(ui);
        if let Some(tone) = self.status {
            self.status_ui(ui, tone, &palette, &mut part);
        }
        if self.activity {
            let frame = Frame::new().fill(palette.surface);
            egui::Panel::left(self.id(Part::Activity)).resizable(false).exact_size(ACTIVITY_SIZE).frame(frame).show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    part(ui, Part::Activity);
                },
            );
        }
        if let Some(width) = self.side {
            self.side_ui(ui, width, &palette, &mut part);
        }
        if self.auxiliary {
            // On the surface with the panel's margin, as the panel: not egui's own side panel frame.
            let frame = Frame::new().fill(palette.surface).inner_margin(PANEL_MARGIN);
            let widths = dragged_widths(ui, AUXILIARY_MIN_WIDTH);
            Splitter::new(self.id(Part::Auxiliary), Side::Right, AUXILIARY_WIDTH, widths).frame(frame).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                part(ui, Part::Auxiliary);
            });
        }
        if let Some(shape) = self.panel {
            self.panel_ui(ui, shape, &palette, &mut part);
        }
        let open_panel = self.panel == Some(PanelShape::Open);
        egui::CentralPanel::default().frame(Frame::new().fill(palette.page)).show(ui, |ui| {
            // The open panel's edge is the panel's to drag: the editing area, drawn after it,
            // would take the drag.
            let mut area = ui.max_rect();
            if open_panel {
                area.max.y -= ui.style().interaction.resize_grab_radius_side;
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| part(ui, Part::Editor));
        });
    }

    /// The status bar: its colour, the line along its top, a centred row.
    #[expect(
        clippy::disallowed_methods,
        reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
    )]
    fn status_ui(&self, ui: &mut Ui, tone: StatusTone, palette: &Palette, part: &mut impl FnMut(&mut Ui, Part)) {
        let fill = match tone {
            StatusTone::Plain => palette.surface,
            StatusTone::Accent => palette.accent,
        };
        egui::Panel::bottom(self.id(Part::Status))
            .resizable(false)
            .exact_size(STATUS_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(fill))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(rect.x_range(), rect.top() + 0.5, palette.line(palette.border));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_XXS;
                    part(ui, Part::Status);
                });
            });
    }

    /// The side bar, dragged or fixed, on the surface; what it draws kept inside it.
    #[expect(
        clippy::disallowed_methods,
        reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
    )]
    fn side_ui(&self, ui: &mut Ui, width: SideWidth, palette: &Palette, part: &mut impl FnMut(&mut Ui, Part)) {
        let frame = Frame::new().fill(palette.surface);
        let contents = |ui: &mut Ui| {
            // Filled, a dragged bar keeps the width it was dragged to, whatever its view holds.
            ui.set_min_width(ui.available_width());
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            part(ui, Part::Side);
        };
        match width {
            SideWidth::Dragged => {
                Splitter::new(self.id(Part::Side), Side::Left, SIDE_BAR_WIDTH, dragged_widths(ui, SIDE_BAR_MIN_WIDTH))
                    .frame(frame)
                    .show(ui, contents);
            }
            SideWidth::Fixed(width) => {
                egui::Panel::left(self.id(Part::Side))
                    .resizable(false)
                    .exact_size(width)
                    .frame(frame)
                    .show(ui, contents);
            }
        }
    }

    /// The panel under the editing area, folded, open or maximized.
    #[expect(
        clippy::disallowed_methods,
        reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
    )]
    fn panel_ui(&self, ui: &mut Ui, shape: PanelShape, palette: &Palette, part: &mut impl FnMut(&mut Ui, Part)) {
        let frame = Frame::new().fill(palette.surface).inner_margin(PANEL_MARGIN);
        let name = self.name(Part::Panel);
        let tallest = ui.available_height() - TAB_HEIGHT;
        match shape {
            PanelShape::Folded => {
                egui::Panel::bottom(Id::new(format!("{name}-folded")))
                    .resizable(false)
                    .exact_size(TAB_HEIGHT)
                    .frame(frame)
                    .show(ui, |ui| part(ui, Part::Panel));
            }
            PanelShape::Maximized => {
                egui::Panel::bottom(Id::new(format!("{name}-maximized")))
                    .resizable(false)
                    .exact_size(tallest.max(TAB_HEIGHT))
                    .frame(frame)
                    .show(ui, |ui| part(ui, Part::Panel));
            }
            PanelShape::Open => {
                // Never below the default: a size clamped in a window's first frames would be kept.
                let most = tallest.max(PANEL_HEIGHT);
                Splitter::new(Id::new(name), Side::Bottom, PANEL_HEIGHT, PANEL_MIN_HEIGHT..=most).frame(frame).show(
                    ui,
                    |ui| {
                        // Filled, it keeps the height it was dragged to.
                        ui.set_min_height(ui.available_height());
                        part(ui, Part::Panel);
                    },
                );
            }
        }
    }
}

/// The widths a bar dragged in `ui` may take: from `least` up to what leaves the editing area
/// [`EDITOR_MIN_WIDTH`] of the room left, `least` giving way in a window too narrow for both.
fn dragged_widths(ui: &Ui, least: f32) -> std::ops::RangeInclusive<f32> {
    let most = (ui.available_width() - EDITOR_MIN_WIDTH).max(0.0);
    least.min(most)..=most
}
