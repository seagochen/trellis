use super::*;
use crate::look::ROW_HEIGHT;
use crate::testing::{click, frame_ctx, with_icons};
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Pos2, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

const SIZES: [&str; 3] = ["Small", "Medium", "Large"];

/// In a row that wraps, a combo box that does not fit what is left of the line goes whole to
/// the next one; one in a row that does not wrap stays where it is.
#[test]
fn a_combo_box_too_wide_for_the_rest_of_a_wrapped_row_starts_the_next_line() {
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 300.0));
    let mut rows = None;
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let right = ui.max_rect().right();
            let row = ui.horizontal_wrapped(|ui| {
                let first = ui.add_sized([250.0, 20.0], egui::Label::new("search"));
                let fits = combo_box("fits").show_ui(ui, "All", |_| {}).response;
                let wide = combo_box("wide").show_ui(ui, "Production lot: every lot", |_| {}).response;
                (first.rect, fits.rect, wide.rect)
            });
            let unwrapped = ui.horizontal(|ui| {
                ui.add_sized([250.0, 20.0], egui::Label::new("search"));
                combo_box("kept").show_ui(ui, "Production lot: every lot", |_| {}).response.rect
            });
            rows = Some((right, row.inner, unwrapped.inner));
        });
    });
    output.textures_delta.clear();
    let (right, (first, fits, wide), unwrapped) = rows.expect("the rows are drawn in the frame");
    assert!(fits.top() < first.bottom() && fits.right() <= right, "{fits:?} beside the label");
    assert!(wide.top() >= first.bottom(), "{wide:?} on the next line");
    assert!(wide.right() <= right);
    assert!(unwrapped.top() < first.bottom() + 40.0 && unwrapped.left() > 250.0, "{unwrapped:?} kept on its line");
}

/// A combo box marks itself with the chevron of the other choice buttons, in both themes and
/// disabled: never egui's filled triangle.
#[test]
fn a_combo_box_shows_the_chevron_not_egui_s_triangle() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        for enabled in [true, false] {
            let ctx = crate::testing::in_theme(theme);
            with_icons(&ctx);
            let mut shown = Rect::NOTHING;
            let draw = |ui: &mut Ui| {
                crate::layout::enabled(ui, enabled, |ui| combo_box("kind").show_ui(ui, "Medium", |_| {}).response.rect)
                    .inner
            };
            frame_ctx(&ctx, Vec::new(), |ui| shown = draw(ui));
            let output = frame_ctx(&ctx, Vec::new(), |ui| shown = draw(ui));
            let inside = |shape: &Shape| shown.contains_rect(shape.visual_bounding_rect());
            let triangle = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, Shape::Path(path) if path.closed && path.points.len() == 3)
                    && inside(&clipped.shape)
            });
            assert!(!triangle, "dark {dark}, enabled {enabled}: no filled triangle");
            let mark = output.shapes.iter().any(|clipped| {
                let bounds = clipped.shape.visual_bounding_rect();
                !matches!(clipped.shape, Shape::Text(_) | Shape::Rect(_))
                    && inside(&clipped.shape)
                    && bounds.width() <= ICON_SMALL + 1.0
                    && bounds.center().x > shown.center().x
            });
            assert!(mark, "dark {dark}, enabled {enabled}: the chevron at the right end");
        }
    }
}

/// One frame of a combo box over [`SIZES`] filled with [`combo_option`], `chosen` its value;
/// the rects of its button and of each entry while its list is open.
fn option_frame(ctx: &egui::Context, chosen: &mut String, events: Vec<Event>) -> (Rect, Vec<Rect>, egui::FullOutput) {
    let mut button = Rect::NOTHING;
    let mut rows = Vec::new();
    let output = frame_ctx(ctx, events, |ui| {
        let text = chosen.clone();
        let shown = combo_box("size").show_ui(ui, &text, |ui| {
            for size in SIZES {
                rows.push(combo_option(ui, chosen, size.to_string(), size).rect);
            }
        });
        button = shown.response.rect;
    });
    (button, rows, output)
}

