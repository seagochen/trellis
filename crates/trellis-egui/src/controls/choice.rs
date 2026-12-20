//! Controls that pick a value: a slider, a toggle, a button or a caption that opens a list of
//! choices, a caption that opens the program's own menu, and the suggestion list under text
//! being typed.

use crate::look::{
    BODY_SIZE, CHOICE_ROOM, CONTROL_HEIGHT, ICON_SMALL, Ink, MENU_MAX_HEIGHT, MENU_MAX_WIDTH, MENU_MIN_WIDTH,
    MIX_HOVER, Palette, SLIDER_HEIGHT, SPACE_S, SPACE_XS, SUGGESTIONS_HEIGHT, SUGGESTIONS_WIDTH, mix,
};
use egui::{ImageSource, Rect, Response, RichText, Sense, Ui, Vec2};

use super::button::ButtonVariant;
use crate::icons::Icon;

/// A slider with a small handle and its filled part in the accent's ink. The rail and the
/// handle at rest are [`Palette::border_strong`] (egui paints both from one slot), the handle
/// outlined in the text's line; under the pointer the handle turns to the accent's ink,
/// lighter (dark) or darker (light), and dragged it is the accent's ink. egui sizes the handle
/// from the row's height, so the row is made short here; its number field keeps its own
/// padding.
pub fn slider(ui: &mut Ui, slider: egui::Slider<'_>) -> Response {
    let palette = Palette::of(ui);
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
        ui.add(slider)
    })
    .inner
}

/// A [`slider`] that takes input only while `enabled`.
pub fn slider_enabled(ui: &mut Ui, enabled: bool, slider: egui::Slider<'_>) -> Response {
    ui.add_enabled_ui(enabled, |ui| self::slider(ui, slider)).inner
}

/// A setting switched on or off, labelled `label`, a control's height. Its response: `changed`
/// when switched, and the place to hang a hover explanation (`on_hover_text`) on.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Checkbox made here at the look's height")]
pub fn toggle(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;
        ui.add(egui::Checkbox::new(value, label))
    })
    .inner
}

/// A secondary button showing the chosen `(value, name)` of `choices` (or `placeholder`) with a
/// chevron, opening the list of them; whether the choice changed.
pub fn choice_menu(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut String,
    placeholder: &str,
    choices: &[(String, String)],
) -> bool {
    ui.push_id(id, |ui| {
        let label = choices.iter().find(|(value, _)| value == selected).map_or(placeholder, |(_, name)| name.as_str());
        let button = ui.add_enabled_ui(!choices.is_empty(), |ui| chevron_button(ui, label)).inner;
        selection_popup(ui, &button, selected, choices)
    })
    .inner
}

/// A secondary button saying `label` with a chevron at its right end.
#[expect(clippy::disallowed_methods, reason = "a Trellis control: egui's Button made here and styled from the look")]
fn chevron_button(ui: &mut Ui, label: &str) -> Response {
    let id = ui.id().with("trellis-chevron");
    let atoms = (label, egui::Atom::grow(), egui::Atom::custom(id, Vec2::splat(ICON_SMALL)));
    let mut mark = None;
    let response = super::button::scoped(ui, ButtonVariant::Secondary, |ui| {
        let shown = egui::Button::new(atoms).min_size(Vec2::new(0.0, CONTROL_HEIGHT)).atom_ui(ui);
        mark = shown.rect(id).map(|rect| (rect, ui.style().interact(&shown.response).fg_stroke.color));
        shown.response
    });
    if let Some((rect, ink)) = mark {
        crate::icons::paint_raw(ui.painter(), rect, Icon::ChevronDown, ink);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), label));
    super::button::ring_outside(ui, &response);
    response
}

/// A small caption naming the chosen of `choices` (or `label`), opening the list of them: the
/// metadata under a message composer; whether the choice changed.
pub fn text_choice_menu(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut String,
    label: &str,
    choices: &[(String, String)],
) -> bool {
    ui.push_id(id, |ui| {
        let current = choices.iter().find(|(value, _)| value == selected).map_or(label, |(_, name)| name.as_str());
        let response = text_menu_button(ui, current, label, !choices.is_empty());
        selection_popup(ui, &response, selected, choices)
    })
    .inner
}

/// A small caption saying `current`, the trigger of a menu: hovered it explains itself as
/// "`label`: `current`", and assistive technology hears the same as a combo box. Clicking it
/// does nothing by itself: the program opens what it chooses under it with
/// [`crate::nav::menu_popup`] (a slider, a few fields, a list), as [`text_choice_menu`] opens
/// a list of choices. Takes no clicks unless `enabled`.
///
/// ```no_run
/// # fn draw(ui: &mut egui::Ui, level: &mut u8) {
/// use trellis_egui::{controls, nav};
/// let trigger = controls::text_menu_button(ui, &format!("Level {level}"), "Detail", true);
/// nav::menu_popup(&trigger).show(|ui| controls::slider(ui, egui::Slider::new(level, 1..=9)));
/// # }
/// ```
pub fn text_menu_button(ui: &mut Ui, current: &str, label: &str, enabled: bool) -> Response {
    let said = format!("{label}: {current}");
    let response = ui
        .add_enabled(enabled, egui::Label::new(RichText::new(current).small()).selectable(false).sense(Sense::click()))
        .on_hover_text(&said);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, response.enabled(), &said));
    response
}

