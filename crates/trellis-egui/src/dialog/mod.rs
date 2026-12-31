//! Modal dialogs: a [`Dialog`] builder (a title with a close button, one of the look's widths,
//! a body that scrolls in the height the window leaves, a footer that stays in view), the
//! question before a step ([`confirm`]), and the keyboard and backdrop rules they share. What
//! a dialog is for ([`DialogKind`]) decides whether a click beside it closes it; a click on the
//! window's title bar never does ([`crate::window::clicked_on_bar`]).

mod confirm;

pub use confirm::{ConfirmSpec, confirm};

/// What was answered to a question with a go-ahead and a Cancel ([`confirm`],
/// [`confirm_actions`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Nothing yet: the question is still open.
    Open,
    /// Gone ahead with.
    Confirmed,
    /// Cancelled.
    Cancelled,
}

use crate::look::{
    DIALOG_CHROME_HEIGHT, DIALOG_CLEARANCE, DIALOG_FOOTER_ROOM, DIALOG_MEDIUM_WIDTH, DIALOG_NARROW_WIDTH,
    DIALOG_WIDE_WIDTH, Density, HEADLINE_SIZE, SPACE_M, SPACE_S,
};
use egui::{Context, Id, Key, Modal, ModalResponse, Response, RichText, Ui};

/// Window chrome including the host's shadow.
pub fn frame(ctx: &Context) -> egui::Frame {
    egui::Frame::window(&ctx.style_of(ctx.theme()))
}

/// A modal with the same frame as the host's windows.
pub fn modal(ctx: &Context, id: impl Into<Id>) -> Modal {
    Modal::new(id.into()).frame(frame(ctx))
}

/// The title row: `title`, wrapped when too long rather than losing its end (a host key's
/// warning), and the close button at the right: a dialog's and the preferences window's.
/// That button's response.
pub(crate) fn title_row(ui: &mut Ui, title: RichText) -> Response {
    ui.horizontal(|ui| {
        let room = (ui.available_width() - Density::of(ui).control_height() - ui.spacing().item_spacing.x).max(0.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.set_min_width(room);
            ui.add(egui::Label::new(title.size(HEADLINE_SIZE).strong()).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::controls::close_action(ui, &crate::words().text("trellis-close"))
        })
        .inner
    })
    .inner
}

/// Only the topmost dialog receives Enter, after focused editors and popups
/// ([`crate::input::take_key`]).
pub fn enter(ui: &Ui) -> bool {
    let ctx = ui.ctx();
    ctx.memory(|memory| memory.top_modal_layer() == Some(ui.layer_id()))
        && !ctx.egui_wants_keyboard_input()
        && crate::input::take_key(ui, Key::Enter)
}

/// Close requests and Escape. A popup receives Escape before the dialog
/// ([`crate::input::take_modal_key`]).
pub fn dismissed<T>(modal: &ModalResponse<T>) -> bool {
    modal.response.should_close() || crate::input::take_modal_key(modal, Key::Escape)
}

/// Place the primary action at the right edge without consuming the remaining height.
pub fn footer<R>(ui: &mut Ui, buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(SPACE_M);
    ui.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons).inner).inner
}

/// Draw both actions in a footer. Validation gates the primary action only.
/// Cancellation takes priority when Enter and a click arrive together.
pub fn confirm_actions(
    ui: &mut Ui,
    ready: bool,
    enter: bool,
    confirm: impl FnOnce(&mut Ui) -> Response,
    cancel: impl FnOnce(&mut Ui) -> Response,
) -> Decision {
    let go = crate::layout::enabled(ui, ready, confirm).inner;
    if cancel(ui).clicked() {
        Decision::Cancelled
    } else if ready && go.enabled() && (go.clicked() || enter) {
        Decision::Confirmed
    } else {
        Decision::Open
    }
}

/// A dialog's title in a dialog laid out by hand; pass `RichText::new(..).color(..)` for a
/// coloured one.
pub fn title(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    ui.label(text.into().size(HEADLINE_SIZE).strong())
}

/// How wide a dialog is (the look's three widths), never wider than the window allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogWidth {
    /// A question.
    Narrow,
    /// A form.
    Medium,
    /// A wide form or a table.
    Wide,
}

impl DialogWidth {
    /// The width in points.
    pub fn points(self) -> f32 {
        match self {
            Self::Narrow => DIALOG_NARROW_WIDTH,
            Self::Medium => DIALOG_MEDIUM_WIDTH,
            Self::Wide => DIALOG_WIDE_WIDTH,
        }
    }
}

/// What a dialog is for, which decides whether a click beside it closes it: a form keeps what
/// was typed; an explanation or a picture may be closed by a click outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    /// Fields, choices or a question to answer (every [`confirm`]).
    Form,
    /// Text to read (an About box, a shortcut sheet).
    Explanation,
    /// A picture to look at.
    Media,
}

