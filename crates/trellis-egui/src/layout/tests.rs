//! The layout parts: a page's fixed heading over a bounded body, overlays that keep to their
//! picture, grids, boards, foldable cards and panels whose edge is dragged, in both themes.

use egui::{Color32, Context, Event, Id, Pos2, RawInput, Rect, Shape, Vec2, pos2, vec2};

use super::overlay::overlay_badge;
use super::*;
use crate::look::{
    DARK, LIGHT, OVERLAY_BACKDROP, OVERLAY_BAR_HEIGHT, OVERLAY_SIZE, PROGRESS_HEIGHT, Palette, SPACE_L, SPACE_XS, Tone,
    contrast_ratio,
};
use crate::testing::{click, frame_ctx, pointer, themed};
use crate::testing::{fills, icon};

struct Layout {
    heading: Rect,
    body: Rect,
    used: Rect,
    available: Rect,
    scroll: Id,
    content_top: f32,
}

fn draw(ctx: &Context, name: &str, fill: bool) -> Layout {
    let mut layout = Layout {
        heading: Rect::NOTHING,
        body: Rect::NOTHING,
        used: Rect::NOTHING,
        available: Rect::NOTHING,
        scroll: Id::NULL,
        content_top: 0.0,
    };
    let input =
        RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(640.0, 400.0))), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        layout.available = ui.available_rect_before_wrap();
        let id_salt = Id::new(name);
        layout.scroll = ui.id().with(egui::IdSalt::new(id_salt)).with(egui::IdSalt::new("page-body"));
        let page = Page::new(name).title("Title").subtitle("Subtitle");
        let body = if fill { Body::Fill } else { Body::Scroll { max_width: Some(320.0) } };
        page.body(body).show(
            ui,
            &mut (),
            |ui, ()| layout.heading = ui.min_rect(),
            |ui, ()| {
                layout.body = ui.available_rect_before_wrap();
                layout.content_top = ui.cursor().top();
                if fill {
                    ui.allocate_space(ui.available_size());
                } else {
                    ui.allocate_space(vec2(300.0, 2000.0));
                }
            },
        );
        layout.used = ui.min_rect();
    });
    output.textures_delta.clear();
    layout
}

#[test]
fn scroll_is_bounded_and_heading_stays_fixed_when_content_moves() {
    let ctx = Context::default();
    let before = draw(&ctx, "classes", false);
    let mut state = egui::scroll_area::State::load(&ctx, before.scroll).expect("scroll state");
    state.offset.y = 800.0;
    state.store(&ctx, before.scroll);
    let after = draw(&ctx, "classes", false);
    assert!(after.used.bottom() <= after.available.bottom() + 0.1);
    assert_eq!(before.heading, after.heading);
    assert!((before.content_top - after.content_top - 800.0).abs() < 0.1);
    assert!(after.body.width() <= 320.1);
    // Each page keeps its own position.
    let other = draw(&ctx, "export", false);
    assert!((other.content_top - before.content_top).abs() < 0.1);
    assert!((draw(&ctx, "classes", false).content_top - after.content_top).abs() < 0.1);
}

#[test]
fn fill_receives_the_complete_remaining_rectangle() {
    let ctx = Context::default();
    let layout = draw(&ctx, "dataset", true);
    assert!(layout.body.top() > layout.heading.bottom());
    assert_eq!(layout.body.left(), layout.available.left());
    assert_eq!(layout.body.right(), layout.available.right());
    assert_eq!(layout.body.bottom(), layout.available.bottom());
    assert!(layout.used.bottom() <= layout.available.bottom() + 0.1);
}

/// A page's heading with actions gives back what they gave, the actions at the right.
#[test]
fn a_heading_s_actions_sit_at_its_right() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let mut action = Rect::NOTHING;
        frame_ctx(&ctx, Vec::new(), |ui| {
            action = page_header(ui, "Overview", Some("What the project holds"), |ui| {
                crate::controls::secondary_button(ui, "New").rect
            })
            .inner;
            page_header(ui, "Plain", None, |_| {});
            card_title(ui, "Card");
        });
        assert!(action.right() > crate::testing::screen().width() - 40.0, "{action:?}");
    }
}

/// A heading's row is as tall as the taller of its title and its actions: the title's own
/// height without actions, a button's with one, the button at the row's top.
#[test]
fn a_heading_s_row_is_as_tall_as_its_tallest_part() {
    let ctx = themed(false);
    let (mut rows, mut button, mut gap) = ([0.0; 2], Rect::NOTHING, 0.0);
    frame_ctx(&ctx, Vec::new(), |ui| {
        gap = ui.spacing().item_spacing.y;
        let top = ui.cursor().top();
        page_header(ui, "Plain", None, |_| {});
        let middle = ui.cursor().top();
        button = page_header(ui, "Runs", None, |ui| crate::controls::secondary_button(ui, "New").rect).inner;
        rows = [middle - top - gap, ui.cursor().top() - middle - gap];
        assert_eq!(button.top(), middle, "the button at the row's top");
    });
    assert!(rows[0] > 0.0 && rows[0] < crate::look::CONTROL_HEIGHT, "{rows:?}");
    assert_eq!(rows[1], button.height(), "{rows:?}");
}

