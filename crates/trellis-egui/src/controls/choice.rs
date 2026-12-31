//! Controls that pick a value: a slider, a slider over a few stops, a toggle, a caption that
//! opens the program's own menu, and the suggestion list under text being typed. A list of choices is a combo box
//! ([`super::combo`]).

use crate::look::{
    Density, DisabledStyle, Ink, MENU_MIN_WIDTH, MIX_HOVER, Palette, RADIUS, SLIDER_HEIGHT, SLIDER_TICK, SMALL_SIZE,
    SPACE_S, SPACE_XS, SPACE_XXS, SUGGESTIONS_HEIGHT, SUGGESTIONS_WIDTH, mix,
};
use egui::{ImageSource, Rect, Response, RichText, Sense, Ui};

/// A slider with a small handle and its filled part in the accent's ink. The rail and the
/// handle at rest are [`Palette::border_strong`] (egui paints both from one slot), the handle
/// outlined in the text's line; under the pointer the handle turns to the accent's ink,
/// lighter (dark) or darker (light), and dragged it is the accent's ink. egui sizes the handle
/// from the row's height, so the row is made short here; its number field keeps its own
/// padding. Disabled where the look has a [`DisabledStyle`], the rail and the handle are in
/// its colour and nothing is filled.
pub fn slider(ui: &mut Ui, slider: egui::Slider<'_>) -> Response {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = SLIDER_HEIGHT;
        let visuals = ui.visuals_mut();
        visuals.slider_trailing_fill = true;
        // The filled part, and the handle under the pointer or dragged, in the accent's ink; the
        // rail and the resting handle share egui's inactive fill.
        visuals.selection.bg_fill = palette.accent_ink;
        visuals.widgets.inactive.bg_fill = palette.border_strong;
        visuals.widgets.hovered.bg_fill = mix(palette.accent_ink, palette.shade(), MIX_HOVER);
        visuals.widgets.active.bg_fill = palette.accent_ink;
        if let Some(style) = disabled {
            style.apply(visuals);
            visuals.widgets.inactive.bg_fill = style.border;
        }
        ui.add(slider)
    })
    .inner
}

/// A [`slider`] over a few ordered stops, one for each of `labels` (sizes, levels of detail,
/// a quality from low to high), `index` the one chosen: a tick under the rail where the handle
/// stops at each, and the labels under the ticks, as many as fit apart (the chosen one and the
/// ends first), the chosen one in the text's ink. The handle moves from stop to stop by drag,
/// click and the arrow keys alike; assistive technology hears the chosen label. The slider is
/// egui's slider width ([`egui::Spacing::slider_width`]), as [`slider`]'s.
///
/// `index` is written only when a person moves the handle: past the last stop it is shown at
/// the last; with no labels nothing is drawn to pick from; with one label the handle stays on
/// its stop. Disabled with the `Ui` ([`layout::enabled`](crate::layout::enabled)), it takes no
/// input; where the look has a [`DisabledStyle`] it is drawn in it, the labels italic. Its
/// response: changed when a person moved the handle to another stop.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, quality: &mut usize) {
/// use trellis_egui::controls;
/// controls::stepped_slider(ui, quality, &["Draft", "Normal", "Fine", "Best"]);
/// # }
/// ```
pub fn stepped_slider(ui: &mut Ui, index: &mut usize, labels: &[impl AsRef<str>]) -> Response {
    let Some(last) = labels.len().checked_sub(1) else {
        return ui.allocate_response(egui::Vec2::ZERO, Sense::hover());
    };
    let mut at = (*index).min(last);
    let shown = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let track = slider(ui, egui::Slider::new(&mut at, 0..=last).step_by(1.0).show_value(false));
        let said = labels.get(at).map_or("", |label| label.as_ref());
        ui.ctx().accesskit_node_builder(track.id, |node| node.set_value(said));
        let height = SLIDER_TICK + SPACE_XXS + ui.text_style_height(&egui::TextStyle::Small);
        let (room, _) = ui.allocate_exact_size(egui::vec2(track.rect.width(), height), Sense::hover());
        paint_stops(ui, track.rect, room, labels, at);
        track
    });
    if shown.inner.changed() {
        *index = at;
    }
    shown.inner.union(shown.response)
}

