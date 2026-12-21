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
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            let run = |events| {
                let mut shown = ((egui::Rect::NOTHING, egui::Rect::NOTHING), (false, false));
                frame_ctx(&ctx, events, |ui| {
                    crate::layout::enabled(ui, enabled, |ui| {
                        let toast =
                            ui.scope(|ui| Toast::new(Tone::Danger, "Disk full").dismissable(true).show(ui, |_| ()));
                        let banner = ui
                            .scope(|ui| Banner::new(Tone::Warning).title("Offline").dismissable(true).show(ui, |_| ()));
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
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let palette = theme.palette();
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            let width = ui.available_width();
            let shown = ui.scope(|ui| callout(ui, Tone::Warning, |ui| ui.label("Conflict")));
            assert!((shown.response.rect.width() - width).abs() < 1.0);
            let shown = ui.scope(|ui| crate::layout::well(ui, |ui| ui.label("ssh-ed25519 AAAA")));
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
        let shown = ui.scope(|ui| Toast::new(Tone::Info, &long).detail(&long).show(ui, |_| ()));
        assert!(shown.response.rect.width() <= TOAST_MAX_WIDTH + 2.0 * BANNER_MARGIN.left as f32 + 4.0);
    });
}

/// Whether `output` paints an icon (a mesh, as the stand-in icons are) `side` square in `ink`.
fn paints_icon(output: &egui::FullOutput, side: f32, ink: egui::Color32) -> bool {
    crate::testing::shapes(&output.shapes).into_iter().any(|shape| match shape {
        egui::Shape::Mesh(mesh) => {
            let rect = shape.visual_bounding_rect();
            (rect.width() - side).abs() < 0.5 && mesh.vertices.iter().all(|vertex| vertex.color == ink)
        }
        _ => false,
    })
}

/// Whether `output` paints a rect edged in `stroke`.
fn paints_edge(output: &egui::FullOutput, stroke: egui::Stroke) -> bool {
    crate::testing::shapes(&output.shapes)
        .into_iter()
        .any(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke == stroke))
}

/// A part showing a message in a tone.
type Part = fn(&mut Ui, Tone);

/// Under high contrast a banner, a callout and a toast say their tone by more than colour: the
/// tone's icon in its ink, and an edge in `border_strong`. The standard and glass themes keep
/// their look: no icon, a toast's dot.
#[test]
fn tones_are_marked_by_more_than_colour_under_high_contrast() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let high = palette.is_high_contrast();
        let ctx = crate::testing::in_theme(theme);
        crate::testing::with_icons(&ctx);
        for tone in [Tone::Danger, Tone::Warning, Tone::Success, Tone::Info] {
            let ink = tone.ink(&palette);
            let edge = palette.line(palette.border_strong);
            let parts: [(&str, Part); 3] = [
                ("banner", |ui, tone| {
                    Banner::new(tone).title("Offline").show(ui, |_| ());
                }),
                ("callout", |ui, tone| {
                    callout(ui, tone, |ui| ui.label("Conflict"));
                }),
                ("toast", |ui, tone| {
                    Toast::new(tone, "Saved").show(ui, |_| ());
                }),
            ];
            for (what, part) in parts {
                let mut output = frame_ctx(&ctx, Vec::new(), |ui| part(ui, tone));
                for _ in 0..2 {
                    output = frame_ctx(&ctx, Vec::new(), |ui| part(ui, tone));
                }
                let label = theme.label();
                assert_eq!(paints_icon(&output, ICON_SIZE, ink), high, "{label}: {what} {tone:?}'s icon");
                assert_eq!(paints_edge(&output, edge), high, "{label}: {what} {tone:?}'s edge");
            }
        }
    }
}

/// The strokes `output` paints as lines (egui's spinner is one): their bounds and colours.
fn spinner_strokes(output: &egui::FullOutput) -> Vec<(egui::Rect, egui::Color32)> {
    crate::testing::shapes(&output.shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Path(path) => match path.stroke.color {
                egui::epaint::ColorMode::Solid(colour) => Some((shape.visual_bounding_rect(), colour)),
                egui::epaint::ColorMode::UV(_) => None,
            },
            _ => None,
        })
        .collect()
}

/// The widgets laid out so far this pass, on every layer.
fn widget_count(ui: &Ui) -> usize {
    ui.ctx().viewport(|viewport| viewport.this_pass.widgets.layers().map(|(_, widgets)| widgets.len()).sum())
}

/// `spinner` and `busy` take the room they took before `Spinner`: a spinner an icon square,
/// and `busy`'s line as egui's own spinner of that size and the muted label lay it out.
#[test]
fn spinner_and_busy_keep_their_size_and_layout() {
    let ctx = themed(false);
    frame_ctx(&ctx, Vec::new(), |ui| {
        let spun = spinner(ui);
        assert_eq!(spun.rect.size(), egui::Vec2::splat(ICON_SIZE));
        assert!(!spun.sense.senses_click(), "a spinner answers no click");
        let line = busy(ui, "Loading").rect;
        let before = ui
            .horizontal(|ui| {
                ui.add(egui::Spinner::new().size(ICON_SIZE));
                ui.label(RichText::new("Loading").color(Palette::of(ui).text_muted));
            })
            .response
            .rect;
        assert_eq!(line.size(), before.size());
    });
}