#[test]
fn every_overlay_tone_meets_wcag_aa_in_both_themes() {
    for palette in [LIGHT, DARK] {
        for tone in [Tone::Success, Tone::Warning, Tone::Danger, Tone::Info, Tone::Muted] {
            let (fill, ink) = tone.solid(&palette);
            let ratio = contrast_ratio(fill, ink);
            assert!(ratio >= 4.5, "{tone:?} fill={fill:?} ink={ink:?}: {ratio:.2}");
        }
    }
}

#[test]
fn badges_sit_in_their_corner_and_stay_within_the_picture() {
    let ctx = themed(false);
    let picture = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(180.0, 135.0));
    let mut rects = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING);
    frame_ctx(&ctx, Vec::new(), |ui| {
        rects.0 = overlay_badge(ui, picture, OverlayCorner::TopLeft, "OK", Tone::Success, None);
        rects.1 = overlay_badge(ui, picture, OverlayCorner::TopRight, "Failed", Tone::Danger, None);
        rects.2 = overlay_badge(
            ui,
            picture,
            OverlayCorner::TopRight,
            "A very long status badge label that would overflow a thumbnail",
            Tone::Warning,
            None,
        );
    });
    assert_eq!(rects.0.min, picture.min + Vec2::splat(SPACE_XS));
    assert!((rects.1.max.x - (picture.max.x - SPACE_XS)).abs() < 0.5);
    assert!(rects.2.min.x >= picture.min.x + SPACE_XS - 0.5);
    assert!(rects.2.max.x <= picture.max.x - SPACE_XS + 0.5);
}

/// A badge with an icon makes room for it before the text, at the overlay size, in its tone's
/// solid fill, and stays in its corner.
#[test]
fn an_icon_badge_makes_room_for_its_icon() {
    let picture = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(180.0, 135.0));
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let (mut plain, mut with_icon) = (Rect::NOTHING, Rect::NOTHING);
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            plain = overlay_badge(ui, picture, OverlayCorner::TopRight, "Pro", Tone::Info, None);
            with_icon = overlay_badge(ui, picture, OverlayCorner::TopRight, "Pro", Tone::Info, Some(icon()));
        });
        let palette = theme.palette();
        assert!(fills(&output.shapes).iter().any(|(rect, fill)| *rect == with_icon && *fill == palette.accent_solid));
        assert!(with_icon.width() > plain.width() + OVERLAY_SIZE);
        assert!(with_icon.height() >= OVERLAY_SIZE);
        assert!((with_icon.max.x - (picture.max.x - SPACE_XS)).abs() < 0.5, "in its corner");
    }
}

#[test]
fn overlay_bar_and_caption_bar_paint_backdrop_at_the_foot() {
    let ctx = themed(false);
    let picture = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(180.0, 135.0));
    let (mut bar, mut empty, mut empty_bar, mut caption) = (Rect::NOTHING, picture, picture, Rect::NOTHING);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        bar = paint_overlay_bar(ui.painter(), picture, "cat · dog");
        empty_bar = paint_overlay_bar(ui.painter(), picture, "");
        empty = paint_overlay_caption(ui.painter(), picture, "   ", 15.0);
        caption = paint_overlay_caption(ui.painter(), picture, "A bright afternoon scene", 10.0);
    });
    assert_eq!(bar.height(), OVERLAY_BAR_HEIGHT);
    assert_eq!(bar.max, picture.max);
    assert_eq!((empty, empty_bar), (Rect::NOTHING, Rect::NOTHING), "nothing painted for no text");
    assert_eq!(caption.max, picture.max);
    assert!(caption.min.y >= picture.min.y);
    assert!(fills(&output.shapes).iter().any(|(rect, fill)| *rect == bar && *fill == OVERLAY_BACKDROP));
}

/// The start of `galley`'s text that it shows, before the `…` when it was cut short; a row
/// has a glyph a character, the overflow character last.
fn shown_start(galley: &egui::Galley) -> String {
    let text = galley.job.text.as_str();
    let shown = if galley.elided {
        let glyphs: usize = galley.rows.iter().map(|row| row.glyphs.len()).sum();
        text.chars().take(glyphs.saturating_sub(1)).collect()
    } else {
        text.to_owned()
    };
    shown.strip_suffix('…').unwrap_or(&shown).to_owned()
}