impl DialogKind {
    /// Every kind, for tests over all of them.
    pub const ALL: [Self; 3] = [Self::Form, Self::Explanation, Self::Media];

    /// Whether a click on the backdrop closes it: the one place this is decided.
    pub const fn backdrop_closes(self) -> bool {
        match self {
            Self::Form => false,
            Self::Explanation | Self::Media => true,
        }
    }
}

/// A modal dialog: its title with a close button, width, kind (whether a click outside closes
/// it), whether Esc and Enter are its own, and its frame.
pub struct Dialog {
    id: Id,
    title: Option<RichText>,
    width: DialogWidth,
    kind: DialogKind,
    keyboard: bool,
    frame: Option<egui::Frame>,
}

/// What a dialog's frame returned: the contents' result, and whether it was closed (its close
/// button, Esc, a click outside when its kind allows).
pub struct DialogResponse<R> {
    /// What the contents returned.
    pub inner: R,
    /// Whether it was closed this frame.
    pub cancelled: bool,
    /// Whether it is the dialog on top.
    pub is_top_modal: bool,
    /// Whether a popup of it is open (which takes Escape first).
    pub any_popup_open: bool,
}

impl<R> DialogResponse<R> {
    /// Take `key`, pressed this frame without modifiers, for this dialog: whether it was
    /// pressed. The rule of [`crate::input::take_modal_key`]: only when, as it was shown, it
    /// was the top dialog and no popup of it was open, so a popup the key closed while the
    /// contents were drawn keeps it. Never when it was closed this frame: a dialog cancelled
    /// does not also go ahead. `ctx` is the one it was shown in.
    ///
    /// A dialog that keeps its own keyboard rules ([`Dialog::custom`]) reads its keys so:
    ///
    /// ```
    /// # fn wizard(ctx: &egui::Context) {
    /// use trellis_egui::dialog::Dialog;
    /// let shown = Dialog::custom("wizard").show_custom(ctx, |ui| ui.label("step one"));
    /// if shown.cancelled || shown.take_key(ctx, egui::Key::Escape) {
    ///     // close it
    /// } else if shown.take_key(ctx, egui::Key::Enter) {
    ///     // go to the next step
    /// }
    /// # }
    /// ```
    pub fn take_key(&self, ctx: &Context, key: Key) -> bool {
        !self.cancelled && crate::input::take_shown_modal_key(ctx, self.is_top_modal, self.any_popup_open, key)
    }
}

/// A dialog's contents being laid out: fixed parts, then a body that scrolls in the height
/// left, then the footer.
pub struct DialogUi<'a> {
    ui: &'a mut Ui,
    body_height: f32,
    keyboard: bool,
}

impl DialogUi<'_> {
    /// Contents that stay in view, taken from the body's height.
    pub fn fixed<R>(&mut self, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let before = self.ui.cursor().top();
        let result = contents(self.ui);
        self.body_height = (self.body_height - (self.ui.cursor().top() - before).max(0.0)).max(0.0);
        result
    }

    /// The body, scrolling within the height left (at `offset` when given; `fill` takes all of
    /// it even when short).
    pub fn scroll<R>(
        &mut self,
        offset: Option<f32>,
        fill: bool,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        // Never past the window's edge: the footer after it stays in view.
        let height = self.body_height.min((self.ui.available_height() - DIALOG_FOOTER_ROOM).max(0.0));
        let mut area =
            egui::ScrollArea::vertical().id_salt("dialog-body").max_height(height).auto_shrink([false, !fill]);
        if fill {
            area = area.min_scrolled_height(self.body_height);
        }
        if let Some(offset) = offset {
            area = area.vertical_scroll_offset(offset);
        }
        area.show(self.ui, contents)
    }

    /// [`Self::scroll`] where the user left it, no taller than its contents.
    pub fn body<R>(&mut self, contents: impl FnOnce(&mut Ui) -> R) -> R {
        self.scroll(None, false, contents).inner
    }

    /// [`Self::body`] at least `min_height` tall (as far as the window allows): a dialog whose
    /// lists fill up keeps its size as they do.
    pub fn body_at_least<R>(&mut self, min_height: f32, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let shown = self.scroll(None, false, contents);
        let short = min_height.min(self.body_height) - shown.content_size.y;
        if short > 0.0 {
            // Allocated, not skipped: the area is as tall as what was allocated.
            self.ui.allocate_space(egui::vec2(0.0, short));
        }
        shown.inner
    }

    /// The footer's buttons, given whether Enter asked for the enabled primary action. A text
    /// field keeps focus on a multi-line Enter, but gives it up on a single-line one.
    pub fn footer<R>(&mut self, buttons: impl FnOnce(&mut Ui, bool) -> R) -> R {
        let enter = self.keyboard && enter(self.ui);
        footer(self.ui, |ui| buttons(ui, enter))
    }
}

