//! The title bar a program draws: one implementation for every program built on Trellis.
//!
//! On Windows and Linux the program's bar is the title bar: it draws minimize, maximize and
//! close ([`buttons`]), and its empty space moves the window, a double click maximizing it
//! ([`drag_area`]). On macOS the system's title bar is see-through over the bar and keeps
//! its own three buttons at the left ([`leading`]).
//!
//! On Windows the window keeps the system's frame, as VS Code's does:
//! `trellis_winframe` takes the caption into the window and the bar tells the system where
//! its empty space and the maximize button are, so the system moves, snaps and resizes the
//! window, also onto a screen of another scale. On Linux the window has no frame: the bar
//! asks the system to move and resize it (`StartDrag`, `BeginResize`, [`resize_edges`]).
//!
//! [`TitleBar`] lays the whole bar out the same in every program: the room
//! macOS's buttons take, the program's leading part (a logo, the menus), the empty space that
//! moves the window with a box in its middle (a command centre), the program's trailing part
//! and the window's buttons. What is in each part is the program's ([`Slot`]).

use egui::{Color32, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand};

use crate::icons::Icon;
use crate::look::shell::{
    COMMAND_CENTRE_MAX_WIDTH, COMMAND_CENTRE_MIN_WIDTH, COMMAND_CENTRE_SHARE, TITLE_BAR_HEIGHT, WINDOW_BUTTON_WIDTH,
    WINDOW_CLOSE_HOVER as CLOSE_HOVER, WINDOW_CLOSE_INK, WINDOW_MAC_BUTTONS,
};
use crate::look::{ACTION_SIZE, CONTROL_HEIGHT, DisabledStyle, ICON_SIZE, Palette, SPACE_M, SPACE_S};
use crate::window::{behind_dialog, maximized, resize_from_edges, set_bar, set_space};

/// Whether the program's bar is the window's title bar: everywhere but macOS, which keeps
/// its own over it.
pub const CUSTOM: bool = cfg!(not(target_os = "macos"));

/// Whether the window keeps the system's frame, which asks where the caption is
/// (`trellis_winframe`): on Windows.
pub const SYSTEM_FRAME: bool = cfg!(windows);

/// Held by the tests that tell the system where the caption is
/// (`Platform::Windows { caption_taken: true }`): the regions are the process's, so a test that
/// reads them back must not meet another one writing them.
#[cfg(test)]
pub(super) static CAPTION_REGIONS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Which system's way the bar follows. The public functions follow this computer's
/// ([`Platform::current`]); each way is a value, so that the tests check all three on any
/// computer through the same code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Platform {
    /// Windows: the system's frame kept, its caption taken by `trellis_winframe` once
    /// `caption_taken`.
    Windows { caption_taken: bool },
    /// Linux and the other systems: no frame; the bar moves and resizes the window.
    Linux,
    /// macOS: the system's title bar see-through over the bar, its three buttons kept.
    Mac,
}

impl Platform {
    /// Every way, for the tests that check them all on any computer.
    #[cfg(test)]
    pub(super) const ALL: [Platform; 4] =
        [Self::Windows { caption_taken: true }, Self::Windows { caption_taken: false }, Self::Linux, Self::Mac];

    /// This computer's.
    fn current() -> Self {
        if SYSTEM_FRAME {
            Self::Windows { caption_taken: trellis_winframe::installed() }
        } else if CUSTOM {
            Self::Linux
        } else {
            Self::Mac
        }
    }

    /// Whether the program's bar is the window's title bar ([`CUSTOM`]).
    fn custom(self) -> bool {
        self != Self::Mac
    }

    /// Whether the window keeps the system's frame ([`SYSTEM_FRAME`]).
    fn system_frame(self) -> bool {
        matches!(self, Self::Windows { .. })
    }

    /// The room at the bar's left end for the system's buttons: macOS's, none elsewhere.
    pub(super) fn leading_room(self) -> f32 {
        if self.custom() { 0.0 } else { WINDOW_MAC_BUTTONS }
    }