/// However narrow the picture, overlay text cut short ends between graphemes: a letter keeps
/// its combining mark, an emoji sequence is shown whole or not at all.
#[test]
fn overlay_text_cut_short_ends_between_graphemes() {
    use unicode_segmentation::UnicodeSegmentation;
    let ctx = themed(false);
    for text in ["cafe\u{301} cre\u{300}me bru\u{302}le\u{301}e", "go 👩\u{200d}👩\u{200d}👧 and 👍🏽 back"] {
        for width in (20..240).step_by(3) {
            let picture = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(width as f32, 120.0));
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                paint_overlay_bar(ui.painter(), picture, text);
                overlay_badge(ui, picture, OverlayCorner::TopLeft, text, Tone::Info, None);
            });
            let galleys: Vec<_> = crate::testing::shapes(&output.shapes)
                .into_iter()
                .filter_map(|shape| match shape {
                    Shape::Text(shape) => Some(shape.galley.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(galleys.len(), 2, "{text:?} at {width}: a bar and a badge");
            for galley in galleys {
                let kept = shown_start(&galley);
                assert!(text.starts_with(&kept), "{text:?} at {width}: {kept:?}");
                let whole = kept.len() == text.len() || text.grapheme_indices(true).any(|(at, _)| at == kept.len());
                assert!(whole, "{text:?} at {width}: cut inside a grapheme ({kept:?})");
            }
        }
    }
}

#[test]
fn action_bar_pill_handles_clicks_and_theme_fills() {
    let ctx = themed(true);
    let picture = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(180.0, 135.0));
    let run = |clickable: bool, events: Vec<Event>| {
        let mut pill = None;
        let output = frame_ctx(&ctx, events, |ui| {
            let action = OverlayBarAction {
                id: ui.id().with("pill"),
                text: "2 crack 0.46",
                clickable,
                hover_text: Some("switch"),
            };
            pill = overlay_action_bar(ui, picture, "1 scratch 0.51", Some(action));
        });
        (pill.expect("pill shown"), fills(&output.shapes))
    };
    run(true, Vec::new());
    let (resting, painted) = run(true, Vec::new());
    assert!(painted.iter().any(|(_, fill)| *fill == DARK.accent_solid));
    let center = resting.rect.center();
    run(true, vec![Event::PointerMoved(center)]);
    let (_, hovered) = run(true, Vec::new());
    assert!(hovered.iter().any(|(_, fill)| *fill == DARK.accent_hover));
    run(true, vec![pointer(center, true)]);
    let (after, _) = run(true, vec![pointer(center, false)]);
    assert!(after.clicked());
    let (_, quiet) = run(false, Vec::new());
    assert!(quiet.iter().any(|(_, fill)| *fill == DARK.overlay_neutral));
}

#[test]
fn grid_columns_fill_the_row_with_the_look_s_gap() {
    assert_eq!(grid_columns(1344.0, 320.0), (4, 324.0));
    assert_eq!(grid_columns(800.0, 320.0), (2, 392.0));
    assert_eq!(grid_columns(200.0, 320.0), (1, 200.0));
    let ctx = themed(false);
    let mut rects = Vec::new();
    frame_ctx(&ctx, Vec::new(), |ui| {
        card_grid(ui, &[1, 2, 3], vec2(320.0, 100.0), |_, rect, _| rects.push(rect));
    });
    assert_eq!(rects.len(), 3);
    assert!((rects[1].left() - rects[0].right() - SPACE_L).abs() < 0.5);
    assert!(rects.iter().all(|rect| rect.height() == 100.0));
}

#[test]
fn more_below_is_what_the_scroll_area_does_not_show() {
    assert_eq!(surface::hidden_below(600.0, 0.0, 440.0), 160.0);
    assert_eq!(surface::hidden_below(600.0, 160.0, 440.0), 0.0, "scrolled to the end");
    assert_eq!(surface::hidden_below(300.0, 0.0, 440.0), 0.0, "all of it shown");
}

/// A progress track fills its fraction in the accent, in the success colour once complete,
/// over the muted fill, the look's height.
#[test]
fn a_progress_track_is_the_look_s_height_and_colours() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let mut track = Rect::NOTHING;
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            ui.set_width(200.0);
            track = progress_track(ui, 0.5, false).rect;
            progress_track(ui, 2.0, true);
        });
        assert_eq!(track.height(), PROGRESS_HEIGHT);
        let painted = fills(&output.shapes);
        assert!(painted.iter().any(|(rect, fill)| *fill == palette.accent && (rect.width() - 100.0).abs() < 0.5));
        assert!(painted.iter().any(|(rect, fill)| *fill == palette.success && (rect.width() - 200.0).abs() < 0.5));
        assert!(painted.iter().any(|(_, fill)| *fill == palette.muted));
    }
}

