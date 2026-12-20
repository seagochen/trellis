//! The window's notice: the one [`Notice`] pages, dialogs and commands leave in the program's
//! slot, floating at the window's bottom centre ([`Floor::Notice`]) with a spinner while
//! something loads. A notice goes after [`INFO_FOR`]; an error after [`ERROR_FOR`], when its ×
//! is clicked, or when the window leaves the scope (a project) it came up in; a notice that is
//! not an error, written later, does not push an error out unless it [`Notice::resolving`] it.

use std::time::{Duration, Instant};

use super::{Floor, Notice, Toast, bottom_message, toast_frame};

/// How long a notice that is not an error stays.
pub const INFO_FOR: Duration = Duration::from_secs(6);

/// How long an error stays at most: long enough to be read, not left over the page for good.
pub const ERROR_FOR: Duration = Duration::from_secs(30);

/// The notice the window shows, remembered across frames: whatever writes into the slot, an
/// error shown stays until it is dismissed, a newer error replaces it, [`ERROR_FOR`] has passed
/// or the window shows another scope than the one it came up in. A notice that is not an error,
/// written over it, is dropped.
#[derive(Default)]
pub struct NoticeSlot(Option<Notice>, Option<Owner>);

/// The error shown (by its time) and the scope the window showed when it came up (`None`: none,
/// a program's start page).
struct Owner {
    at: Instant,
    scope: Option<String>,
}

impl NoticeSlot {
    /// What shows of `slot`: what was written there, unless that is a notice that is not an
    /// error written over the error shown.
    pub fn of<'a>(&'a self, slot: &'a Option<Notice>) -> Option<&'a Notice> {
        match (&self.0, slot) {
            (Some(held), Some(written))
                if held.error && !written.error && !held.same(written) && written.resolves != Some(held.at) =>
            {
                Some(held)
            }
            _ => slot.as_ref(),
        }
    }

    /// Put what shows back in `slot`, and remember it.
    pub fn settle(&mut self, slot: &mut Option<Notice>) {
        let shown = self.of(slot).cloned();
        slot.clone_from(&shown);
        self.0 = shown;
    }

    /// Drop a notice shown long enough, and an error once the window shows another `scope` than
    /// the one it came up in (`None`: no scope).
    pub fn expire(&mut self, notice: &mut Option<Notice>, scope: Option<&str>) {
        self.settle(notice);
        let Some(shown) = notice.as_ref() else { return };
        let gone = if shown.error {
            let owner = match self.1.take() {
                Some(owner) if owner.at == shown.at => owner,
                _ => Owner { at: shown.at, scope: scope.map(str::to_string) },
            };
            let gone = owner.scope.as_deref() != scope || shown.at.elapsed() > ERROR_FOR;
            self.1 = Some(owner);
            gone
        } else {
            shown.at.elapsed() > INFO_FOR
        };
        if gone {
            self.forget(notice);
        }
    }

    /// Take the notice shown away, and forget it: an error dismissed or gone does not come
    /// back over the next notice.
    fn forget(&mut self, notice: &mut Option<Notice>) {
        *notice = None;
        self.settle(notice);
    }