/// Open, a combo box's list is made of menu items in both themes: rows the look's height,
/// the chosen one ticked at its left, and none filled with egui's selection colour as a
/// native selectable label would be.
#[test]
fn a_combo_box_lists_its_choices_as_menu_items_with_the_chosen_one_ticked() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        let mut chosen = String::from("Medium");
        let (button, _, _) = option_frame(&ctx, &mut chosen, Vec::new());
        for event in click(button.center()) {
            option_frame(&ctx, &mut chosen, vec![event]);
        }
        option_frame(&ctx, &mut chosen, Vec::new());
        let (_, rows, output) = option_frame(&ctx, &mut chosen, Vec::new());
        assert_eq!(rows.len(), SIZES.len(), "dark {dark}: the list is open");
        for row in &rows {
            assert!((row.height() - ROW_HEIGHT).abs() < 0.5, "dark {dark}: a menu row's height, {row:?}");
        }
        let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
        let selection = ctx.style_of(theme).visuals.selection.bg_fill;
        let native = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect) if rect.fill == selection && rows.iter().any(|row| row.intersects(rect.rect)))
        });
        assert!(!native, "dark {dark}: no native selectable fill");
        let ticked = |row: &Rect| {
            output.shapes.iter().any(|clipped| {
                let bounds = clipped.shape.visual_bounding_rect();
                matches!(clipped.shape, Shape::Mesh(_))
                    && row.contains_rect(bounds)
                    && bounds.center().x < row.left() + crate::look::MENU_TEXT_INSET
            })
        };
        assert!(ticked(&rows[1]), "dark {dark}: the chosen entry is ticked");
        assert!(!ticked(&rows[0]) && !ticked(&rows[2]), "dark {dark}: the others are not");
    }
}

/// [`ComboBox::choose`]: a click on an entry picks it and closes the list, the button's
/// response saying it changed; the keyboard picks one too (focus it, Enter); the chosen entry
/// reads as selected; disabled, the button opens nothing.
#[test]
fn choose_picks_by_click_and_by_keyboard_and_a_disabled_one_opens_nothing() {
    for theme in crate::look::Theme::ALL {
        let dark = theme.dark;
        let mut harness = Harness::builder().build_ui_state(
            |ui, state: &mut (String, bool, bool)| {
                let (chosen, enabled, changed) = state;
                let choices = SIZES.map(|size| (size.to_string(), size));
                let response = crate::layout::enabled(ui, *enabled, |ui| combo_box("size").choose(ui, chosen, choices));
                *changed |= response.inner.changed();
            },
            (String::from("Medium"), true, false),
        );
        crate::look::Look::STANDARD.install(&harness.ctx);
        theme.install(&harness.ctx);
        harness.run();
        harness.get_by_role(Role::ComboBox).click();
        harness.run();
        let medium = harness.get_by_role_and_label(Role::Button, "Medium");
        assert_eq!(medium.accesskit_node().toggled(), Some(Toggled::True), "dark {dark}: the chosen one is selected");
        assert!((medium.rect().height() - ROW_HEIGHT).abs() < 0.5);
        harness.get_by_role_and_label(Role::Button, "Large").click();
        harness.run();
        assert_eq!(harness.state().0, "Large");
        assert!(harness.state().2, "dark {dark}: the button's response changed");
        assert!(harness.query_by_role_and_label(Role::Button, "Small").is_none(), "the list closed");

        harness.get_by_role(Role::ComboBox).click();
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Small").focus();
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(harness.state().0, "Small", "dark {dark}: Enter picks the focused entry");
        assert!(harness.query_by_role_and_label(Role::Button, "Large").is_none(), "the list closed");

        harness.state_mut().1 = false;
        harness.run();
        harness.get_by_role(Role::ComboBox).click();
        harness.run();
        assert!(
            harness.query_by_role_and_label(Role::Button, "Large").is_none(),
            "dark {dark}: disabled opens nothing"
        );
    }
}