/// A board shows its columns side by side, an empty one saying so.
#[test]
fn a_board_shows_its_columns() {
    let ctx = themed(false);
    let columns = vec![
        Column { title: "To do".to_string(), items: vec![1u32, 2], empty: "Nothing".to_string() },
        Column { title: "Done".to_string(), items: Vec::new(), empty: "Nothing yet".to_string() },
    ];
    let mut cards = 0;
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        let dropped = kanban(ui, "board", &columns, |ui, item| {
            cards += 1;
            kanban_card(ui, item, true, |ui| {
                ui.label(item.to_string());
            });
        });
        assert!(dropped.is_none());
    });
    assert_eq!(cards, 2);
    let said = |wanted: &str| {
        output.shapes.iter().any(|shape| matches!(&shape.shape, Shape::Text(text) if text.galley.job.text == wanted))
    };
    assert!(said("Nothing yet") && said("To do"));
}

/// A board keeps to the room it is given in every theme: its columns' borders and lower
/// corners whole, a card dragged over a column (its border then the pressed accent line)
/// included.
#[test]
fn a_board_keeps_to_its_room_in_every_theme() {
    let room = Rect::from_min_size(pos2(20.0, 30.0), vec2(900.0, 400.0));
    let columns = vec![
        Column { title: "To do".to_string(), items: vec![1u32, 2], empty: String::new() },
        Column { title: "Doing".to_string(), items: vec![3], empty: String::new() },
        Column { title: "Done".to_string(), items: Vec::new(), empty: "Nothing yet".to_string() },
    ];
    for theme in crate::look::Theme::ALL {
        for dragging in [false, true] {
            let ctx = crate::testing::in_theme(theme);
            let draw = |events| {
                if dragging {
                    egui::DragAndDrop::set_payload(&ctx, 9u32);
                }
                frame_ctx(&ctx, events, |ui| {
                    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
                    kanban(&mut inside, "board", &columns, |ui, item| {
                        kanban_card(ui, item, true, |ui| {
                            ui.label(item.to_string());
                        });
                    });
                })
            };
            // The second frame hit-tests the first's columns.
            draw(vec![Event::PointerMoved(room.center())]);
            let output = draw(Vec::new());
            let painted = crate::testing::shapes(&output.shapes);
            let palette = theme.palette();
            let lit = painted.iter().any(
                |shape| matches!(shape, Shape::Rect(rect) if rect.stroke == palette.press_line(palette.accent_ink)),
            );
            assert_eq!(lit, dragging, "{theme:?}: the column under a dragged card is outlined");
            for shape in painted {
                let bounds = shape.visual_bounding_rect();
                assert!(
                    !bounds.is_positive() || room.expand(0.01).contains_rect(bounds),
                    "{theme:?} (dragging: {dragging}): {bounds:?} leaves the board's room {room:?}"
                );
            }
        }
    }
}

/// A card let go over a board's column is dropped there while the board is enabled; disabled,
/// the board takes no drop and its columns are not lit under the card.
#[test]
fn a_disabled_board_takes_no_drop() {
    use std::cell::Cell;
    let columns = vec![
        Column { title: "To do".to_string(), items: vec![1u32], empty: String::new() },
        Column { title: "Done".to_string(), items: Vec::new(), empty: "Nothing yet".to_string() },
    ];
    for on in [true, false] {
        let ctx = themed(false);
        let palette = crate::look::Palette::of_ctx(&ctx);
        let (room, dropped) = (Cell::new(Rect::NOTHING), Cell::new(None));
        let draw = |events| {
            frame_ctx(&ctx, events, |ui| {
                crate::layout::enabled(ui, on, |ui| {
                    room.set(ui.max_rect());
                    let now = kanban(ui, "board", &columns, |ui, item| {
                        kanban_card(ui, item, true, |ui| {
                            ui.label(item.to_string());
                        });
                    });
                    if let Some(drop) = now {
                        dropped.set(Some((drop.item, drop.column)));
                    }
                });
            })
        };
        draw(Vec::new());
        egui::DragAndDrop::set_payload(&ctx, 9u32);
        let over = pos2(room.get().left() + room.get().width() * 0.75, room.get().top() + 120.0);
        draw(vec![Event::PointerMoved(over)]);
        let output = draw(Vec::new());
        let lit = crate::testing::shapes(&output.shapes)
            .into_iter()
            .any(|shape| matches!(shape, Shape::Rect(rect) if rect.stroke == palette.press_line(palette.accent_ink)));
        draw(vec![pointer(over, false)]);
        assert_eq!(lit, on, "enabled {on}: the column under the card lit");
        assert_eq!(dropped.get(), on.then_some((9, 1)), "enabled {on}");
    }
}

