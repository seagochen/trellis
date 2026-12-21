//! What a program says about what happened: the [`Notice`] a step leaves, floating notices
//! (toasts) stacked at the window's bottom centre, strips across a page (banners), boxes in a
//! tone (callouts), a spinner ([`Spinner`], in its own room or over a thumbnail) and inline
//! error, warning and busy text (a sunken box of text to copy is [`crate::layout::well`]).
//! [`notices`] keeps the window's one notice; [`notifications`] the list of all said, under
//! a bell.
//!
//! Under high contrast a banner, a callout and a toast say their tone by more than colour:
//! the tone's icon ([`tone_icon`]) in its ink, and an edge in `border_strong`.

pub mod notices;
pub mod notifications;

use std::time::Instant;

use egui::{Color32, Frame, Rect, RichText, Ui, Vec2};

use crate::icons::{Icon, IconImage};
use crate::look::{
    BANNER_MARGIN, CARD_RADIUS, DisabledStyle, FLOOR_BASE, FLOOR_GAP, ICON_LARGE, ICON_SIZE, ICON_SMALL, Ink, Palette,
    RADIUS, TOAST_DOT, TOAST_MAX_WIDTH, Tone,
};

/// A message for the window to show: what was done, or what failed.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// What it says.
    pub text: String,
    /// Whether something failed.
    pub error: bool,
    /// When it was said.
    pub at: Instant,
    /// The earlier error this step put right, if any ([`Notice::resolving`]).
    pub resolves: Option<Instant>,
}

impl Notice {
    /// Something done.
    pub fn info(text: impl Into<String>) -> Self {
        Self { text: text.into(), error: false, at: Instant::now(), resolves: None }
    }

    /// Something that failed.
    pub fn error(text: impl Into<String>) -> Self {
        Self { text: text.into(), error: true, at: Instant::now(), resolves: None }
    }

    /// This notice, of a step that put `error` right: it replaces that error, while other errors
    /// stay ([`notices::NoticeSlot`]).
    pub fn resolving(mut self, error: &Notice) -> Self {
        self.resolves = Some(error.at);
        self
    }

    /// Its tone: danger for an error, success otherwise.
    pub fn tone(&self) -> Tone {
        if self.error { Tone::Danger } else { Tone::Success }
    }

    /// Whether `other` is the same notice: text, kind and time.
    pub fn same(&self, other: &Notice) -> bool {
        self.at == other.at && self.error == other.error && self.text == other.text
    }
}

/// The icon that says `tone` without its colour: an error's, a warning's, a tick for something
/// done, an "i" for something to know; none for what matters less.
pub fn tone_icon(tone: Tone) -> Option<Icon> {
    match tone {
        Tone::Danger => Some(Icon::Error),
        Tone::Warning => Some(Icon::Warning),
        Tone::Success => Some(Icon::Check),
        Tone::Info => Some(Icon::Info),
        Tone::Muted => None,
    }
}

/// The mark of `tone` before a message under high contrast: its icon in its ink; none in the
/// other looks, where the tone's colours say it.
fn tone_mark(palette: &Palette, tone: Tone) -> Option<IconImage<'static>> {
    let icon = tone_icon(tone).filter(|_| palette.is_high_contrast())?;
    Some(crate::icons::image(icon, ICON_SIZE, Ink::Tone(tone)))
}

/// The frame of a banner or a callout in `tone`: its soft fill and, under high contrast, an
/// edge in `border_strong`.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn tone_frame(palette: &Palette, tone: Tone) -> Frame {
    let edge = palette.by_contrast(egui::Stroke::NONE, palette.line(palette.border_strong));
    Frame::new().fill(tone.fill(palette)).stroke(edge).inner_margin(BANNER_MARGIN)
}

/// The floors of the floating messages at the window's bottom centre, lowest first: each stands
/// on the ones under it, so none covers another, and the lowest over a status bar
/// ([`FLOOR_BASE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    /// A lasting status: what is being copied, a sync's conflicts.
    Status,
    /// The window's notice, and the spinner while something loads.
    Notice,
    /// A question about the page: changes not yet submitted.
    Question,
}