/// The list of `choices` opened by `button`: the chosen one checked, as wide as the longest
/// name (within the look's bounds) and scrolling past the look's height. Whether one was
/// picked that differs.
pub fn selection_popup(ui: &Ui, button: &Response, selected: &mut String, choices: &[(String, String)]) -> bool {
    let mut changed = false;
    let width = choices
        .iter()
        .map(|(_, name)| {
            let font = egui::FontId::proportional(BODY_SIZE);
            ui.painter().layout_no_wrap(name.clone(), font, ui.visuals().text_color()).size().x + CHOICE_ROOM
        })
        .fold(MENU_MIN_WIDTH, f32::max)
        .min(MENU_MAX_WIDTH);
    crate::nav::menu_popup(button).width(width).show(|ui| {
        crate::layout::popup_scroll(ui, MENU_MAX_HEIGHT, |ui| {
            ui.set_width(width);
            for (value, name) in choices {
                if crate::nav::MenuItem::new(name).checked(value == selected).show(ui).clicked() {
                    changed |= value != selected;
                    *selected = value.clone();
                }
            }
        });
    });
    changed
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
    id: egui::Id,
    anchor: Rect,
    items: Vec<Suggestion<'_>>,
    selected: usize,
    detail: Option<&str>,
) -> Option<usize> {
    let mut clicked = None;
    let width = SUGGESTIONS_WIDTH.min(ui.max_rect().width().max(MENU_MIN_WIDTH));
    let room = SUGGESTIONS_HEIGHT + CONTROL_HEIGHT + 2.0 * SPACE_S;
    let position = egui::pos2(
        anchor.left().min(ui.max_rect().right() - width),
        anchor.bottom().min(ui.max_rect().bottom() - room),
    );
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(position).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(width);
            let tint = Ink::Muted;
            crate::layout::popup_scroll(ui, SUGGESTIONS_HEIGHT, |ui| {
                // The rows of a quick pick: lit when selected, not buttons.
                ui.spacing_mut().item_spacing.y = 0.0;
                for (at, item) in items.into_iter().enumerate() {
                    let response =
                        crate::nav::quick_row(ui, Some((item.icon, tint)), item.label, "", "", at == selected);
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

    fn choices() -> Vec<(String, String)> {
        vec![("a".into(), "Alpha".into()), ("b".into(), "Beta".into())]
    }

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
            assert!(rect.height() <= CONTROL_HEIGHT * 2.0, "{rect:?}");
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
            let response = slider_enabled(ui, false, egui::Slider::new(&mut value, 0.0..=1.0));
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

    #[test]
    fn a_choice_menu_lists_the_choices_and_takes_one() {
        for theme in crate::look::Theme::ALL {
            let ctx = crate::testing::in_theme(theme);
            let mut selected = String::from("a");
            let run = |events, selected: &mut String| {
                let mut shown = (Rect::NOTHING, false);
                frame_ctx(&ctx, events, |ui| {
                    let changed = choice_menu(ui, "pick", selected, "Choose", &choices());
                    shown = (ui.min_rect(), changed);
                });
                shown
            };
            let (button, _) = run(Vec::new(), &mut selected);
            assert!(button.height() >= CONTROL_HEIGHT - 0.5);
            for event in click(button.center()) {
                run(vec![event], &mut selected);
            }
            assert!(egui::Popup::is_any_open(&ctx));
            // Beta is the second row under the button.
            let beta = egui::pos2(button.left() + 40.0, button.bottom() + crate::look::ROW_HEIGHT * 1.5 + 6.0);
            let mut changed = false;
            for event in click(beta) {
                changed |= run(vec![event], &mut selected).1;
            }
            assert_eq!(selected, "b");
            assert!(changed);
        }
    }

    #[test]
    fn an_empty_choice_menu_is_disabled() {
        let ctx = themed(false);
        let mut selected = String::new();
        frame_ctx(&ctx, Vec::new(), |ui| {
            assert!(!choice_menu(ui, "none", &mut selected, "Nothing", &[]));
            assert!(!text_choice_menu(ui, "none2", &mut selected, "Model", &[]));
        });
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
                rects[0] = text_menu_button(ui, "Alpha", "Task", true).rect;
                rects[1] = text_menu_button(ui, "Beta", "Task", false).rect;
            });
            for rect in rects {
                assert!(rect.height() <= CONTROL_HEIGHT, "{}: {rect:?}", theme.label());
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
                let trigger = text_menu_button(ui, &format!("Level {level}"), "Detail", *enabled);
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