/// Where the handle of a slider over `rect` stops for each of `count` stops: egui keeps the
/// handle's centre its radius (two fifths of the rail's height) inside each end, and puts a
/// single stop in the middle.
fn stop_positions(rect: Rect, count: usize) -> Vec<f32> {
    let travel = rect.x_range().shrink(rect.height() / 2.5);
    match count {
        0 => Vec::new(),
        1 => vec![travel.center()],
        _ => (0..count).map(|stop| egui::lerp(travel, stop as f32 / (count - 1) as f32)).collect(),
    }
}

/// Under a stepped slider's `track`, in `room`: a tick at each stop and the labels that fit
/// apart, `chosen`'s in the text's ink and the others muted, or all in the look's
/// [`DisabledStyle`] where it has one.
fn paint_stops(ui: &Ui, track: Rect, room: Rect, labels: &[impl AsRef<str>], chosen: usize) {
    let palette = Palette::of(ui);
    let disabled = DisabledStyle::of(ui);
    let xs = stop_positions(track, labels.len());
    for (stop, x) in xs.iter().enumerate() {
        let ink = match disabled {
            Some(style) => style.border,
            None if stop == chosen => palette.accent_ink,
            None => palette.border_strong,
        };
        let tick = egui::Rangef::new(room.top(), room.top() + SLIDER_TICK);
        ui.painter().vline(*x, tick, palette.line(ink));
    }
    let font = egui::FontId::proportional(SMALL_SIZE);
    let galleys: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(stop, label)| {
            let format = match disabled {
                Some(style) => style.text_format(font.clone()),
                None => {
                    let colour = if stop == chosen { palette.text } else { palette.text_muted };
                    egui::TextFormat { font_id: font.clone(), color: colour, ..Default::default() }
                }
            };
            ui.painter().layout_job(egui::text::LayoutJob::single_section(label.as_ref().to_owned(), format))
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|galley| galley.size().x).collect();
    let top = room.top() + SLIDER_TICK + SPACE_XXS;
    for (galley, left) in galleys.into_iter().zip(label_lefts(&xs, &widths, room.x_range(), chosen)) {
        if let Some(left) = left {
            ui.painter().galley(egui::pos2(left, top), galley, palette.text);
        }
    }
}

/// The left end of each label of a stepped slider that is shown, `None` for those left out:
/// each centred on its stop at `xs`, `widths` wide, kept within `span`, and shown only when it
/// keeps a gap from those shown already, tried in turn: `chosen`, the two ends, then the rest
/// from the start.
fn label_lefts(xs: &[f32], widths: &[f32], span: egui::Rangef, chosen: usize) -> Vec<Option<f32>> {
    let count = xs.len().min(widths.len());
    let mut lefts = vec![None; count];
    let mut taken: Vec<egui::Rangef> = Vec::new();
    let last = count.saturating_sub(1);
    let order = [chosen, 0, last].into_iter().chain(1..last);
    for stop in order.filter(|stop| *stop < count) {
        if lefts[stop].is_some() {
            continue;
        }
        let width = widths[stop];
        let left = (xs[stop] - width / 2.0).min(span.max - width).max(span.min);
        let placed = egui::Rangef::new(left, left + width);
        let apart = taken.iter().all(|other| placed.min >= other.max + SPACE_S || placed.max + SPACE_S <= other.min);
        if apart {
            lefts[stop] = Some(left);
            taken.push(placed);
        }
    }
    lefts
}

/// A setting switched on or off, labelled `label`, a control's height. Its response: `changed`
/// when switched, and the place to hang a hover explanation (`on_hover_text`) on. Disabled
/// where the look has a [`DisabledStyle`], drawn in it, its box's edge dashed and its label
/// italic.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Checkbox made here at the look's height")]
pub fn toggle(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let disabled = DisabledStyle::of(ui);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = Density::of(ui).control_height();
        let Some(style) = disabled else {
            return ui.add(egui::Checkbox::new(value, label));
        };
        style.apply_edgeless(ui.visuals_mut());
        let response = ui.add(egui::Checkbox::new(value, style.words(label)));
        let (_, mark) = ui.spacing().icon_rectangles(response.rect);
        style.paint_outline(ui.painter(), mark, f32::from(RADIUS));
        response
    })
    .inner
}