/// A foldable card opens on a click on its title; a choice card answers clicks only while
/// its `Ui` is enabled; an option card is disabled the same way.
#[test]
fn foldable_and_choice_cards_answer_clicks() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let mut shown = false;
        let draw = |ui: &mut egui::Ui, shown: &mut bool, clicked: &mut (bool, bool)| {
            collapsible_card(ui, "card", "Advanced", Some("3 set"), |ui| {
                *shown = true;
                ui.label("inside");
            });
            let choice = choice_card(ui, false, |ui| {
                ui.label("Local");
            });
            let disabled = crate::layout::enabled(ui, false, |ui| option_card(ui, icon(), "Remote", "Over SSH")).inner;
            let unchoosable = crate::layout::enabled(ui, false, |ui| {
                choice_card(ui, false, |ui| {
                    ui.label("Cloud");
                })
            })
            .inner;
            let stat = stat_tile(ui, "mAP", "0.71");
            clicked.0 |= choice.clicked();
            clicked.1 |= disabled.clicked() || unchoosable.clicked();
            (choice.rect, disabled.rect, stat.rect, unchoosable.rect)
        };
        let mut clicked = (false, false);
        let mut rects = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING, Rect::NOTHING);
        frame_ctx(&ctx, Vec::new(), |ui| rects = draw(ui, &mut shown, &mut clicked));
        assert!(!shown, "closed at first");
        let header = egui::pos2(rects.0.center().x, rects.0.top() - 40.0);
        let (choice, disabled, unchoosable) = (rects.0.center(), rects.1.center(), rects.3.center());
        for at in [header, choice, disabled, unchoosable] {
            for event in click(at) {
                frame_ctx(&ctx, vec![event], |ui| {
                    draw(ui, &mut shown, &mut clicked);
                });
            }
        }
        frame_ctx(&ctx, Vec::new(), |ui| {
            draw(ui, &mut shown, &mut clicked);
        });
        assert!(shown, "{dark}: a click on the title opens it");
        assert_eq!(clicked, (true, false), "{dark}");
        assert!(rects.2.width() >= crate::look::STAT_TILE_MIN_WIDTH);
    }
}

/// Two foldable cards with the same salt under different parents keep their own state:
/// opening the first leaves the second closed.
#[test]
fn foldable_cards_with_one_salt_under_two_parents_fold_apart() {
    let ctx = themed(false);
    let draw = |ui: &mut egui::Ui, shown: &mut [bool; 2], tops: &mut [Pos2; 2]| {
        *shown = [false; 2];
        for (at, parent) in ["first", "second"].into_iter().enumerate() {
            ui.push_id(parent, |ui| {
                tops[at] = ui.cursor().min;
                collapsible_card(ui, "card", "Advanced", None, |ui| {
                    shown[at] = true;
                    ui.label("inside");
                });
            });
        }
    };
    let (mut shown, mut tops) = ([false; 2], [Pos2::ZERO; 2]);
    frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut shown, &mut tops));
    assert_eq!(shown, [false, false], "both closed at first");
    let header = tops[0] + vec2(40.0, f32::from(crate::look::CARD_MARGIN.top) + crate::look::NAV_ROW_HEIGHT / 2.0);
    for event in click(header) {
        frame_ctx(&ctx, vec![event], |ui| draw(ui, &mut shown, &mut tops));
    }
    frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut shown, &mut tops));
    assert_eq!(shown, [true, false], "only the clicked card opens");
}

/// A copy block's button puts its text on the clipboard.
#[test]
fn a_copy_block_copies_its_text() {
    let ctx = themed(false);
    let mut button = Rect::NOTHING;
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        copy_block(ui, "Command", "pip install trellis-demo");
        button = ui.min_rect();
    });
    let copy = crate::words().text("trellis-copy");
    let at = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == copy => {
                Some(Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        })
        .expect("the copy button");
    let mut copied = None;
    for event in click(at.center()) {
        let output = frame_ctx(&ctx, vec![event], |ui| {
            copy_block(ui, "Command", "pip install trellis-demo");
        });
        for command in output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                copied = Some(text);
            }
        }
    }
    assert_eq!(copied.as_deref(), Some("pip install trellis-demo"));
    assert!(button.is_positive());
}