impl Dialog {
    /// A medium form titled `title`, closed by Esc and its close button.
    pub fn new(id: impl Into<Id>, title: impl Into<RichText>) -> Self {
        Self {
            id: id.into(),
            title: Some(title.into()),
            width: DialogWidth::Medium,
            kind: DialogKind::Form,
            keyboard: true,
            frame: None,
        }
    }

    /// A wide form without a title row, which keeps its own header and keyboard rules (a
    /// wizard).
    pub fn custom(id: impl Into<Id>) -> Self {
        Self {
            id: id.into(),
            title: None,
            width: DialogWidth::Wide,
            kind: DialogKind::Form,
            keyboard: false,
            frame: None,
        }
    }

    /// With `width`.
    pub fn width(mut self, width: DialogWidth) -> Self {
        self.width = width;
        self
    }

    /// Of `kind`, which decides whether a click outside closes it (a form, the default, keeps
    /// what was typed).
    pub fn kind(mut self, kind: DialogKind) -> Self {
        self.kind = kind;
        self
    }

    /// With `frame` instead of the look's.
    pub fn frame(mut self, frame: egui::Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    /// Show it laid out by [`DialogUi`].
    pub fn show<R>(self, ctx: &Context, contents: impl FnOnce(&mut DialogUi<'_>) -> R) -> DialogResponse<R> {
        let height = (ctx.content_rect().height() - DIALOG_CHROME_HEIGHT).max(0.0);
        let keyboard = self.keyboard;
        self.render(ctx, |ui| contents(&mut DialogUi { ui, body_height: height, keyboard }))
    }

    /// Show it with contents that lay themselves out.
    pub fn show_custom<R>(self, ctx: &Context, contents: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        self.render(ctx, contents)
    }

    /// Raise the modal `modal` above the dialogs opened before it in the same frame, and above
    /// everything the frame it opens.
    fn raise(ctx: &Context, modal: &Modal) {
        // egui leaves the order of areas opened in the same pass unspecified; one-level
        // sublayers make the parent/child order explicit.
        let layer = modal.area.layer();
        let pass = ctx.cumulative_pass_nr();
        let key = Id::new(("trellis-dialog-root", ctx.viewport_id()));
        let parent = ctx.data_mut(|data| match data.get_temp::<(u64, egui::LayerId)>(key) {
            Some((previous, parent)) if previous == pass => Some(parent),
            _ => {
                data.insert_temp(key, (pass, layer));
                None
            }
        });
        // Raised the frame it opens only: raised every frame, it would stay above its own
        // popups (a combo box's list opens in its own area), which then cannot be clicked.
        let opening = !ctx.memory(|memory| memory.areas().visible_last_frame(&layer));
        if let Some(parent) = parent.filter(|parent| *parent != layer) {
            ctx.set_sublayer(parent, layer);
        } else if opening {
            ctx.move_to_top(layer);
        }
    }

    /// Show the modal: its title row, then `contents`; closed by its button, Esc or a click
    /// outside when its kind allows (never by a click on the window's title bar).
    fn render<R>(self, ctx: &Context, contents: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let mut close = false;
        let mut modal = modal(ctx, self.id);
        if let Some(frame) = self.frame {
            modal = modal.frame(frame);
        }
        Self::raise(ctx, &modal);
        let width = self.width;
        let title = self.title;
        let before = ctx.memory(|memory| memory.area_rect(self.id));
        let response = modal.show(ctx, |ui| {
            ui.set_width(width.points().min((ctx.content_rect().width() - DIALOG_CLEARANCE).max(0.0)));
            // The area remembers last frame's size and lays its contents out in it; a body that
            // grew would be held to the old height by its scroll area. The ui may reach down to
            // the window's edge instead (the area is centred the frame after).
            let bottom = ctx.content_rect().bottom() - DIALOG_CLEARANCE / 2.0;
            ui.set_max_height((bottom - ui.max_rect().top()).max(0.0));
            if let Some(title) = title {
                close = title_row(ui, title).clicked();
                ui.add_space(SPACE_S);
            }
            contents(ui)
        });
        // Its place comes from last frame's size: once that changed (a keyboard took part of the
        // window), it is not at the middle before the next frame.
        let sized = |rect: egui::Rect| (rect.size() - response.response.rect.size()).abs().max_elem() > 0.5;
        if before.is_some_and(sized) {
            ctx.request_repaint();
        }
        let keyboard_close = self.keyboard && dismissed(&response);
        let outside_close =
            self.kind.backdrop_closes() && response.backdrop_response.clicked() && !crate::window::clicked_on_bar(ctx);
        DialogResponse {
            inner: response.inner,
            cancelled: close || keyboard_close || outside_close || response.response.should_close(),
            is_top_modal: response.is_top_modal,
            any_popup_open: response.any_popup_open,
        }
    }
}

#[cfg(test)]
mod tests;