/// A small caption saying `current`, the trigger of a menu: hovered it explains itself as
/// "`label`: `current`", and assistive technology hears the same as a combo box. Clicking it
/// does nothing by itself: the program opens what it chooses under it with
/// [`crate::nav::menu_popup`] (a slider, a few fields, a list), as a
/// [`compact`](super::ComboBox::compact) combo box opens a list of choices. Disabled with the
/// `Ui` ([`layout::enabled`](crate::layout::enabled)), it takes no clicks, and where the look
/// has a [`DisabledStyle`] it is drawn in it, italic.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, level: &mut u8) {
/// use trellis_egui::{controls, nav};
/// let trigger = controls::text_menu_button(ui, &format!("Level {level}"), "Detail");
/// nav::menu_popup(&trigger).show(|ui| controls::slider(ui, egui::Slider::new(level, 1..=9)));
/// # }
/// ```
pub fn text_menu_button(ui: &mut Ui, current: &str, label: &str) -> Response {
    let said = format!("{label}: {current}");
    let text = match DisabledStyle::of(ui) {
        Some(style) => style.words(RichText::new(current).small()),
        None => RichText::new(current).small(),
    };
    let response = ui.add(egui::Label::new(text).selectable(false).sense(Sense::click())).on_hover_text(&said);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, response.enabled(), &said));
    response
}

/// One entry of a [`suggestions`] list: its kind's icon and what it puts in.
pub struct Suggestion<'a> {
    /// The kind's icon (a method, a class, a variable).
    pub icon: ImageSource<'a>,
    /// What is shown, and put in when picked.
    pub label: &'a str,
}