/// A splitter starts at its default within its range; a dragged edge says how far it grew.
#[test]
fn splitters_start_in_range_and_edges_report_their_drag() {
    assert_eq!(Splitter::new("side", Side::Left, 260.0, 170.0..=900.0).default_size(), 260.0);
    assert_eq!(Splitter::new("side", Side::Left, 260.0, 170.0..=200.0).default_size(), 200.0);
    assert_eq!(Splitter::new("side", Side::Left, 260.0, 300.0..=200.0).default_size(), 200.0);
    let ctx = themed(false);
    let mut panel = Rect::NOTHING;
    frame_ctx(&ctx, Vec::new(), |ui| {
        panel = Splitter::new("left", Side::Left, 240.0, 100.0..=400.0)
            .show(ui, |ui| ui.allocate_space(ui.available_size()))
            .response
            .rect;
    });
    assert!((panel.width() - 240.0).abs() < 2.0, "{panel:?}");
    let rect = Rect::from_min_size(pos2(100.0, 300.0), vec2(200.0, 200.0));
    let mut grown = 0.0;
    let top = pos2(200.0, rect.top());
    for events in [
        vec![Event::PointerMoved(top)],
        vec![pointer(top, true)],
        vec![Event::PointerMoved(top - vec2(0.0, 30.0))],
        vec![Event::PointerMoved(top - vec2(0.0, 50.0))],
        vec![pointer(top - vec2(0.0, 50.0), false)],
    ] {
        frame_ctx(&ctx, events, |ui| grown += drag_edge(ui, Id::new("edge"), rect, Side::Top));
    }
    assert!((grown - 50.0).abs() < 0.5, "{grown}");
    let _ = Palette::of_ctx(&ctx);
}

#[test]
fn an_inset_gives_room_from_the_look_and_paints_nothing() {
    use crate::look::{COMPACT_MARGIN, STRIP_MARGIN};
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        let mut inner = Rect::NOTHING;
        let mut outer = Rect::NOTHING;
        let output = frame_ctx(&ctx, Vec::new(), |ui| {
            let shown = inset(COMPACT_MARGIN).show(ui, |ui| {
                inner = ui.allocate_exact_size(vec2(40.0, 10.0), egui::Sense::hover()).0;
            });
            outer = shown.response.rect;
        });
        assert_eq!(inner.left() - outer.left(), f32::from(COMPACT_MARGIN.left), "dark {dark}");
        assert_eq!(inner.top() - outer.top(), f32::from(COMPACT_MARGIN.top), "dark {dark}");
        assert!(fills(&output.shapes).iter().all(|(_, fill)| *fill == Color32::TRANSPARENT), "dark {dark}");
    }
    let frame = inset(STRIP_MARGIN);
    assert_eq!(frame.inner_margin, STRIP_MARGIN);
    assert_eq!(frame.fill, Color32::TRANSPARENT);
    assert_eq!(frame.stroke, egui::Stroke::NONE);
}

#[test]
fn an_outlined_frame_has_the_look_s_line_in_every_theme() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        let mut frame = None;
        frame_ctx(&ctx, Vec::new(), |ui| {
            frame = Some(outlined_frame(ui, crate::look::Fill::Surface, crate::look::Edge::Divider));
        });
        let palette = Palette::of_ctx(&ctx);
        let frame = frame.expect("the frame was made");
        assert_eq!(frame.stroke, palette.line(palette.border), "{theme:?}");
        assert_eq!(frame.fill, palette.surface, "{theme:?}");
    }
}

/// One frame of a collapsing section, `enabled` or not: its header's rect, whether its body
/// was shown, and what was painted.
fn collapsing_frame(ctx: &Context, enabled: bool, events: Vec<Event>) -> (Rect, bool, egui::FullOutput) {
    let (mut header, mut opened) = (Rect::NOTHING, false);
    let output = crate::testing::frame_ctx(ctx, events, |ui| {
        let shown = crate::layout::enabled(ui, enabled, |ui| {
            collapsing("Extra options").id_salt("extra").show(ui, |ui| ui.label("in"))
        });
        header = shown.inner.header_response.rect;
        opened = shown.inner.body_returned.is_some();
    });
    (header, opened, output)
}

/// A collapsing section marks itself with the look's chevron in both themes and while
/// disabled, never egui's filled triangle; a click on its header opens it.
#[test]
fn a_collapsing_section_shows_the_chevron_and_opens_on_a_click() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            crate::testing::with_icons(&ctx);
            collapsing_frame(&ctx, enabled, Vec::new());
            let (header, opened, output) = collapsing_frame(&ctx, enabled, Vec::new());
            let inside = |shape: &Shape| header.contains_rect(shape.visual_bounding_rect());
            let triangle = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, Shape::Path(path) if path.closed && path.points.len() == 3)
                    && inside(&clipped.shape)
            });
            assert!(!triangle, "dark {dark}, enabled {enabled}: no filled triangle");
            let mark =
                output.shapes.iter().any(|clipped| matches!(clipped.shape, Shape::Mesh(_)) && inside(&clipped.shape));
            assert!(mark, "dark {dark}, enabled {enabled}: the chevron is painted");
            assert!(!opened, "folded at first");
            for event in crate::testing::click(header.center()) {
                collapsing_frame(&ctx, enabled, vec![event]);
            }
            let mut opened = false;
            for _ in 0..20 {
                opened = collapsing_frame(&ctx, enabled, Vec::new()).1;
            }
            assert_eq!(opened, enabled, "dark {dark}: a click opens it only while enabled");
        }
    }
}

