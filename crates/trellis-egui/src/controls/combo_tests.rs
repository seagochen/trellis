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
                let fits = combo_box(ui, "fits", "All").show_ui(ui, |_| {}).response;
                let wide = combo_box(ui, "wide", "Production lot: every lot").show_ui(ui, |_| {}).response;
                (first.rect, fits.rect, wide.rect)
            });
            let unwrapped = ui.horizontal(|ui| {
                ui.add_sized([250.0, 20.0], egui::Label::new("search"));
                combo_box(ui, "kept", "Production lot: every lot").show_ui(ui, |_| {}).response.rect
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
                ui.add_enabled_ui(enabled, |ui| combo_box(ui, "kind", "Medium").show_ui(ui, |_| {}).response.rect).inner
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
        let shown = combo_box(ui, "size", chosen.clone()).show_ui(ui, |ui| {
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
                let response =
                    ui.add_enabled_ui(*enabled, |ui| combo_box(ui, "size", chosen.clone()).choose(ui, chosen, choices));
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
            state.1 |= combo_box(ui, "size", state.0.clone()).choose(ui, &mut state.0, choices).changed();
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
