//! The notification centre: every [`Notice`] said in the window, kept (the newest [`KEPT`]) and
//! counted until read, listed newest first in a popup under the program's bell. The bell
//! itself is the program's (a status bar's item); a click lists them, which reads them.

use egui::{ImageSource, Response, RichText, Ui};

use super::Notice;
use crate::look::{ICON_SIZE, LABEL_SIZE, NOTIFICATIONS_HEIGHT, NOTIFICATIONS_WIDTH, Palette};

/// How many notifications are kept.
pub const KEPT: usize = 50;

/// The notifications said, oldest first, and how many of them are not read.
#[derive(Clone, Debug, Default)]
pub struct Notifications {
    said: Vec<Notice>,
    unread: usize,
}

/// The program's icons the list shows: its clear-all action, and an error's and a notice's
/// mark.
pub struct NotificationIcons<'a> {
    /// The action that clears them all.
    pub clear: ImageSource<'a>,
    /// Before an error.
    pub error: ImageSource<'a>,
    /// Before a notice that is not an error.
    pub info: ImageSource<'a>,
}

impl Notifications {
    /// Keep `notice`, not read yet; the oldest goes past [`KEPT`].
    pub fn push(&mut self, notice: Notice) {
        self.said.push(notice);
        if self.said.len() > KEPT {
            self.said.remove(0);
        }
        self.unread = (self.unread + 1).min(self.said.len());
    }

    /// How many are not read yet.
    pub fn unread(&self) -> usize {
        self.unread
    }

    /// Those kept, oldest first.
    pub fn said(&self) -> &[Notice] {
        &self.said
    }

    /// Forget them all.
    pub fn clear(&mut self) {
        self.said.clear();
        self.unread = 0;
    }

    /// The list under `bell` (the program's bell, clicked to open it): a heading with the
    /// clear-all action, then each notification newest first, or a line saying there are none.
    /// Shown, they are read.
    pub fn popup(&mut self, bell: &Response, icons: NotificationIcons<'_>) {
        let mut clear = false;
        let close = egui::PopupCloseBehavior::CloseOnClickOutside;
        let shown = egui::Popup::menu(bell).close_behavior(close).show(|ui| {
            clear = self.list_ui(ui, icons);
        });
        if shown.is_some() {
            self.unread = 0;
        }
        if clear {
            self.clear();
        }
    }

    /// The list's contents; whether its clear-all action was clicked.
    fn list_ui(&self, ui: &mut Ui, icons: NotificationIcons<'_>) -> bool {
        let colours = Palette::of(ui);
        let words = crate::words();
        let mut clear = false;
        ui.set_width(NOTIFICATIONS_WIDTH);
        ui.horizontal(|ui| {
            let heading = words.text("trellis-notifications").to_uppercase();
            ui.label(RichText::new(heading).size(LABEL_SIZE).color(colours.text_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = words.text("trellis-notifications-clear");
                let enabled = !self.said.is_empty();
                clear = crate::controls::tool_button(ui, enabled, icons.clear, &label).clicked();
            });
        });
        if self.said.is_empty() {
            ui.label(RichText::new(words.text("trellis-notifications-none")).color(colours.text_muted));
            return clear;
        }
        egui::ScrollArea::vertical().max_height(NOTIFICATIONS_HEIGHT).show(ui, |ui| {
            for notice in self.said.iter().rev() {
                ui.separator();
                ui.horizontal_top(|ui| {
                    let (icon, tint) = if notice.error {
                        (icons.error.clone(), colours.danger)
                    } else {
                        (icons.info.clone(), colours.info_ink)
                    };
                    ui.add(crate::icons::image(icon, ICON_SIZE, tint));
                    ui.add(egui::Label::new(RichText::new(&notice.text).color(colours.text)).wrap());
                });
            }
        });
        clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{click, frame_ctx};

    fn icon() -> ImageSource<'static> {
        ImageSource::Texture(egui::load::SizedTexture::new(egui::TextureId::default(), [16.0; 2]))
    }

    fn icons() -> NotificationIcons<'static> {
        NotificationIcons { clear: icon(), error: icon(), info: icon() }
    }

    #[test]
    fn notifications_are_kept_counted_and_capped() {
        let mut kept = Notifications::default();
        kept.push(Notice::error("one"));
        kept.push(Notice::info("two"));
        assert_eq!(kept.unread(), 2);
        for _ in 0..KEPT {
            kept.push(Notice::error("more"));
        }
        assert_eq!(kept.said().len(), KEPT);
        assert_eq!(kept.unread(), KEPT);
        assert_eq!(kept.said()[0].text, "more", "the oldest go first");
        kept.clear();
        assert_eq!((kept.said().len(), kept.unread()), (0, 0));
    }

    #[test]
    fn opening_the_list_reads_them_in_both_themes() {
        for theme in crate::testing::variants() {
            let ctx = theme.ctx();
            let mut kept = Notifications::default();
            kept.push(Notice::error("disk full"));
            kept.push(Notice::info("saved"));
            let run = |events, kept: &mut Notifications| {
                let mut bell = egui::Rect::NOTHING;
                frame_ctx(&ctx, events, |ui| {
                    let response = ui.button("bell");
                    bell = response.rect;
                    kept.popup(&response, icons());
                });
                bell
            };
            let bell = run(Vec::new(), &mut kept);
            assert_eq!(kept.unread(), 2, "not read while closed");
            for event in click(bell.center()) {
                run(vec![event], &mut kept);
            }
            run(Vec::new(), &mut kept);
            assert_eq!(kept.unread(), 0, "read once listed");
            assert_eq!(kept.said().len(), 2, "still kept");
        }
    }
}