    /// See [`drawn`].
    pub(super) fn drawn(self) -> bool {
        match self {
            Self::Windows { caption_taken } => caption_taken,
            Self::Linux => true,
            Self::Mac => false,
        }
    }
}

/// Whether the bar draws the window's buttons: on Windows once the caption is taken (else
/// the system's title bar is still there), on Linux always, on macOS never.
pub fn drawn() -> bool {
    Platform::current().drawn()
}

/// `builder` as the bar needs it: the system's frame kept on Windows (its caption taken at
/// start with `trellis_winframe::install`), none on Linux, the system's title bar
/// see-through on macOS.
pub fn viewport(builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
    viewport_on(Platform::current(), builder)
}

/// [`viewport`] the way `platform` needs it.
fn viewport_on(platform: Platform, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
    match platform {
        Platform::Windows { .. } => builder,
        Platform::Linux => builder.with_decorations(false),
        Platform::Mac => builder.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false),
    }
}

/// The room at the bar's left end for the system's buttons (macOS).
pub fn leading(ui: &mut Ui) {
    leading_on(Platform::current(), ui);
}

/// [`leading`] the way `platform` needs it.
fn leading_on(platform: Platform, ui: &mut Ui) {
    ui.add_space(platform.leading_room());
}

/// A window button of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    /// The buttons right to left, as a right-to-left layout places them.
    const ALL: [Button; 3] = [Button::Close, Button::Maximize, Button::Minimize];

    /// Its icon, its label's message id and the command a click sends, the window `maximized`
    /// or not.
    fn spec(self, maximized: bool) -> (Icon, &'static str, ViewportCommand) {
        match self {
            Button::Minimize => (Icon::Minimize, "trellis-window-minimize", ViewportCommand::Minimized(true)),
            Button::Maximize if maximized => {
                (Icon::Restore, "trellis-window-restore", ViewportCommand::Maximized(false))
            }
            Button::Maximize => (Icon::Maximize, "trellis-window-maximize", ViewportCommand::Maximized(true)),
            Button::Close => (Icon::Close, "trellis-window-close", ViewportCommand::Close),
        }
    }

    /// Its fill and its icon's ink, `hovered` or not.
    fn colours(self, hovered: bool, palette: &Palette) -> (Color32, Color32) {
        match self {
            Button::Close if hovered => (CLOSE_HOVER, WINDOW_CLOSE_INK),
            _ if hovered => (palette.muted, palette.text),
            _ => (Color32::TRANSPARENT, palette.text),
        }
    }
}

/// The pointer over `rect` read past a dialog in front: (hovered, clicked).
fn raw_pointer(ui: &Ui, rect: Rect) -> (bool, bool) {
    ui.input(|input| {
        let pointer = &input.pointer;
        let inside = |position: Option<Pos2>| position.is_some_and(|position| rect.contains(position));
        (inside(pointer.hover_pos()), pointer.primary_clicked() && inside(pointer.interact_pos()))
    })
}

/// Whether the pointer is over `button` (its `response`) and whether it clicked it, read past a
/// dialog in front when `blocked`; neither while `ui` is disabled.
fn hit(platform: Platform, ui: &Ui, button: Button, response: &egui::Response, blocked: bool) -> (bool, bool) {
    if !ui.is_enabled() {
        return (false, false);
    }
    let (raw_hovered, raw_clicked) = if blocked { raw_pointer(ui, response.rect) } else { (false, false) };
    // The system has the pointer over maximize (for its snap layouts): its highlight comes from there.
    let snap = button == Button::Maximize && platform.system_frame() && trellis_winframe::maximize_hovered();
    (response.hovered() || raw_hovered || snap, response.clicked() || raw_clicked)
}