/// Each floor's height when last shown, and in which pass: a floor not shown in the last pass
/// takes no room.
type Floors = [Option<(u64, f32)>; 3];

/// Show `add` as the message of `floor` at the window's bottom centre, over the messages of the
/// floors under it shown now; `interactable` when it has a button or a ×.
pub fn bottom_message<R>(ctx: &egui::Context, floor: Floor, interactable: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let key = egui::Id::new("trellis-bottom-messages");
    let pass = ctx.cumulative_pass_nr();
    let floors: Floors = ctx.data(|data| data.get_temp(key)).unwrap_or_default();
    let below: f32 = floors[..floor as usize]
        .iter()
        .flatten()
        .filter(|(shown, _)| *shown + 1 >= pass)
        .map(|(_, height)| height + FLOOR_GAP)
        .sum();
    let shown = egui::Area::new(egui::Id::new(("trellis-bottom-message", floor as usize)))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -(FLOOR_BASE + below)))
        .order(egui::Order::Foreground)
        .interactable(interactable)
        .show(ctx, add);
    ctx.data_mut(|data| {
        let floors = data.get_temp_mut_or_default::<Floors>(key);
        floors[floor as usize] = Some((pass, shown.response.rect.height()));
    });
    shown.inner
}

/// An error message, wrapped; pass `RichText::new(..).small()` for a small one.
pub fn error_text(ui: &mut Ui, text: impl Into<RichText>) -> egui::Response {
    let palette = Palette::of(ui);
    ui.add(egui::Label::new(text.into().color(palette.danger)).wrap())
}

/// A warning, wrapped: a setting that will not apply, data that may be lost.
pub fn warning_text(ui: &mut Ui, text: impl Into<RichText>) -> egui::Response {
    let palette = Palette::of(ui);
    ui.add(egui::Label::new(text.into().color(palette.warning)).wrap())
}

/// The spinner of work in progress, an icon's size ([`Spinner`] at its normal size).
pub fn spinner(ui: &mut Ui) -> egui::Response {
    Spinner::new().show(ui)
}

/// How big a [`Spinner`] is: the look's icon sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinnerSize {
    /// A small icon's ([`ICON_SMALL`]): in a dense row, beside small text.
    Small,
    /// An icon's ([`ICON_SIZE`]): beside a line of text, as [`spinner`] and [`busy`] draw it.
    #[default]
    Normal,
    /// A large icon's ([`ICON_LARGE`]): over a picture or an empty pane while it loads.
    Large,
}

impl SpinnerSize {
    /// Its side, from the look.
    pub fn side(self) -> f32 {
        match self {
            Self::Small => ICON_SMALL,
            Self::Normal => ICON_SIZE,
            Self::Large => ICON_LARGE,
        }
    }
}

/// The spinner of work in progress, set up and then shown in its own room ([`Spinner::show`])
/// or painted over room something else owns, such as a thumbnail ([`Spinner::paint_at`]). Its
/// ink is the theme's strong text; in a disabled part under high contrast, the disabled icon
/// colour ([`DisabledStyle`]), elsewhere faded as egui fades the part.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, thumbnail: egui::Rect) {
/// use trellis_egui::feedback::{Spinner, SpinnerSize};
/// Spinner::new().size(SpinnerSize::Small).show(ui);
/// Spinner::new().size(SpinnerSize::Large).paint_at(ui, thumbnail);
/// # }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use = "a spinner shows nothing until `show` or `paint_at`"]
pub struct Spinner {
    size: SpinnerSize,
    /// The ink a Trellis part works out for the ground it draws on (a status bar in the
    /// accent); `None`: the theme's strong text.
    ink: Option<Color32>,
}

impl Spinner {
    /// A spinner at its normal size.
    pub fn new() -> Self {
        Self::default()
    }

    /// At `size`.
    pub fn size(self, size: SpinnerSize) -> Self {
        Self { size, ..self }
    }