/// A popup's list is as tall as its rows up to its cap on every frame, whatever it showed the
/// frame before (egui lays the popup's area out in last frame's size): rows that come and
/// go, the area kept between them.
#[test]
fn a_popup_list_is_as_tall_as_its_rows_whatever_it_showed_before() {
    let ctx = themed(false);
    let row = crate::look::ROW_HEIGHT;
    let cap = 5.0 * row;
    for count in [3, 1, 8, 2, 5, 0, 7, 4] {
        let mut shown = Rect::NOTHING;
        frame_ctx(&ctx, Vec::new(), |ui| {
            egui::Area::new(Id::new("popup")).fixed_pos(pos2(10.0, 10.0)).show(ui.ctx(), |ui| {
                popup_scroll(ui, cap, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for _ in 0..count {
                        ui.allocate_exact_size(vec2(100.0, row), egui::Sense::hover());
                    }
                });
                shown = ui.min_rect();
            });
        });
        assert_eq!(shown.height(), (count as f32 * row).min(cap), "{count} rows");
    }
}

/// Every folding title draws the one mark and keeps one gap after it: a collapsing section, a
/// foldable card, a side bar's section header and a navigation group, in every theme.
#[test]
fn every_folding_title_keeps_one_gap_after_its_mark() {
    type Fold = fn(&mut egui::Ui);
    let folds: [(&str, Fold); 4] = [
        ("collapsing", |ui| {
            collapsing("Log").show(ui, |ui| ui.label("inside"));
        }),
        ("collapsible_card", |ui| {
            collapsible_card(ui, "card", "Advanced", None, |ui| {
                ui.label("inside");
            });
        }),
        ("section_header", |ui| {
            crate::nav::section_header(ui, "Outline", None, &mut true, |_| {});
        }),
        ("nav_group", |ui| {
            crate::nav::nav_group(ui, "Project", 3, false);
        }),
    ];
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        crate::testing::with_icons(&ctx);
        for (name, fold) in folds {
            frame_ctx(&ctx, Vec::new(), fold);
            let output = frame_ctx(&ctx, Vec::new(), fold);
            let shapes = crate::testing::shapes(&output.shapes);
            let mark = shapes
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                    _ => None,
                })
                .find(|rect| (rect.width() - crate::look::ICON_SMALL).abs() < 0.5)
                .unwrap_or_else(|| panic!("{name}: the folding mark"));
            let title = shapes
                .iter()
                .find_map(|shape| match shape {
                    Shape::Text(text) if text.pos.x > mark.right() => Some(text.pos.x),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: the title"));
            let gap = title - mark.right();
            assert!((gap - SPACE_XS).abs() < 0.6, "{} {name}: {gap} after the mark", theme.name());
        }
    }
}

/// What a frame of a [`ChoiceCard`] holding a button shows: the card's response and the
/// button's.
fn card_with_button(ui: &mut egui::Ui, selectable: bool) -> (egui::Response, egui::Response) {
    let mut button = None;
    let card = ChoiceCard::new(false).selectable(selectable).show(ui, |ui| {
        ui.label("Remote runner");
        button = Some(crate::controls::Button::new("Connect").show(ui));
    });
    let button = button.expect("the card's contents are drawn");
    (card, button)
}