/// Each size is one of the look's icon sizes, the room `show` takes.
#[test]
fn spinner_sizes_come_from_the_look() {
    let ctx = themed(true);
    assert_eq!(Spinner::new(), Spinner::new().size(SpinnerSize::Normal));
    frame_ctx(&ctx, Vec::new(), |ui| {
        for (size, side) in [
            (SpinnerSize::Small, crate::look::ICON_SMALL),
            (SpinnerSize::Normal, ICON_SIZE),
            (SpinnerSize::Large, crate::look::ICON_LARGE),
        ] {
            assert_eq!(size.side(), side);
            assert_eq!(Spinner::new().size(size).show(ui).rect.size(), egui::Vec2::splat(side), "{size:?}");
        }
    });
}

/// Painted over room something else owns, a spinner takes no room, moves no cursor and adds
/// no widget; it sits at the middle of that room, smaller where the room is, and keeps
/// itself animated.
#[test]
fn a_spinner_painted_at_a_rect_takes_no_room() {
    let ctx = themed(false);
    let thumbnail = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(96.0, 64.0));
    let mut counts = (0, 0);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        let (cursor, widgets) = (ui.cursor(), widget_count(ui));
        let painted = Spinner::new().size(SpinnerSize::Large).paint_at(ui, thumbnail);
        assert_eq!(painted.size(), egui::Vec2::splat(crate::look::ICON_LARGE));
        assert_eq!(painted.center(), thumbnail.center());
        assert_eq!(ui.cursor(), cursor);
        counts = (widgets, widget_count(ui));
    });
    assert_eq!(counts.0, counts.1, "no widget added");
    let strokes = spinner_strokes(&output);
    assert_eq!(strokes.len(), 1, "{strokes:?}");
    let room = egui::Rect::from_center_size(thumbnail.center(), egui::Vec2::splat(crate::look::ICON_LARGE));
    assert!(room.expand(2.0).contains_rect(strokes[0].0), "{strokes:?}");
    assert_eq!(output.viewport_output[&egui::ViewportId::ROOT].repaint_delay, std::time::Duration::ZERO);
}

/// A tiny rect gets a spinner as small as it; an empty one, a degenerate one or one out of
/// sight gets none; none of them panics or takes room.
#[test]
fn a_spinner_in_a_tiny_empty_or_clipped_rect_paints_within_it_or_not_at_all() {
    let ctx = themed(false);
    let paint = |rect: egui::Rect| {
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            let cursor = ui.cursor();
            let painted = Spinner::new().size(SpinnerSize::Large).paint_at(ui, rect);
            assert!(painted == egui::Rect::NOTHING || rect.contains_rect(painted), "{painted:?}");
            assert_eq!(ui.cursor(), cursor);
        });
        spinner_strokes(&output)
    };
    let tiny = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(6.0, 3.0));
    for (bounds, _) in paint(tiny) {
        assert!(tiny.expand(3.0).contains_rect(bounds), "{bounds:?}");
    }
    let empty = [
        egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::Vec2::ZERO),
        egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(40.0, 0.0)),
        egui::Rect::NOTHING,
        egui::Rect::EVERYTHING,
        egui::Rect::from_min_max(egui::pos2(f32::NAN, 0.0), egui::pos2(10.0, 10.0)),
    ];
    for rect in empty {
        assert!(paint(rect).is_empty(), "{rect:?}");
    }
    assert!(paint(egui::Rect::from_min_size(egui::pos2(-500.0, -500.0), egui::Vec2::splat(40.0))).is_empty());
    let clipped = egui::Rect::from_min_size(egui::pos2(-12.0, 20.0), egui::Vec2::splat(40.0));
    assert_eq!(paint(clipped).len(), 1, "partly in sight: painted, the clip cutting it");
}

/// In every theme the spinner is drawn in the strong text ink; in a disabled part under high
/// contrast in the disabled icon colour, elsewhere as egui fades the part.
#[test]
fn a_spinner_takes_its_ink_from_the_theme_and_the_disabled_style() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let palette = theme.palette();
        let mut strong = egui::Color32::TRANSPARENT;
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            strong = ui.visuals().strong_text_color();
            Spinner::new().show(ui);
            crate::layout::enabled(ui, false, |ui| {
                Spinner::new().show(ui);
                Spinner::new()
                    .paint_at(ui, egui::Rect::from_min_size(egui::pos2(300.0, 300.0), egui::Vec2::splat(40.0)));
            });
        });
        let strokes = spinner_strokes(&output);
        assert_eq!(strokes.len(), 3, "{theme:?}");
        assert_eq!(strokes[0].1, strong, "{theme:?}");
        assert_ne!(strokes[0].1, palette.page, "{theme:?}: seen on the page");
        match palette.disabled_style() {
            Some(style) => {
                assert_eq!(strokes[1].1, style.icon, "{theme:?}");
                assert_eq!(strokes[2].1, style.icon, "{theme:?}");
            }
            None => assert_eq!(strokes[1].1, strokes[2].1, "{theme:?}: faded alike"),
        }
    }
}