/// A bounded list of `items` under `anchor` (the text being completed), `selected` highlighted
/// and kept in view, `detail` (the selected one's) under it. The entry clicked.
pub fn suggestions(
    ui: &mut Ui,
    id: impl Into<egui::Id>,
    anchor: Rect,
    items: Vec<Suggestion<'_>>,
    selected: usize,
    detail: Option<&str>,
) -> Option<usize> {
    let mut clicked = None;
    let width = SUGGESTIONS_WIDTH.min(ui.max_rect().width().max(MENU_MIN_WIDTH));
    let room = SUGGESTIONS_HEIGHT + Density::of(ui).control_height() + 2.0 * SPACE_S;
    let position = egui::pos2(
        anchor.left().min(ui.max_rect().right() - width),
        anchor.bottom().min(ui.max_rect().bottom() - room),
    );
    egui::Area::new(id.into()).order(egui::Order::Foreground).fixed_pos(position).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(width);
            let tint = Ink::Muted;
            crate::layout::popup_scroll(ui, SUGGESTIONS_HEIGHT, |ui| {
                // The rows of a quick pick: lit when selected, not buttons.
                ui.spacing_mut().item_spacing.y = 0.0;
                for (at, item) in items.into_iter().enumerate() {
                    let response =
                        crate::nav::quick_row(ui, Some((item.icon, tint)), item.label, None, None, at == selected);
                    if at == selected {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        clicked = Some(at);
                    }
                }
            });
            if let Some(detail) = detail.filter(|detail| !detail.is_empty()) {
                ui.add_space(SPACE_XS);
                ui.label(RichText::new(detail).small().color(Palette::of(ui).text_muted));
            }
        });
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{click, frame_ctx, icon, themed};

    #[test]
    fn a_toggle_is_a_control_high_and_flips_on_a_click() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let mut value = false;
            let run = |events, value: &mut bool| {
                let mut shown = (Rect::NOTHING, false);
                frame_ctx(&ctx, events, |ui| {
                    ui.scope(|ui| {
                        let changed = toggle(ui, value, "Semantic completion").changed();
                        shown = (ui.min_rect(), changed);
                    });
                });
                shown
            };
            let (rect, _) = run(Vec::new(), &mut value);
            assert!(rect.height() <= crate::look::CONTROL_HEIGHT * 2.0, "{rect:?}");
            let mut changed = false;
            for event in click(egui::pos2(rect.left() + 8.0, rect.center().y)) {
                changed |= run(vec![event], &mut value).1;
            }
            assert!(changed && value);
        }
    }

    #[test]
    fn a_toggle_s_response_is_the_one_hovered_so_an_explanation_hangs_on_it() {
        let ctx = themed(false);
        let mut value = false;
        let mut rect = Rect::NOTHING;
        frame_ctx(&ctx, Vec::new(), |ui| rect = toggle(ui, &mut value, "Semantic completion").rect);
        let over = egui::Event::PointerMoved(rect.center());
        let mut hovered = false;
        for _ in 0..2 {
            frame_ctx(&ctx, vec![over.clone()], |ui| hovered = toggle(ui, &mut value, "Semantic completion").hovered());
        }
        assert!(hovered, "{rect:?}");
    }

    #[test]
    fn a_slider_keeps_the_following_controls_look_and_respects_disabled() {
        let ctx = themed(false);
        frame_ctx(&ctx, Vec::new(), |ui| {
            let before = ui.visuals().clone();
            let mut value = 0.5_f32;
            let response =
                crate::layout::enabled(ui, false, |ui| slider(ui, egui::Slider::new(&mut value, 0.0..=1.0))).inner;
            assert!(!response.enabled());
            assert_eq!(ui.visuals(), &before);
        });
    }

    #[test]
    fn a_slider_s_rail_and_resting_handle_share_the_strong_border_its_fill_the_accent_s_ink() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let palette = theme.palette();
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                let mut value = 0.5_f32;
                slider(ui, egui::Slider::new(&mut value, 0.0..=1.0).show_value(false));
            });
            let shapes = crate::testing::shapes(&output.shapes);
            let handle = shapes.iter().find_map(|shape| match shape {
                egui::Shape::Circle(circle) => Some(circle.fill),
                _ => None,
            });
            assert_eq!(handle, Some(palette.border_strong), "{}: the resting handle", theme.name());
            let fills: Vec<egui::Color32> =
                crate::testing::fills(&output.shapes).into_iter().map(|(_, fill)| fill).collect();
            assert!(fills.contains(&palette.border_strong), "{}: the rail", theme.name());
            assert!(fills.contains(&palette.accent_ink), "{}: the filled part", theme.name());
        }
    }

    /// The stops of a stepped slider: five words.
    const STOPS: [&str; 5] = ["Draft", "Low", "Normal", "Fine", "Best"];

    /// One frame of a stepped slider over `labels` at `index` with `events`, enabled or not:
    /// its response and what was painted.
    fn stepped(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        index: &mut usize,
        labels: &[&str],
        enabled: bool,
    ) -> (Response, egui::FullOutput) {
        let mut response = None;
        let output = frame_ctx(ctx, events, |ui| {
            let before = ui.visuals().clone();
            response = Some(crate::layout::enabled(ui, enabled, |ui| stepped_slider(ui, index, labels)).inner);
            assert_eq!(ui.visuals(), &before, "nothing leaks into the next control");
        });
        (response.expect("drawn"), output)
    }

    /// The centre of the handle painted in `output`, if any.
    fn handle(output: &egui::FullOutput) -> Option<egui::Pos2> {
        crate::testing::shapes(&output.shapes).into_iter().find_map(|shape| match shape {
            egui::Shape::Circle(circle) => Some(circle.center),
            _ => None,
        })
    }

    /// The vertical lines painted in `output`: the ticks, as (x, length, colour).
    fn ticks(output: &egui::FullOutput) -> Vec<(f32, f32, egui::Color32)> {
        crate::testing::shapes(&output.shapes)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::LineSegment { points, stroke } if points[0].x == points[1].x => {
                    Some((points[0].x, (points[1].y - points[0].y).abs(), stroke.color))
                }
                _ => None,
            })
            .collect()
    }

    /// The labels painted in `output`, as (text, rect, italic).
    fn stop_labels(output: &egui::FullOutput) -> Vec<(String, Rect, bool)> {
        crate::testing::shapes(&output.shapes)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_string(),
                    Rect::from_min_size(text.pos, text.galley.size()),
                    text.galley.job.sections.iter().all(|section| section.format.italics),
                )),
                _ => None,
            })
            .collect()
    }

    /// In every theme a tick, the look's length, sits under each stop exactly where the handle
    /// stops, for one stop, two and many, the chosen one in the accent's ink.
    #[test]
    fn a_stepped_slider_s_ticks_sit_where_its_handle_stops() {
        let many: Vec<String> = (1..=9).map(|stop| stop.to_string()).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        for theme in crate::look::Theme::ALL {
            let palette = theme.palette();
            let ctx = crate::testing::in_theme(theme);
            for labels in [&["Only"][..], &["Off", "On"], &STOPS, &many] {
                for stop in 0..labels.len() {
                    let mut index = stop;
                    let (_, output) = stepped(&ctx, Vec::new(), &mut index, labels, true);
                    let centre = handle(&output).expect("the handle");
                    let ticks = ticks(&output);
                    assert_eq!(ticks.len(), labels.len(), "{}: {labels:?}", theme.label());
                    let (x, length, ink) = ticks[stop];
                    let name = format!("{} {labels:?} at {stop}", theme.label());
                    assert!((x - centre.x).abs() < 0.5, "{name}: tick {x} handle {}", centre.x);
                    assert_eq!(length, SLIDER_TICK, "{name}");
                    assert_eq!(ink, palette.accent_ink, "{name}");
                }
            }
        }
    }

    /// A click on a stop, a drag to another and the arrow keys agree on the stop chosen,
    /// changed once a move; at an end an arrow past it changes nothing.
    #[test]
    fn a_stepped_slider_takes_clicks_drags_and_keys_to_the_same_stops() {
        let ctx = themed(false);
        let mut index = 0;
        let (response, output) = stepped(&ctx, Vec::new(), &mut index, &STOPS, true);
        let xs: Vec<f32> = ticks(&output).into_iter().map(|(x, ..)| x).collect();
        let y = handle(&output).expect("the handle").y;
        let mut changes = 0;
        let mut run = |events: Vec<egui::Event>, index: &mut usize| {
            let (response, output) = stepped(&ctx, events, index, &STOPS, true);
            changes += u32::from(response.changed());
            (changes, handle(&output).map(|centre| centre.x))
        };
        for event in click(egui::pos2(xs[3], y)) {
            run(vec![event], &mut index);
        }
        let (count, at) = run(Vec::new(), &mut index);
        assert_eq!((index, count), (3, 1), "a click on the fourth stop");
        assert!((at.expect("the handle") - xs[3]).abs() < 0.5);
        run(vec![crate::testing::pointer(egui::pos2(xs[3], y), true)], &mut index);
        run(vec![egui::Event::PointerMoved(egui::pos2(xs[1] + 3.0, y))], &mut index);
        let (count, _) = run(vec![crate::testing::pointer(egui::pos2(xs[1] + 3.0, y), false)], &mut index);
        assert_eq!((index, count), (1, 2), "dragged near the second stop");
        ctx.memory_mut(|memory| memory.request_focus(response.id));
        run(Vec::new(), &mut index);
        let (count, _) = run(vec![crate::testing::key(egui::Key::ArrowRight)], &mut index);
        assert_eq!((index, count), (2, 3), "→ to the next stop");
        run(vec![crate::testing::key(egui::Key::ArrowLeft)], &mut index);
        let (count, _) = run(vec![crate::testing::key(egui::Key::ArrowLeft)], &mut index);
        assert_eq!((index, count), (0, 5), "← twice to the first");
        let (count, at) = run(vec![crate::testing::key(egui::Key::ArrowLeft)], &mut index);
        assert_eq!((index, count), (0, 5), "← at the first: nothing");
        assert!((at.expect("the handle") - xs[0]).abs() < 0.5, "at the first end");
    }

    /// No labels: nothing to pick from is drawn and `index` is never written; one label: the
    /// handle stays on its stop; an index past the end is shown at the last stop and written
    /// only when a person moves the handle.
    #[test]
    fn a_stepped_slider_with_no_one_or_a_stray_index_never_writes_by_itself() {
        let ctx = themed(false);
        let mut index = 7;
        let (response, output) = stepped(&ctx, Vec::new(), &mut index, &[], true);
        assert!(!response.sense.interactive() && response.rect.area() == 0.0, "{response:?}");
        assert!(handle(&output).is_none());
        for event in click(response.rect.center()) {
            stepped(&ctx, vec![event], &mut index, &[], true);
        }
        assert_eq!(index, 7, "no labels: never written");
        let mut index = 0;
        let (response, _) = stepped(&ctx, Vec::new(), &mut index, &["Only"], true);
        let mut changed = false;
        for x in [response.rect.left() + 2.0, response.rect.right() - 2.0] {
            for event in click(egui::pos2(x, response.rect.top() + SLIDER_HEIGHT / 2.0)) {
                changed |= stepped(&ctx, vec![event], &mut index, &["Only"], true).0.changed();
            }
        }
        assert!(!changed && index == 0, "one label: a fixed stop");
        let mut index = 9;
        let (response, output) = stepped(&ctx, Vec::new(), &mut index, &STOPS, true);
        let xs = ticks(&output);
        assert!((handle(&output).expect("the handle").x - xs[4].0).abs() < 0.5, "shown at the last stop");
        assert_eq!(index, 9, "not written by drawing");
        ctx.memory_mut(|memory| memory.request_focus(response.id));
        stepped(&ctx, Vec::new(), &mut index, &STOPS, true);
        let (response, _) = stepped(&ctx, vec![crate::testing::key(egui::Key::ArrowLeft)], &mut index, &STOPS, true);
        assert!(response.changed() && index == 3, "moved from the last stop: {index}");
    }

    /// Disabled, it takes no click or key and never writes, a stray index included; under high
    /// contrast its ticks are in the disabled colour and its labels italic.
    #[test]
    fn a_disabled_stepped_slider_never_writes_and_takes_the_disabled_look() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            for start in [1, 9] {
                let mut index = start;
                let (response, output) = stepped(&ctx, Vec::new(), &mut index, &STOPS, false);
                assert!(!response.enabled());
                let xs: Vec<f32> = ticks(&output).into_iter().map(|(x, ..)| x).collect();
                for event in click(egui::pos2(xs[3], response.rect.top() + SLIDER_HEIGHT / 2.0)) {
                    stepped(&ctx, vec![event], &mut index, &STOPS, false);
                }
                ctx.memory_mut(|memory| memory.request_focus(response.id));
                stepped(&ctx, vec![crate::testing::key(egui::Key::ArrowRight)], &mut index, &STOPS, false);
                assert_eq!(index, start, "{}: never written", theme.label());
                if let Some(style) = theme.palette().disabled_style() {
                    assert!(ticks(&output).iter().all(|(.., ink)| *ink == style.border), "{}", theme.label());
                    assert!(stop_labels(&output).iter().all(|(.., italic)| *italic), "{}", theme.label());
                }
            }
        }
    }

    /// Assistive technology hears a slider whose value is the chosen label.
    #[test]
    fn a_stepped_slider_says_the_chosen_label() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut harness = egui_kittest::Harness::builder().build_ui_state(
            |ui, index: &mut usize| {
                stepped_slider(ui, index, &STOPS);
            },
            3_usize,
        );
        harness.run();
        let node = harness.get_by_role(Role::Slider);
        assert_eq!(node.accesskit_node().value().as_deref(), Some("Fine"));
        node.focus();
        harness.run();
        harness.key_press(egui::Key::ArrowRight);
        harness.run();
        assert_eq!(*harness.state(), 4);
        assert_eq!(harness.get_by_role(Role::Slider).accesskit_node().value().as_deref(), Some("Best"));
    }

    /// A dense scale on a narrow slider shows only the labels that fit apart, never two
    /// overlapping, the chosen one always and the ends unless the chosen one crowds them; a
    /// short scale on a wide one shows them all. The labels stay within the slider's width.
    #[test]
    fn a_stepped_slider_thins_its_labels_to_what_fits() {
        let dense: Vec<String> = (0..24).map(|stop| format!("{}%", stop * 5)).collect();
        let dense: Vec<&str> = dense.iter().map(String::as_str).collect();
        let ctx = themed(false);
        for (width, labels, chosen) in [(140.0, &dense[..], 11), (140.0, &dense[..], 1), (480.0, &STOPS[..], 2)] {
            let mut index = chosen;
            let mut rect = Rect::NOTHING;
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                ui.spacing_mut().slider_width = width;
                rect = stepped_slider(ui, &mut index, labels).rect;
            });
            let shown = stop_labels(&output);
            let name = format!("{width} {} at {chosen}", labels.len());
            for (at, (_, one, _)) in shown.iter().enumerate() {
                assert!(one.left() >= rect.left() - 0.5 && one.right() <= rect.right() + 0.5, "{name}: {one:?}");
                for (_, other, _) in &shown[at + 1..] {
                    assert!(!one.intersects(*other), "{name}: {one:?} {other:?}");
                }
            }
            let has = |text: &str| shown.iter().any(|(said, ..)| said == text);
            assert!(has(labels[chosen]), "{name}: the chosen label");
            if labels.len() == STOPS.len() {
                assert_eq!(shown.len(), STOPS.len(), "{name}: all fit");
            } else {
                assert!(shown.len() < labels.len(), "{name}: thinned");
                assert!(has(labels[labels.len() - 1]), "{name}: the last end");
                assert_eq!(has(labels[0]), chosen != 1, "{name}: the first end unless crowded");
            }
        }
    }

    /// The trigger is small text a row's height at most, reading on the page in every theme,
    /// enabled or not taking clicks.
    #[test]
    fn a_text_menu_button_is_small_text_that_reads_in_every_theme() {
        for theme in crate::look::Theme::ALL {
            let palette = theme.palette();
            let ctx = crate::testing::in_theme(theme);
            let mut rects = [Rect::NOTHING; 2];
            let output = frame_ctx(&ctx, Vec::new(), |ui| {
                rects[0] = text_menu_button(ui, "Alpha", "Task").rect;
                rects[1] = crate::layout::enabled(ui, false, |ui| text_menu_button(ui, "Beta", "Task")).inner.rect;
            });
            for rect in rects {
                assert!(rect.height() <= crate::look::CONTROL_HEIGHT, "{}: {rect:?}", theme.label());
            }
            let alpha = crate::testing::shapes(&output.shapes)
                .into_iter()
                .find_map(|shape| match shape {
                    egui::Shape::Text(text) if text.galley.text() == "Alpha" => Some(text),
                    _ => None,
                })
                .expect("the caption");
            let format = &alpha.galley.job.sections[0].format;
            assert_eq!(format.font_id.size, crate::look::SMALL_SIZE, "{}", theme.label());
            let ink = if format.color == egui::Color32::PLACEHOLDER { alpha.fallback_color } else { format.color };
            let ratio = crate::look::contrast_ratio(ink, palette.page);
            assert!(ratio >= palette.ink_floor(), "{}: {ratio:.2}", theme.label());
        }
    }

    /// Assistive technology hears the trigger as a combo box saying its label and value; a
    /// click opens what the program put under it with `menu_popup` (here a slider); disabled,
    /// it says so and opens nothing.
    #[test]
    fn a_text_menu_button_is_a_named_combo_box_opening_the_program_s_own_menu() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut harness = egui_kittest::Harness::builder().build_ui_state(
            |ui, state: &mut (u8, bool)| {
                let (level, enabled) = state;
                let label = format!("Level {level}");
                let trigger = crate::layout::enabled(ui, *enabled, |ui| text_menu_button(ui, &label, "Detail")).inner;
                crate::nav::menu_popup(&trigger).show(|ui| slider(ui, egui::Slider::new(level, 1..=9)));
            },
            (3_u8, true),
        );
        harness.run();
        assert!(harness.query_by_role(Role::Slider).is_none(), "closed at first");
        let trigger = harness.get_by_role_and_label(Role::ComboBox, "Detail: Level 3");
        assert!(!trigger.accesskit_node().is_disabled());
        trigger.click();
        harness.run();
        assert!(harness.query_by_role(Role::Slider).is_some(), "the program's slider under it");
        harness.key_press(egui::Key::Escape);
        harness.run();
        harness.state_mut().1 = false;
        harness.run();
        let trigger = harness.get_by_role_and_label(Role::ComboBox, "Detail: Level 3");
        assert!(trigger.accesskit_node().is_disabled());
        trigger.click();
        harness.run();
        assert!(harness.query_by_role(Role::Slider).is_none(), "disabled: nothing opens");
    }

    #[test]
    fn suggestions_report_the_entry_clicked() {
        let ctx = themed(true);
        let anchor = Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(10.0, 16.0));
        let mut clicked = None;
        let mut run = |events| {
            frame_ctx(&ctx, events, |ui| {
                let items =
                    vec![Suggestion { icon: icon(), label: "print" }, Suggestion { icon: icon(), label: "len" }];
                clicked = clicked.or(suggestions(ui, egui::Id::new("s"), anchor, items, 0, Some("builtin")));
            });
        };
        run(Vec::new());
        for event in click(egui::pos2(anchor.left() + 30.0, anchor.bottom() + 20.0)) {
            run(vec![event]);
        }
        assert_eq!(clicked, Some(0));
    }

    /// The list is as tall as its entries up to the look's cap whatever it showed before:
    /// narrowed to one entry and widened again, it is as tall as at first.
    #[test]
    fn suggestions_grow_back_with_their_entries() {
        let ctx = themed(false);
        let anchor = Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(10.0, 16.0));
        let labels = ["print", "len", "range", "open", "input", "sorted", "zip"];
        let shown = |count: usize| {
            frame_ctx(&ctx, Vec::new(), |ui| {
                let items = labels[..count].iter().map(|label| Suggestion { icon: icon(), label }).collect();
                suggestions(ui, egui::Id::new("s"), anchor, items, 0, None);
            });
            ctx.memory(|memory| memory.area_rect(egui::Id::new("s"))).expect("the list")
        };
        let opened = shown(labels.len());
        assert!(shown(1).height() < opened.height(), "one entry: the list shrinks");
        assert_eq!(shown(labels.len()), opened, "the entries back: as tall as at first");
    }

    /// Suggestions are rows a row high, the selected one lit as a quick pick's row, in both
    /// themes: not framed buttons.
    #[test]
    fn suggestions_are_quick_rows_with_the_selected_one_lit() {
        for theme in crate::look::Theme::ALL {
            let dark = theme.dark;
            let ctx = crate::testing::in_theme(theme);
            let anchor = Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(10.0, 16.0));
            let draw = |ui: &mut Ui| {
                let items =
                    vec![Suggestion { icon: icon(), label: "print" }, Suggestion { icon: icon(), label: "len" }];
                suggestions(ui, egui::Id::new("s"), anchor, items, 1, None);
            };
            frame_ctx(&ctx, Vec::new(), draw);
            let output = frame_ctx(&ctx, Vec::new(), draw);
            let palette = if dark { crate::look::DARK } else { crate::look::LIGHT };
            let fills: Vec<Rect> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.fill != egui::Color32::TRANSPARENT => Some(rect.rect),
                    _ => None,
                })
                .collect();
            let lit = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect)
                    if (rect.rect.height() - crate::look::ROW_HEIGHT).abs() < 0.5 && rect.stroke.width == 0.0
                        && rect.fill != palette.accent_solid)
            });
            assert!(lit, "dark {dark}: the selected row lit, a row high: {fills:?}");
            let framed = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect)
                    if rect.stroke.width > 0.0 && (rect.rect.height() - crate::look::CONTROL_HEIGHT).abs() < 0.5)
            });
            assert!(!framed, "dark {dark}: no framed button among the rows");
        }
    }
}
