//! Feedback: banners in every tone, callouts and wells, toasts, the short texts and spinners,
//! the notification centre, and the messages that float at the window's bottom.

use egui::Ui;
use trellis::egui::controls;
use trellis::egui::feedback::notices::NoticeSlot;
use trellis::egui::feedback::notifications::{NotificationIcons, Notifications};
use trellis::egui::feedback::{self, Floor, Notice, Spinner, SpinnerSize};
use trellis::egui::icons::Icon;
use trellis::egui::layout;
use trellis::egui::look::{self as tokens, Palette, Tone};
use trellis::egui::words;

use super::{caption, group};

/// The thumbnail a spinner is painted over while its picture loads.
const THUMBNAIL: egui::Vec2 = egui::Vec2::new(96.0, 64.0);

/// What the page keeps: the notifications said, whether the dismissable banner is shown, and
/// the bottom messages asked for.
pub struct State {
    notifications: Notifications,
    banner: bool,
    floor: bool,
    notice: Option<Notice>,
    slot: NoticeSlot,
    said: usize,
}

impl Default for State {
    fn default() -> Self {
        let mut notifications = Notifications::default();
        notifications.push(Notice::info("Indexed 12 480 images"));
        notifications.push(Notice::error("Could not reach the training server"));
        Self { notifications, banner: true, floor: false, notice: None, slot: NoticeSlot::default(), said: 0 }
    }
}

/// Every tone with what a banner in it might say.
const TONES: [(Tone, &str); 5] = [
    (Tone::Info, "A new version is ready to install."),
    (Tone::Success, "All 240 images are labelled."),
    (Tone::Warning, "Three classes have fewer than ten examples."),
    (Tone::Danger, "The project folder can no longer be written to."),
    (Tone::Muted, "Sync is paused while offline."),
];

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    let trellis = words();
    group(ui, "Banners", |ui| {
        for (tone, text) in TONES {
            feedback::Banner::new(tone).title(text).show(ui, |_| {});
            ui.add_space(tokens::SPACE_XS);
        }
        if state.banner {
            let retry = trellis.text("trellis-retry");
            let shut = feedback::Banner::new(Tone::Danger)
                .title("Upload failed: with an action and a close button.")
                .dismissable(true)
                .show(ui, |ui| {
                    controls::Button::new(retry).compact().show(ui);
                });
            state.banner = !shut;
        } else if controls::text_link(ui, "Show the dismissable banner again").clicked() {
            state.banner = true;
        }
    });
    group(ui, "Callouts and wells", |ui| {
        // Each is as wide as the space it is in, so they stack.
        feedback::callout(ui, Tone::Warning, |ui| ui.label("A callout: a note set apart in a tone."));
        ui.add_space(tokens::SPACE_S);
        feedback::callout(ui, Tone::Info, |ui| ui.label("Another, in the info tone."));
        ui.add_space(tokens::SPACE_S);
        layout::well(ui, |ui| ui.label("A well: text set into the page."));
    });
    group(ui, "Toasts", |ui| {
        ui.horizontal_top(|ui| {
            feedback::Toast::new(Tone::Success, "Saved").dismissable(true).show(ui, |_| {});
            feedback::Toast::new(Tone::Danger, "Export failed")
                .detail("Disk full: 0 bytes left.")
                .dismissable(true)
                .show(ui, |ui| {
                    controls::Button::new(words().text("trellis-retry")).compact().show(ui);
                });
            feedback::Toast::new(Tone::Info, "Copied").show(ui, |_| {});
        });
    });
    group(ui, "Short texts and progress", |ui| {
        ui.horizontal(|ui| {
            feedback::error_text(ui, "An error said inline.");
            feedback::warning_text(ui, "A warning said inline.");
            feedback::spinner(ui);
            feedback::busy(ui, "Loading the model…");
        });
    });
    group(ui, "Spinners", |ui| {
        caption(ui, "Spinner in the look's sizes, in room of its own or painted over a thumbnail that owns its room.");
        ui.horizontal(|ui| {
            for size in [SpinnerSize::Small, SpinnerSize::Normal, SpinnerSize::Large] {
                Spinner::new().size(size).show(ui);
                ui.add_space(tokens::SPACE_M);
            }
            let (thumbnail, _) = ui.allocate_exact_size(THUMBNAIL, egui::Sense::hover());
            ui.painter().rect_filled(thumbnail, tokens::RADIUS, Palette::of(ui).muted);
            Spinner::new().size(SpinnerSize::Large).paint_at(ui, thumbnail);
            ui.add_space(tokens::SPACE_M);
            layout::enabled(ui, false, |ui| feedback::busy(ui, "Disabled"));
        });
    });
    group(ui, "Notification centre", |ui| notifications(ui, state));
    group(ui, "At the window's bottom", |ui| {
        caption(ui, "The floating messages stand on floors at the window's bottom centre, none covering another.");
        ui.horizontal(|ui| {
            let label = if state.floor { "Hide the status message" } else { "Show a status message" };
            if controls::secondary_button(ui, label).clicked() {
                state.floor = !state.floor;
            }
            if controls::secondary_button(ui, "Say a notice").clicked() {
                state.said += 1;
                state.notice = Some(Notice::info(format!("Notice number {}", state.said)));
            }
        });
    });
    if state.floor {
        feedback::bottom_message(ui.ctx(), Floor::Status, true, |ui| {
            if feedback::Toast::new(Tone::Muted, "Copying 3 of 12 files…").dismissable(true).show(ui, |_| {}) {
                state.floor = false;
            }
        });
    }
    let ctx = ui.ctx().clone();
    state.slot.expire(&mut state.notice, None);
    state.slot.show(&ctx, &mut state.notice, false);
}

/// The bell, its count, and the list it opens.
fn notifications(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        let unread = state.notifications.unread();
        let icon = if unread > 0 { Icon::BellUnread } else { Icon::Bell };
        let bell = controls::icon_action(ui, icon, &words().text("trellis-notifications"));
        let icons =
            NotificationIcons { clear: Icon::ClearAll.into(), error: Icon::Error.into(), info: Icon::Info.into() };
        state.notifications.popup(&bell, icons);
        caption(ui, &format!("{unread} unread: click the bell"));
        if controls::secondary_button(ui, "Push a notification").clicked() {
            state.said += 1;
            state.notifications.push(Notice::info(format!("Notification number {}", state.said)));
        }
    });
}