    /// In `ink`, a state colour the calling part works out for its ground (on the accent);
    /// the disabled style still comes first.
    pub(crate) fn ink(self, ink: Color32) -> Self {
        Self { ink: Some(ink), ..self }
    }

    /// In room of its own, its side square, at the cursor; the response is that room's.
    pub fn show(self, ui: &mut Ui) -> egui::Response {
        ui.add(self.widget(ui).size(self.size.side()))
    }

    /// Painted at the middle of `rect`, smaller where `rect` is: it takes no room, moves no
    /// cursor and answers no pointer. Where it painted; an empty `rect` paints nothing
    /// (`Rect::NOTHING`).
    pub fn paint_at(self, ui: &Ui, rect: Rect) -> Rect {
        let side = self.size.side().min(rect.width()).min(rect.height());
        let centre = rect.center();
        if side.is_nan() || side <= 0.0 || !centre.is_finite() {
            return Rect::NOTHING;
        }
        let painted = Rect::from_center_size(centre, Vec2::splat(side));
        self.widget(ui).paint_at(ui, painted);
        painted
    }

    /// egui's spinner in this one's ink.
    fn widget(self, ui: &Ui) -> egui::Spinner {
        let ink = DisabledStyle::of(ui)
            .map_or_else(|| self.ink.unwrap_or_else(|| ui.visuals().strong_text_color()), |style| style.icon);
        egui::Spinner::new().color(ink)
    }
}

/// Work in progress: a [`spinner`] and what it is doing, in muted text; the response is the
/// whole line's.
pub fn busy(ui: &mut Ui, text: impl Into<RichText>) -> egui::Response {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        spinner(ui);
        ui.label(text.into().color(palette.text_muted));
    })
    .response
}

/// The frame of a floating notice: a small card over the page.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
pub fn toast_frame(ui: &Ui) -> Frame {
    let palette = Palette::of(ui);
    Frame::new()
        .fill(palette.surface)
        .stroke(palette.line(palette.by_contrast(palette.border, palette.border_strong)))
        .corner_radius(CARD_RADIUS)
        .shadow(ui.visuals().popup_shadow)
        .inner_margin(BANNER_MARGIN)
}

/// A floating notice, set up and then shown ([`Toast::show`]): a dot in its tone's ink (its
/// icon under high contrast), its text, a small muted detail line under it, then the caller's
/// actions (buttons) and, when dismissable, a ×.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui) {
/// use trellis_egui::feedback::Toast;
/// use trellis_egui::look::Tone;
/// let closed = Toast::new(Tone::Danger, "Export failed").detail("Disk full").dismissable(true).show(ui, |_| {});
/// # }
/// ```
#[must_use = "a toast shows nothing until `show`"]
pub struct Toast<'a> {
    tone: Tone,
    text: &'a str,
    detail: Option<&'a str>,
    dismissable: bool,
}

impl<'a> Toast<'a> {
    /// A toast in `tone` saying `text`.
    pub fn new(tone: Tone, text: &'a str) -> Self {
        Self { tone, text, detail: None, dismissable: false }
    }

    /// With a small muted `detail` line under its text (the file being copied), cut to one
    /// line and shown whole on hover.
    pub fn detail(self, detail: &'a str) -> Self {
        Self { detail: Some(detail), ..self }
    }

    /// With a × at its end when `dismissable`.
    pub fn dismissable(self, dismissable: bool) -> Self {
        Self { dismissable, ..self }
    }

    /// Show it in `ui`, `actions` adding its buttons after its text. True when the × was
    /// clicked.
    pub fn show(self, ui: &mut Ui, actions: impl FnOnce(&mut Ui)) -> bool {
        let Self { tone, text, detail, dismissable } = self;
        let palette = Palette::of(ui);
        let mut dismissed = false;
        toast_frame(ui).show(ui, |ui| {
            ui.set_max_width(TOAST_MAX_WIDTH);
            ui.horizontal(|ui| {
                if let Some(mark) = tone_mark(&palette, tone) {
                    ui.add(mark);
                } else {
                    let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(TOAST_DOT), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), TOAST_DOT / 2.0, tone.ink(&palette));
                }
                toast_text(ui, &palette, text, detail);
                actions(ui);
                if dismissable {
                    dismissed = crate::controls::dismiss_button(ui, &crate::words().text("trellis-close")).clicked();
                }
            });
        });
        dismissed
    }
}