/// Picking the entry already chosen closes the list and changes nothing.
#[test]
fn picking_the_chosen_entry_again_changes_nothing() {
    let mut harness = Harness::builder().build_ui_state(
        |ui, state: &mut (String, bool)| {
            let choices = SIZES.map(|size| (size.to_string(), size));
            state.1 |= combo_box("size").choose(ui, &mut state.0, choices).changed();
        },
        (String::from("Medium"), false),
    );
    harness.run();
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Medium").click();
    harness.run();
    assert_eq!(harness.state(), &(String::from("Medium"), false));
    assert!(!egui::Popup::is_any_open(&harness.ctx));
}

/// A harness drawing [`ComboBox::choose`] over `choices` with `setup` applied, its state the
/// chosen value and whether a frame answered changed.
fn chooser(
    choices: Vec<(String, &'static str)>,
    setup: fn(ComboBox) -> ComboBox,
    chosen: &str,
) -> Harness<'static, (String, bool)> {
    let mut harness = Harness::builder().build_ui_state(
        move |ui, state: &mut (String, bool)| {
            state.1 |= setup(combo_box("pick")).choose(ui, &mut state.0, choices.clone()).changed();
        },
        (chosen.to_string(), false),
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    harness
}

/// The button names the chosen value by what it is called, not by the value; with none of
/// the choices chosen it shows the placeholder, and nothing changes until one is picked.
#[test]
fn choose_names_the_chosen_value_or_shows_the_placeholder() {
    let choices = vec![("a".to_string(), "Alpha"), ("b".to_string(), "Beta")];
    let named = chooser(choices.clone(), |combo| combo.placeholder("Pick one"), "b");
    assert_eq!(named.get_by_role(Role::ComboBox).accesskit_node().value().as_deref(), Some("Beta"));
    let mut empty = chooser(choices, |combo| combo.placeholder("Pick one"), "");
    let button = empty.get_by_role(Role::ComboBox);
    assert_eq!(button.accesskit_node().value().as_deref(), Some("Pick one"));
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    empty.run();
    assert!(empty.query_by_role_and_label(Role::Button, "Alpha").is_some(), "the list opens");
    assert!(!empty.state().1, "opening the list changes nothing");
    empty.get_by_role_and_label(Role::Button, "Alpha").click();
    empty.run();
    assert_eq!(empty.state(), &(String::from("a"), true));
}

/// With nothing to choose from the combo box is disabled, says its placeholder and opens
/// nothing, in every theme.
#[test]
fn a_combo_box_with_no_choices_is_disabled() {
    for theme in crate::look::Theme::ALL {
        let mut harness = chooser(Vec::new(), |combo| combo.placeholder("No models"), "");
        theme.install(&harness.ctx);
        harness.run();
        let button = harness.get_by_role(Role::ComboBox);
        assert!(button.accesskit_node().is_disabled(), "{}", theme.label());
        assert_eq!(button.accesskit_node().value().as_deref(), Some("No models"));
        button.click();
        harness.run();
        assert!(!egui::Popup::is_any_open(&harness.ctx), "{}: nothing opens", theme.label());
        assert!(!harness.state().1);
    }
}

/// The list is as wide as its longest entry (with the tick's room), wider than the button
/// naming a short one, and never wider than the look's bound.
#[test]
fn the_list_is_as_wide_as_its_longest_entry() {
    let long = "Instance segmentation with polygons";
    let mut harness = Harness::builder().build_ui_state(
        move |ui, chosen: &mut u8| {
            combo_box("pick").choose(ui, chosen, [(0, "Box"), (1, long)]);
        },
        0_u8,
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    let button = harness.get_by_role(Role::ComboBox);
    let button_width = button.rect().width();
    button.click();
    harness.run();
    let row = harness.get_by_role_and_label(Role::Button, "Box").rect();
    let ink = crate::look::LIGHT.text;
    let text = harness
        .ctx
        .fonts_mut(|fonts| fonts.layout_no_wrap(long.into(), egui::FontId::proportional(crate::look::BODY_SIZE), ink));
    assert!(row.width() > button_width, "{row:?} wider than the button {button_width}");
    assert!(row.width() >= text.size().x, "{row:?} holds the longest entry");
    assert!(row.width() <= crate::look::MENU_MAX_WIDTH + 1.0, "{row:?} within the look's bound");
}

/// From the keyboard: the focused button opens its list with Enter, Escape closes it and
/// changes nothing, and in a dialog Escape closes the list first and the dialog only after.
#[test]
fn the_keyboard_opens_the_list_and_escape_closes_it_before_the_dialog() {
    let mut harness = Harness::builder().with_size(egui::vec2(600.0, 400.0)).build_ui_state(
        |ui, state: &mut (String, bool, bool)| {
            let (chosen, changed, cancelled) = state;
            let shown = crate::dialog::Dialog::new(egui::Id::new("form"), "Settings").show(ui.ctx(), |dialog| {
                dialog.body(|ui| {
                    let choices = SIZES.map(|size| (size.to_string(), size));
                    combo_box("size").choose(ui, chosen, choices).changed()
                })
            });
            *changed |= shown.inner;
            *cancelled |= shown.cancelled;
        },
        (String::from("Medium"), false, false),
    );
    crate::look::Look::STANDARD.install(&harness.ctx);
    harness.run();
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Button, "Large").is_some(), "Enter opens the list");
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Button, "Large").is_none(), "Escape closes the list");
    assert_eq!(harness.state(), &(String::from("Medium"), false, false), "the dialog stays, nothing changed");
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().2, "a second Escape closes the dialog");
}

