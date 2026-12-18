#![allow(clippy::unwrap_used, reason = "tests")]

use super::*;
use crate::testing::{click, frame_ctx, themed};

/// Where each floor's message is after `passes` passes of a window showing `floors`.
fn placed(floors: &[Floor], passes: usize) -> Vec<egui::Rect> {
    let ctx = egui::Context::default();
    let mut rects = Vec::new();
    for _ in 0..passes {
        rects.clear();
        frame_ctx(&ctx, Vec::new(), |ui| {
            for floor in floors {
                rects.push(bottom_message(ui.ctx(), *floor, false, |ui| ui.label("message").rect));
            }
        });
    }
    rects
}

#[test]
fn the_messages_at_the_bottom_stand_on_each_other() {
    let rects = placed(&[Floor::Question, Floor::Notice, Floor::Status], 3);
    let (question, notice, status) = (rects[0], rects[1], rects[2]);
    assert!(notice.bottom() < status.top(), "{notice:?} over {status:?}");
    assert!(question.bottom() < notice.top(), "{question:?} over {notice:?}");
    assert!((status.bottom() - (crate::testing::screen().bottom() - FLOOR_BASE)).abs() < 1.0, "the look's base");
    let alone = placed(&[Floor::Question], 3)[0];
    assert!((alone.bottom() - status.bottom()).abs() < 1.0, "alone, a message takes the lowest place");
}

#[test]
fn a_notice_s_tone_follows_whether_it_failed() {
    assert_eq!(Notice::info("saved").tone(), Tone::Success);
    assert_eq!(Notice::error("refused").tone(), Tone::Danger);
    let error = Notice::error("refused");
    assert!(error.same(&error.clone()));
    assert!(!error.same(&Notice { text: "other".into(), ..error.clone() }));
    assert_eq!(Notice::info("fixed").resolving(&error).resolves, Some(error.at));
}

/// The × of a toast and of a banner: clicked, they say so; a disabled one does not.
#[test]
fn toasts_and_banners_are_dismissed_by_their_cross_in_both_themes() {
    for theme in crate::testing::variants() {
        let dark = theme.dark;
        for enabled in [true, false] {
            let ctx = theme.ctx();
            let run = |events| {
                let mut shown = ((egui::Rect::NOTHING, egui::Rect::NOTHING), (false, false));
                frame_ctx(&ctx, events, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        let toast = ui.scope(|ui| toast(ui, Tone::Danger, "Disk full", true, |_| ()));
                        let banner = ui.scope(|ui| banner(ui, Tone::Warning, "Offline", |_| (), true));
                        shown = ((toast.response.rect, banner.response.rect), (toast.inner, banner.inner));
                    });
                });
                shown
            };
            let ((toast, banner), _) = run(Vec::new());
            let cross = |rect: egui::Rect| {
                egui::pos2(rect.right() - BANNER_MARGIN.right as f32 - crate::look::DISMISS_SIZE / 2.0, rect.center().y)
            };
            let mut dismissed = (false, false);
            for event in click(cross(toast)) {
                dismissed.0 |= run(vec![event]).1.0;
            }
            for event in click(cross(banner)) {
                dismissed.1 |= run(vec![event]).1.1;
            }
            assert_eq!(dismissed, (enabled, enabled), "dark {dark}, enabled {enabled}");
        }
    }
}

#[test]
fn callouts_and_wells_take_the_width_and_their_tone_s_fill() {
    for theme in crate::testing::variants() {
        let ctx = theme.ctx();
        let palette = theme.palette();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            let width = ui.available_width();
            let shown = ui.scope(|ui| callout(ui, Tone::Warning, |ui| ui.label("Conflict")));
            assert!((shown.response.rect.width() - width).abs() < 1.0);
            let shown = ui.scope(|ui| well(ui, |ui| ui.label("ssh-ed25519 AAAA")));
            assert!((shown.response.rect.width() - width).abs() < 1.0);
            error_text(ui, "Wrong");
            warning_text(ui, "Careful");
            let spun = spinner(ui);
            assert!((spun.rect.height() - ICON_SIZE).abs() < 0.5, "one spinner size");
            busy(ui, "Loading");
        });
        let painted = format!("{:?}", output.shapes);
        for colour in [palette.warning_soft, palette.muted, palette.danger, palette.warning] {
            assert!(painted.contains(&format!("{colour:?}")), "{colour:?} painted");
        }
    }
}

#[test]
fn a_toast_with_a_detail_keeps_to_its_width() {
    let ctx = themed(false);
    frame_ctx(&ctx, Vec::new(), |ui| {
        let long = "copying ".repeat(40);
        let shown = ui.scope(|ui| toast_detailed(ui, Tone::Info, &long, Some(&long), false, |_| ()));
        assert!(shown.response.rect.width() <= TOAST_MAX_WIDTH + 2.0 * BANNER_MARGIN.left as f32 + 4.0);
    });
}