/// Close, maximize (restore) and minimize, right to left in a right-to-left layout, when
/// the bar draws them ([`drawn`]); where the maximize button is ([`Rect::NOTHING`] when none
/// is drawn). They work behind a dialog too: the bar must still move, minimize and close the
/// window. Disabled with the `Ui` ([`layout::enabled`](crate::layout::enabled)) they do not,
/// drawn where the look has a [`DisabledStyle`] in it with a dashed frame.
pub fn buttons(ui: &mut Ui) -> Rect {
    buttons_on(Platform::current(), ui)
}

/// [`buttons`] the way `platform` draws them.
fn buttons_on(platform: Platform, ui: &mut Ui) -> Rect {
    if !platform.drawn() {
        return Rect::NOTHING;
    }
    let height = ui.available_height().max(CONTROL_HEIGHT);
    let blocked = behind_dialog(ui);
    let is_maximized = maximized(ui.ctx());
    let mut maximize = Rect::NOTHING;
    for button in Button::ALL {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(WINDOW_BUTTON_WIDTH, height), Sense::click());
        if button == Button::Maximize {
            maximize = rect;
        }
        let (hovered, clicked) = hit(platform, ui, button, &response, blocked);
        let (icon, id, command) = button.spec(is_maximized);
        let (fill, ink) = match DisabledStyle::of(ui) {
            Some(style) => {
                style.paint_outline(ui.painter(), rect, 0.0);
                (Color32::TRANSPARENT, style.icon)
            }
            None => button.colours(hovered, &Palette::of(ui)),
        };
        paint(ui, rect, icon, fill, ink);
        let label = crate::words().text(id);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
        response.on_hover_text(&label);
        if clicked {
            ui.ctx().send_viewport_cmd(command);
        }
    }
    maximize
}

/// Draw a window button in `rect`: its fill, then its `icon` in `ink`.
fn paint(ui: &Ui, rect: Rect, icon: Icon, fill: Color32, ink: Color32) {
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    crate::icons::paint_raw(painter, Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIZE)), icon, ink);
}

/// The rest of the bar's row in a right-to-left layout, from `left` (where the program's
/// own things end) to what is already placed on the right.
pub fn rest_of_row(ui: &Ui, left: f32) -> Rect {
    let gap = ui.spacing().item_spacing.x;
    let right = if ui.min_rect().width() > 0.0 { ui.min_rect().left() - gap } else { ui.max_rect().right() };
    Rect::from_x_y_ranges((left + gap).min(right)..=right, ui.max_rect().y_range())
}

/// `rect` in the window's physical pixels, as the system's frame asks.
fn area(ctx: &egui::Context, rect: Rect) -> trellis_winframe::Area {
    trellis_winframe::Area::from_points(rect.min.into(), rect.max.into(), ctx.pixels_per_point())
}

/// The bar's empty `space`: dragging it moves the window, a double click maximizes or
/// restores it. `maximize` is the maximize button ([`buttons`]); `holes` are the program's
/// controls drawn over that space (a command centre), which stay clickable. On Windows the
/// system is told where they are and does the rest.
pub fn drag_area(ui: &mut Ui, space: Rect, maximize: Rect, holes: &[Rect]) {
    drag_area_on(Platform::current(), ui, space, maximize, holes);
}

/// [`drag_area`] the way `platform` moves the window.
fn drag_area_on(platform: Platform, ui: &mut Ui, space: Rect, maximize: Rect, holes: &[Rect]) {
    let ctx = ui.ctx().clone();
    set_space(&ctx, space);
    if platform == (Platform::Windows { caption_taken: true }) {
        let caption = (space.width() > 0.0).then(|| area(&ctx, space));
        let maximize = (maximize.width() > 0.0).then(|| area(&ctx, maximize));
        let holes: Vec<trellis_winframe::Area> = holes.iter().map(|hole| area(&ctx, *hole)).collect();
        trellis_winframe::set_regions(caption, maximize, &holes);
        return;
    }
    if !platform.custom() || space.width() <= 0.0 {
        return;
    }
    if behind_dialog(ui) {
        // The system ends the move at once when the pointer does not move.
        let pressed = ui.input(|input| {
            input.pointer.primary_pressed() && input.pointer.interact_pos().is_some_and(|at| space.contains(at))
        });
        if pressed {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        return;
    }
    let response = ui.interact(space, ui.id().with("trellis-window-drag"), Sense::click_and_drag());
    if response.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(&ctx)));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Which of the program's parts of the bar [`TitleBar::show`] asks it to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// At the bar's left, after the room for macOS's buttons, left to right: a logo, the menus.
    Leading,
    /// Left of the window's buttons, right to left: the layout's switches, a project's name.
    Trailing,
    /// The box in the bar's middle over its empty space (a command centre), which stays
    /// clickable: its `ui` is the box. Asked for only when the bar has room
    /// ([`TitleBar::centre`]).
    Centre,
}