/// Compact, the combo box is a caption: small text, lower than the plain one, with no frame
/// at rest but under high contrast, and the placeholder naming what it chooses under the
/// pointer.
#[test]
fn a_compact_combo_box_is_a_small_caption_outlined_only_under_high_contrast() {
    let choices = [(0, "Alpha"), (1, "Beta")];
    for theme in crate::look::Theme::ALL {
        let palette = theme.palette();
        let ctx = crate::testing::in_theme(theme);
        let mut rects = (Rect::NOTHING, Rect::NOTHING);
        let draw = |ui: &mut Ui, rects: &mut (Rect, Rect)| {
            let mut chosen = 0;
            rects.0 = combo_box("plain").choose(ui, &mut chosen, choices).rect;
            rects.1 = combo_box("compact").placeholder("Task").compact().choose(ui, &mut chosen, choices).rect;
        };
        frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut rects));
        let output = frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut rects));
        let (plain, compact) = rects;
        assert!(compact.height() < plain.height(), "{}: {compact:?} lower than {plain:?}", theme.label());
        let framed = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect)
                if rect.rect.intersects(compact) && (rect.fill != egui::Color32::TRANSPARENT || rect.stroke.width > 0.0))
        });
        assert_eq!(framed, palette.is_high_contrast(), "{}: framed only under high contrast", theme.label());
        let small = crate::testing::shapes(&output.shapes).into_iter().any(|shape| {
            matches!(shape, Shape::Text(text) if text.galley.text() == "Alpha"
                && text.galley.job.sections[0].format.font_id.size == crate::look::SMALL_SIZE
                && compact.contains(text.pos))
        });
        assert!(small, "{}: the caption is small text", theme.label());
    }
    let mut harness = chooser(vec![("a".to_string(), "Alpha")], |combo| combo.placeholder("Task").compact(), "a");
    harness.get_by_role(Role::ComboBox).hover();
    harness.run();
    harness.run();
    assert!(harness.query_by_label_contains("Task: Alpha").is_some(), "the caption explains itself");
}