    /// The notice and, while something loads (`busy`), a spinner, at the window's bottom
    /// centre; an error goes when its × is clicked.
    pub fn show(&mut self, ctx: &egui::Context, notice: &mut Option<Notice>, busy: bool) {
        self.settle(notice);
        if notice.is_none() && !busy {
            return;
        }
        let error = notice.as_ref().is_some_and(|notice| notice.error);
        let mut dismissed = false;
        bottom_message(ctx, Floor::Notice, error, |ui| {
            ui.vertical(|ui| {
                if let Some(notice) = notice.as_ref() {
                    dismissed = Toast::new(notice.tone(), &notice.text).dismissable(notice.error).show(ui, |_| ());
                }
                if busy {
                    toast_frame(ui).show(ui, super::spinner);
                }
            });
        });
        if dismissed {
            self.forget(notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(slot: &Option<Notice>) -> Option<&str> {
        slot.as_ref().map(|notice| notice.text.as_str())
    }

    #[test]
    fn a_correction_resolves_only_the_error_it_addressed() {
        let required = Notice::error("fill visibility");
        let mut shown = NoticeSlot::default();
        let mut slot = Some(required.clone());
        shown.settle(&mut slot);
        slot = Some(Notice::info("saved").resolving(&required));
        shown.settle(&mut slot);
        assert_eq!(text(&slot), Some("saved"));
        slot = Some(Notice::error("disk full"));
        shown.settle(&mut slot);
        slot = Some(Notice::info("saved").resolving(&required));
        shown.settle(&mut slot);
        assert_eq!(text(&slot), Some("disk full"));
    }

    #[test]
    fn an_error_stays_until_dismissed_or_replaced_by_a_newer_error() {
        let mut shown = NoticeSlot::default();
        let mut slot = Some(Notice::error("disk full"));
        shown.settle(&mut slot);
        slot = Some(Notice::info("saved"));
        assert_eq!(shown.of(&slot).map(|notice| notice.text.as_str()), Some("disk full"));
        shown.settle(&mut slot);
        assert_eq!(text(&slot), Some("disk full"));
        slot = Some(Notice::error("host unreachable"));
        shown.settle(&mut slot);
        assert_eq!(text(&slot), Some("host unreachable"));
        slot = None;
        shown.settle(&mut slot);
        assert!(slot.is_none());
        slot = Some(Notice::info("saved"));
        shown.settle(&mut slot);
        slot = Some(Notice::info("exported"));
        shown.settle(&mut slot);
        assert_eq!(text(&slot), Some("exported"));
        slot = Some(Notice::error("refused"));
        shown.expire(&mut slot, None);
        assert_eq!(text(&slot), Some("refused"));
    }

    #[test]
    fn an_error_stays_with_its_scope_for_a_while() {
        let mut shown = NoticeSlot::default();
        let mut slot = Some(Notice::error("path must be absolute"));
        shown.expire(&mut slot, Some("a"));
        shown.expire(&mut slot, Some("a"));
        assert_eq!(text(&slot), Some("path must be absolute"), "the same scope");
        shown.expire(&mut slot, Some("b"));
        assert!(slot.is_none(), "another scope");
        slot = Some(Notice::error("refused"));
        shown.expire(&mut slot, Some("b"));
        shown.expire(&mut slot, None);
        assert!(slot.is_none(), "no scope");
        slot = Some(Notice::error("cannot open"));
        shown.expire(&mut slot, None);
        shown.expire(&mut slot, Some("a"));
        assert!(slot.is_none());
        let old = Instant::now()
            .checked_sub(ERROR_FOR + Duration::from_secs(1))
            .expect("the clock is far past a few seconds");
        slot = Some(Notice { at: old, ..Notice::error("host unreachable") });
        shown.expire(&mut slot, Some("a"));
        assert!(slot.is_none());
    }

    #[test]
    fn an_error_and_the_spinner_float_over_the_bottom_edge_in_both_themes() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let mut shown = NoticeSlot::default();
            let mut slot = Some(Notice::error("disk full"));
            let mut drawn = egui::Rect::NOTHING;
            for _ in 0..3 {
                let output = crate::testing::frame_ctx(&ctx, Vec::new(), |ui| shown.show(ui.ctx(), &mut slot, true));
                drawn =
                    output.shapes.iter().map(|shape| shape.shape.visual_bounding_rect()).fold(drawn, |a, b| a.union(b));
            }
            assert!(drawn.bottom() < crate::testing::screen().bottom(), "over the window's bottom edge");
            assert_eq!(text(&slot), Some("disk full"), "shown until dismissed");
        }
    }

    /// An error dismissed by its × is gone: the next notice written shows, not the error.
    #[test]
    fn a_dismissed_error_does_not_come_back_over_the_next_notice() {
        use egui_kittest::kittest::Queryable;
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(600.0, 300.0)).build_ui_state(
            |ui, (shown, slot): &mut (NoticeSlot, Option<Notice>)| shown.show(ui.ctx(), slot, false),
            (NoticeSlot::default(), Some(Notice::error("disk full"))),
        );
        harness.run_steps(3);
        harness.get_by_label(&crate::words().text("trellis-close")).click();
        harness.run_steps(3);
        assert_eq!(text(&harness.state().1), None, "dismissed");
        harness.state_mut().1 = Some(Notice::info("saved"));
        harness.run_steps(3);
        assert_eq!(text(&harness.state().1), Some("saved"), "the error stays gone");
    }
}