/// A toast's `text` and, under it, its `detail` cut to one line.
fn toast_text(ui: &mut Ui, palette: &Palette, text: &str, detail: Option<&str>) {
    match detail {
        None => {
            ui.add(egui::Label::new(RichText::new(text).color(palette.text)).wrap());
        }
        Some(detail) => {
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(text).color(palette.text)).wrap());
                ui.add(egui::Label::new(RichText::new(detail).small().color(palette.text_muted)).truncate())
                    .on_hover_text(detail);
            });
        }
    }
}

/// A strip across the page or dialog in its tone's soft fill (marked under high contrast, see
/// the module), set up and then shown ([`Banner::show`]): its title in the tone's ink, then
/// the caller's actions in the same wrapped row and, when dismissable, a × at the right end.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui) {
/// use trellis_egui::feedback::Banner;
/// use trellis_egui::look::Tone;
/// Banner::new(Tone::Warning).title(egui::RichText::new("Offline").strong()).show(ui, |_| {});
/// # }
/// ```
#[must_use = "a banner shows nothing until `show`"]
pub struct Banner {
    tone: Tone,
    title: Option<RichText>,
    dismissable: bool,
}

impl Banner {
    /// A banner in `tone`, saying nothing until given a title.
    pub fn new(tone: Tone) -> Self {
        Self { tone, title: None, dismissable: false }
    }

    /// Saying `title`, wrapped (pass `RichText::new(..).strong()` for a strong one).
    pub fn title(self, title: impl Into<RichText>) -> Self {
        Self { title: Some(title.into()), ..self }
    }

    /// With a × at its right end when `dismissable`.
    pub fn dismissable(self, dismissable: bool) -> Self {
        Self { dismissable, ..self }
    }

    /// Show it in `ui`, `actions` adding its buttons after its title. True when the × was
    /// clicked.
    pub fn show(self, ui: &mut Ui, actions: impl FnOnce(&mut Ui)) -> bool {
        use egui::{Align, Layout};
        let Self { tone, title, dismissable } = self;
        let palette = Palette::of(ui);
        let ink = tone.ink(&palette);
        let mark = tone_mark(&palette, tone);
        crate::layout::framed(ui, tone_frame(&palette, tone), |ui| {
            let line = |ui: &Ui| egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
            // Reserve the right edge for the × before measuring the rest of the row.
            let row = |ui: &mut Ui| {
                ui.allocate_ui_with_layout(line(ui), Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
                    if let Some(mark) = mark {
                        ui.add(mark);
                    }
                    if let Some(title) = title {
                        ui.add(egui::Label::new(title.color(ink)).wrap());
                    }
                    actions(ui);
                });
            };
            if dismissable {
                ui.allocate_ui_with_layout(line(ui), Layout::right_to_left(Align::Center), |ui| {
                    let clicked = crate::controls::dismiss_button(ui, &crate::words().text("trellis-close")).clicked();
                    row(ui);
                    clicked
                })
                .inner
            } else {
                row(ui);
                false
            }
        })
        .inner
    }
}

/// A full-width box in `tone`'s soft fill around `add_contents` (marked under high contrast,
/// see the module, its icon before the contents): a warning before a step, a conflict to
/// answer, a tip.
pub fn callout<R>(ui: &mut Ui, tone: Tone, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let palette = Palette::of(ui);
    let mark = tone_mark(&palette, tone);
    crate::layout::framed(ui, tone_frame(&palette, tone).corner_radius(RADIUS), |ui| match mark {
        Some(mark) => {
            ui.horizontal_top(|ui| {
                ui.add(mark);
                ui.vertical(add_contents).inner
            })
            .inner
        }
        None => add_contents(ui),
    })
}

#[cfg(test)]
mod tests;