/// A card that is not selectable is never chosen, by a click or the keyboard, and takes no
/// focus; the button in it works, once a click; the pointer over it is no hand and its border
/// does not strengthen. A selectable one takes the focus first and is chosen with Enter, and
/// a click on its button is the button's alone.
#[test]
fn a_card_not_selectable_is_never_chosen_but_what_it_holds_works() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        for selectable in [false, true] {
            let ctx = crate::testing::in_theme(theme);
            let mut got = (0, 0, None, None);
            let run = |events: Vec<Event>, got: &mut (u32, u32, Option<Id>, Option<Id>)| {
                frame_ctx(&ctx, events, |ui| {
                    let (card, button) = card_with_button(ui, selectable);
                    got.0 += u32::from(card.clicked());
                    got.1 += u32::from(button.clicked());
                    got.2 = Some(card.id);
                    got.3 = Some(button.id);
                })
            };
            let mut rects = (Rect::NOTHING, Rect::NOTHING);
            frame_ctx(&ctx, Vec::new(), |ui| {
                let (card, button) = card_with_button(ui, selectable);
                rects = (card.rect, button.rect);
            });
            let name = format!("{} selectable {selectable}", theme.label());
            // The card's own room, apart from its button.
            let on_card = pos2(rects.0.right() - 10.0, rects.0.top() + 10.0);
            run(vec![Event::PointerMoved(on_card)], &mut got);
            let hovered = run(Vec::new(), &mut got);
            let hand = hovered.platform_output.cursor_icon == egui::CursorIcon::PointingHand;
            assert_eq!(hand, selectable, "{name}: the hand over the card");
            // The card's frame, taller than its button, in the strong border.
            let strong = crate::testing::shapes(&hovered.shapes).into_iter().any(|shape| {
                matches!(shape, Shape::Rect(rect)
                    if rect.rect.height() > 1.5 * crate::look::CONTROL_HEIGHT
                        && rect.stroke == palette.line(palette.border_strong))
            });
            assert_eq!(strong, selectable, "{name}: the border under the pointer");
            for event in click(on_card) {
                run(vec![event], &mut got);
            }
            assert_eq!((got.0, got.1), (u32::from(selectable), 0), "{name}: a click on the card");
            for event in click(rects.1.center()) {
                run(vec![event], &mut got);
            }
            assert_eq!((got.0, got.1), (u32::from(selectable), 1), "{name}: a click on its button, once");
            run(vec![crate::testing::key(egui::Key::Tab)], &mut got);
            run(Vec::new(), &mut got);
            let focused = ctx.memory(|memory| memory.focused());
            let first = if selectable { got.2 } else { got.3 };
            assert_eq!(focused, first, "{name}: the first to take the focus");
            run(vec![crate::testing::key(egui::Key::Enter)], &mut got);
            run(Vec::new(), &mut got);
            let expected = if selectable { (2, 1) } else { (0, 2) };
            assert_eq!((got.0, got.1), expected, "{name}: Enter on what has the focus");
        }
    }
}

/// A disabled `Ui` disables a card and what it holds together, selectable or not.
#[test]
fn a_disabled_ui_disables_a_card_and_its_contents() {
    let ctx = themed(false);
    for selectable in [false, true] {
        let mut rects = (Rect::NOTHING, Rect::NOTHING);
        let mut clicks = 0;
        let run = |events: Vec<Event>, clicks: &mut u32, rects: &mut (Rect, Rect)| {
            frame_ctx(&ctx, events, |ui| {
                let (card, button) = super::enabled(ui, false, |ui| card_with_button(ui, selectable)).inner;
                assert!(!card.enabled() && !button.enabled(), "selectable {selectable}");
                *clicks += u32::from(card.clicked()) + u32::from(button.clicked());
                *rects = (card.rect, button.rect);
            });
        };
        run(Vec::new(), &mut clicks, &mut rects);
        let (card, button) = rects;
        for at in [pos2(card.right() - 10.0, card.top() + 10.0), button.center()] {
            for event in click(at) {
                run(vec![event], &mut clicks, &mut rects);
            }
        }
        assert_eq!(clicks, 0, "selectable {selectable}");
    }
}

/// Under high contrast a card that is not selectable is edged in dashes, a mark that is not
/// colour, its solid edge left out; in the standard and glass themes it is drawn at rest as a
/// selectable one is, nothing faded.
#[test]
fn a_card_not_selectable_is_dashed_under_high_contrast_and_never_faded() {
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let painted = |selectable: bool| {
            let ctx = crate::testing::in_theme(theme);
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                card_with_button(ui, selectable);
            });
            crate::testing::shapes(&output.shapes).into_iter().cloned().collect::<Vec<Shape>>()
        };
        let (fixed, choosable) = (painted(false), painted(true));
        match palette.disabled_style() {
            Some(style) => {
                let dashes = fixed
                    .iter()
                    .filter(|shape| {
                        matches!(shape, Shape::LineSegment { stroke, .. }
                            if stroke.color == style.border && stroke.width == crate::look::DISABLED_EDGE_WIDTH)
                    })
                    .count();
                assert!(dashes > 8, "{}: {dashes} dashes", theme.label());
                // The card's frame, taller than its button.
                let solid = fixed.iter().any(|shape| {
                    matches!(shape, Shape::Rect(rect)
                        if rect.rect.height() > 1.5 * crate::look::CONTROL_HEIGHT
                            && rect.stroke.color != Color32::TRANSPARENT
                            && rect.stroke.width > 0.0)
                });
                assert!(!solid, "{}: no solid edge under the dashes", theme.label());
            }
            None => assert_eq!(format!("{fixed:?}"), format!("{choosable:?}"), "{}", theme.label()),
        }
    }
}