/// The title bar across the window's top, the same in every program: [`TITLE_BAR_HEIGHT`]
/// high on the surface, the whole of it registered for
/// [`clicked_on_bar`](crate::window::clicked_on_bar). The window's
/// buttons, the room for macOS's and the space that moves the window are the bar's; the
/// program draws its parts in the [`Slot`]s.
#[derive(Clone, Copy, Debug)]
pub struct TitleBar {
    id: egui::Id,
    centre: bool,
}

impl TitleBar {
    /// A bar whose panel is kept under `id`.
    pub fn new(id: impl Into<egui::Id>) -> Self {
        Self { id: id.into(), centre: false }
    }

    /// Ask for a box in the bar's middle ([`Slot::Centre`]): a share of the bar up to
    /// [`COMMAND_CENTRE_MAX_WIDTH`], moved right of the leading part when they would meet, left
    /// out when it does not fit before the trailing part.
    pub fn centre(mut self) -> Self {
        self.centre = true;
        self
    }

    /// Draw the bar at the top of what `ui` has left; `slot` draws the program's parts.
    pub fn show(self, ui: &mut Ui, slot: impl FnMut(&mut Ui, Slot)) -> egui::Response {
        self.show_on(Platform::current(), ui, slot)
    }

    /// [`show`](Self::show) the way `platform` lays the bar out.
    #[expect(
        clippy::disallowed_methods,
        reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
    )]
    pub(super) fn show_on(self, platform: Platform, ui: &mut Ui, slot: impl FnMut(&mut Ui, Slot)) -> egui::Response {
        let frame = egui::Frame::new().fill(Palette::of(ui).surface);
        egui::Panel::top(self.id)
            .resizable(false)
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(frame)
            .show(ui, |ui| self.contents(platform, ui, slot))
            .response
    }

    /// The bar's row: leading, then right to left the buttons and trailing, the space between
    /// them, and the box over its middle.
    fn contents(self, platform: Platform, ui: &mut Ui, mut slot: impl FnMut(&mut Ui, Slot)) {
        let bar = ui.max_rect();
        set_bar(ui.ctx(), bar);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            leading_on(platform, ui);
            ui.add_space(SPACE_S);
            slot(ui, Slot::Leading);
            let leading_end = ui.min_rect().right();
            let mut centre = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let maximize = buttons_on(platform, ui);
                ui.add_space(SPACE_S);
                slot(ui, Slot::Trailing);
                let trailing_start = if ui.min_rect().width() > 0.0 { ui.min_rect().left() } else { bar.right() };
                centre =
                    self.centre.then(|| centre_rect(bar, leading_end + SPACE_M, trailing_start - SPACE_M)).flatten();
                let space = rest_of_row(ui, leading_end);
                drag_area_on(platform, ui, space, maximize, centre.as_slice());
            });
            if let Some(centre) = centre {
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                let mut middle = ui.new_child(egui::UiBuilder::new().max_rect(centre).layout(layout));
                slot(&mut middle, Slot::Centre);
            }
        });
    }
}

/// Where the box in the middle of `bar` goes between `left` and `right`: centred on the bar,
/// moved right of `left` when they would meet; none when it then reaches past `right` or is
/// narrower than [`COMMAND_CENTRE_MIN_WIDTH`].
fn centre_rect(bar: Rect, left: f32, right: f32) -> Option<Rect> {
    let width = (bar.width() * COMMAND_CENTRE_SHARE).min(COMMAND_CENTRE_MAX_WIDTH);
    let mut centre = Rect::from_center_size(bar.center(), egui::vec2(width, ACTION_SIZE));
    if centre.left() < left {
        centre = centre.translate(egui::vec2(left - centre.left(), 0.0));
    }
    (centre.right() <= right && width >= COMMAND_CENTRE_MIN_WIDTH).then_some(centre)
}

/// Resize the window from its edges where it has no frame of the system's (Linux); not while
/// it is maximized. On Windows the system's frame resizes it, on macOS the system's window.
pub fn resize_edges(ctx: &egui::Context) {
    if Platform::current() == Platform::Linux {
        resize_from_edges(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, ViewportId};

    /// One frame of a bar 400 points wide the way `platform` has it, its buttons on the
    /// right, its empty space before them with `holes` over it, with `events`: the commands
    /// it sent, and the maximize button and the space.
    fn frame(
        ctx: &egui::Context,
        platform: Platform,
        holes: &[Rect],
        events: Vec<Event>,
        time: f64,
    ) -> (Vec<ViewportCommand>, Rect, Rect) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
            events,
            time: Some(time),
            ..RawInput::default()
        };
        let mut placed = (Rect::NOTHING, Rect::NOTHING);
        let mut output = ctx.run_ui(input, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(400.0, 30.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let maximize = buttons_on(platform, ui);
                    let space = rest_of_row(ui, 0.0);
                    drag_area_on(platform, ui, space, maximize, holes);
                    placed = (maximize, space);
                },
            );
        });
        output.textures_delta.clear();
        let commands = output.viewport_output.remove(&ViewportId::ROOT).map(|v| v.commands).unwrap_or_default();
        (commands, placed.0, placed.1)
    }

    fn press(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    /// A click at `at`, pressed at `time`: the commands sent when it is let go.
    fn click(ctx: &egui::Context, platform: Platform, at: Pos2, time: f64) -> Vec<ViewportCommand> {
        frame(ctx, platform, &[], vec![Event::PointerMoved(at), press(at, true)], time);
        frame(ctx, platform, &[], vec![press(at, false)], time + 0.05).0
    }

    /// A drag of the bar's space from `at`, pressed at `time`: the commands sent.
    fn drag(ctx: &egui::Context, platform: Platform, at: Pos2, time: f64) -> Vec<ViewportCommand> {
        let mut sent = frame(ctx, platform, &[], vec![Event::PointerMoved(at), press(at, true)], time).0;
        sent.extend(frame(ctx, platform, &[], vec![Event::PointerMoved(at + Vec2::new(20.0, 0.0))], time + 0.1).0);
        sent.extend(frame(ctx, platform, &[], vec![press(at + Vec2::new(20.0, 0.0), false)], time + 0.2).0);
        sent
    }

    /// A double click at `at`, starting at `time`: the commands sent.
    fn double_click(ctx: &egui::Context, platform: Platform, at: Pos2, time: f64) -> Vec<ViewportCommand> {
        let mut sent = Vec::new();
        for (pressed, after) in [(true, 0.0), (false, 0.05), (true, 0.1), (false, 0.15)] {
            sent.extend(frame(ctx, platform, &[], vec![Event::PointerMoved(at), press(at, pressed)], time + after).0);
        }
        sent
    }

    /// Whether any of `sent` moves, maximizes or restores the window.
    fn moves_or_maximizes(sent: &[ViewportCommand]) -> bool {
        sent.iter().any(|command| matches!(command, ViewportCommand::StartDrag | ViewportCommand::Maximized(_)))
    }

    /// Close is the rightmost button, maximize the next, minimize the next, then the empty
    /// space; each button works.
    fn check_buttons(ctx: &egui::Context, platform: Platform) -> (Rect, Rect) {
        let (_, maximize, space) = frame(ctx, platform, &[], vec![], 0.0);
        let step = WINDOW_BUTTON_WIDTH + ctx.global_style().spacing.item_spacing.x;
        assert_eq!(maximize.width(), WINDOW_BUTTON_WIDTH);
        assert_eq!(maximize.right(), 400.0 - step, "maximize is next to close");
        let minimize = maximize.translate(Vec2::new(-step, 0.0));
        assert_eq!(space.right(), minimize.left() - (step - WINDOW_BUTTON_WIDTH), "the space ends at minimize");
        assert!(space.width() > 200.0, "{space:?}");
        let close = Pos2::new(400.0 - WINDOW_BUTTON_WIDTH / 2.0, 15.0);
        assert!(click(ctx, platform, close, 1.0).contains(&ViewportCommand::Close));
        assert!(click(ctx, platform, maximize.center(), 2.0).contains(&ViewportCommand::Maximized(true)));
        assert!(click(ctx, platform, minimize.center(), 3.0).contains(&ViewportCommand::Minimized(true)));
        (maximize, space)
    }

    /// Linux: three buttons; the bar's space moves the window and a double click maximizes it.
    #[test]
    fn on_linux_the_bar_draws_the_buttons_and_moves_and_maximizes_the_window() {
        let ctx = egui::Context::default();
        let (_, space) = check_buttons(&ctx, Platform::Linux);
        assert!(drag(&ctx, Platform::Linux, space.center(), 4.0).contains(&ViewportCommand::StartDrag));
        assert!(double_click(&ctx, Platform::Linux, space.center(), 5.0).contains(&ViewportCommand::Maximized(true)));
        let builder = viewport_on(Platform::Linux, egui::ViewportBuilder::default());
        assert_eq!(builder.decorations, Some(false), "no frame of the system's");
    }

    /// Windows with the caption taken: three buttons; the bar tells the system where its
    /// space, its maximize button and the controls over the space are, in physical pixels,
    /// and leaves moving and maximizing to the system (a double click on the caption is the
    /// system's, checked in `trellis_winframe`).
    #[test]
    fn on_windows_the_bar_draws_the_buttons_and_tells_the_system_where_its_caption_is() {
        let platform = Platform::Windows { caption_taken: true };
        let _regions = CAPTION_REGIONS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let ctx = egui::Context::default();
        let (maximize, space) = check_buttons(&ctx, platform);
        let hole = Rect::from_min_size(Pos2::new(100.0, 4.0), Vec2::new(80.0, 22.0));
        frame(&ctx, platform, &[hole], vec![], 6.0);
        let pixels = |rect: Rect| trellis_winframe::Area::from_points(rect.min.into(), rect.max.into(), 1.0);
        assert_eq!(
            trellis_winframe::current_regions(),
            (Some(pixels(space)), Some(pixels(maximize)), vec![pixels(hole)])
        );
        assert!(!moves_or_maximizes(&drag(&ctx, platform, space.center(), 7.0)), "the system moves it");
        assert!(!moves_or_maximizes(&double_click(&ctx, platform, space.center(), 8.0)), "the system maximizes it");
        let builder = viewport_on(platform, egui::ViewportBuilder::default());
        assert_eq!((builder.decorations, builder.titlebar_shown), (None, None), "the system's frame is kept");
    }

    /// Windows before the caption is taken: the system's title bar is still there with its
    /// buttons, so the bar draws none; its space still moves the window.
    #[test]
    fn on_windows_before_the_caption_is_taken_the_system_s_buttons_are_kept() {
        let platform = Platform::Windows { caption_taken: false };
        let ctx = egui::Context::default();
        let (_, maximize, space) = frame(&ctx, platform, &[], vec![], 0.0);
        assert_eq!(maximize, Rect::NOTHING);
        assert!(drag(&ctx, platform, space.center(), 1.0).contains(&ViewportCommand::StartDrag));
    }

    /// macOS: the system's title bar is see-through over the bar and keeps its buttons, at
    /// the left, where the bar leaves room; the bar draws none and leaves moving and
    /// maximizing to the system.
    #[test]
    fn on_macos_the_system_s_buttons_are_kept_and_given_room() {
        let ctx = egui::Context::default();
        let (_, maximize, space) = frame(&ctx, Platform::Mac, &[], vec![], 0.0);
        assert_eq!(maximize, Rect::NOTHING);
        assert!(!moves_or_maximizes(&drag(&ctx, Platform::Mac, space.center(), 1.0)));
        assert!(!moves_or_maximizes(&double_click(&ctx, Platform::Mac, space.center(), 2.0)));
        let builder = viewport_on(Platform::Mac, egui::ViewportBuilder::default());
        assert_eq!(
            (builder.fullsize_content_view, builder.title_shown, builder.titlebar_shown, builder.decorations),
            (Some(true), Some(false), Some(false), None)
        );
        for platform in Platform::ALL {
            let room = match platform {
                Platform::Mac => WINDOW_MAC_BUTTONS,
                Platform::Windows { .. } | Platform::Linux => 0.0,
            };
            assert_eq!(platform.leading_room(), room, "{platform:?}");
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                ui.horizontal(|ui| {
                    let start = ui.cursor().left();
                    leading_on(platform, ui);
                    assert_eq!(ui.cursor().left() - start, room, "{platform:?}");
                });
            });
            output.textures_delta.clear();
        }
    }

    /// Disabled with the `Ui`, the window's buttons send nothing when clicked, behind a dialog
    /// or not; under high contrast they are framed in the look's disabled colour in dashes,
    /// and elsewhere add no line of their own to egui's fade.
    #[test]
    fn disabled_window_buttons_send_nothing() {
        for theme in crate::look::Theme::ALL {
            let style = theme.palette().disabled_style();
            for on in [true, false] {
                let ctx = crate::testing::in_theme(theme);
                crate::testing::with_icons(&ctx);
                let maximize = std::cell::Cell::new(Rect::NOTHING);
                let run = |events: Vec<Event>| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                        events,
                        ..RawInput::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let layout = egui::Layout::right_to_left(egui::Align::Center);
                        ui.allocate_ui_with_layout(Vec2::new(400.0, 30.0), layout, |ui| {
                            maximize.set(crate::layout::enabled(ui, on, |ui| buttons_on(Platform::Linux, ui)).inner);
                        });
                    });
                    output.textures_delta.clear();
                    output
                };
                run(Vec::new());
                let at = maximize.get().center();
                run(vec![Event::PointerMoved(at), press(at, true)]);
                let output = run(vec![press(at, false)]);
                let sent = output.viewport_output.get(&ViewportId::ROOT).map_or(0, |viewport| viewport.commands.len());
                assert_eq!(sent > 0, on, "{} enabled {on}: sent {sent}", theme.label());
                let dashes = crate::testing::shapes(&output.shapes)
                    .into_iter()
                    .filter(|shape| {
                        matches!(shape, egui::Shape::LineSegment { stroke, .. }
                            if style.is_some_and(|style| stroke.color == style.border))
                    })
                    .count();
                let expected = !on && style.is_some();
                assert_eq!(dashes > 8, expected, "{} enabled {on}: {dashes} dashes", theme.label());
            }
        }
    }

    /// This computer's way is the one its system has.
    #[test]
    fn this_computer_s_way_follows_its_system() {
        let platform = Platform::current();
        assert_eq!(platform.custom(), CUSTOM);
        assert_eq!(platform.system_frame(), SYSTEM_FRAME);
        assert_eq!(drawn(), platform.drawn());
    }

    #[test]
    fn the_rest_of_a_right_to_left_row_starts_where_asked() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.allocate_exact_size(Vec2::new(100.0, 20.0), Sense::hover());
                let rest = rest_of_row(ui, 50.0);
                assert!(rest.left() > 50.0 && rest.right() < ui.max_rect().right() - 100.0, "{rest:?}");
            });
        });
        output.textures_delta.clear();
    }
}
