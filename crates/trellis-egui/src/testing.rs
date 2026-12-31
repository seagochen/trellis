//! What components' tests share, here and in a program's: a context in any theme, a frame
//! with events, the events of a pointer and the keyboard, a stand-in icon, the shapes a frame
//! painted, and a seeded generator for operation sequences. Built for Trellis's own tests
//! and, with the `testing` feature, for other crates' (turn it on in `[dev-dependencies]`
//! only).

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

use crate::look::{Look, Theme};
use crate::random::SplitMix64;

/// A context with the standard look installed, in the dark theme when `dark`.
pub fn themed(dark: bool) -> egui::Context {
    in_theme(Theme { look: Look::STANDARD, dark })
}

/// A context with `theme` installed and chosen.
pub fn in_theme(theme: Theme) -> egui::Context {
    let ctx = egui::Context::default();
    theme.install(&ctx);
    ctx
}

/// The screen every test frame has: 1000 × 700.
pub fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0))
}

/// One frame of `ctx` with `events`, `add` drawing it; its output, textures dropped.
pub fn frame_ctx(ctx: &egui::Context, events: Vec<Event>, add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let input = RawInput { screen_rect: Some(screen()), events, ..Default::default() };
    let mut output = ctx.run_ui(input, add);
    output.textures_delta.clear();
    output
}

/// The primary button pressed (or released) at `pos`.
pub fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

/// A click at `pos`: the pointer moved there, pressed, released; one event a frame.
pub fn click(pos: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(pos), pointer(pos, true), pointer(pos, false)]
}

/// `key` pressed.
pub fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
}

/// A number in `0.0..=1.0` (in 1/1000ths) from `rng`: for tests that try many operation
/// sequences drawn from a fixed seed, the same on every run and platform.
pub fn unit(rng: &mut SplitMix64) -> f32 {
    rng.below(1001) as f32 / 1000.0
}

/// Stands in for the SVG loader a program installs: every icon loads at once as a white
/// square of the size asked, so what a component paints with it can be read from its shapes.
struct WhiteIcons;

impl egui::load::ImageLoader for WhiteIcons {
    fn id(&self) -> &'static str {
        "trellis-test-white-icons"
    }

    fn load(&self, _: &egui::Context, uri: &str, hint: egui::load::SizeHint) -> egui::load::ImageLoadResult {
        if !uri.starts_with("bytes://trellis-icons/") {
            return Err(egui::load::LoadError::NotSupported);
        }
        let side = match hint {
            egui::load::SizeHint::Size { width, .. } => width.max(1) as usize,
            _ => 24,
        };
        let image = egui::ColorImage::new([side, side], vec![egui::Color32::WHITE; side * side]);
        Ok(egui::load::ImagePoll::Ready { image: std::sync::Arc::new(image) })
    }

    fn forget(&self, _: &str) {}

    fn forget_all(&self) {}

    fn byte_size(&self) -> usize {
        0
    }
}

/// Install a stand-in for the SVG loader a program installs in `ctx`: every Trellis icon loads
/// at once as a white square of the size asked, so what a component paints with it can be read
/// from its shapes.
pub fn with_icons(ctx: &egui::Context) {
    ctx.add_image_loader(std::sync::Arc::new(WhiteIcons));
}

/// A 16-point stand-in icon: a texture that is never drawn, for components that take one.
pub fn icon() -> egui::ImageSource<'static> {
    egui::ImageSource::Texture(egui::load::SizedTexture::new(egui::TextureId::default(), egui::Vec2::splat(16.0)))
}

/// Every shape in `shapes`, those nested in a [`egui::Shape::Vec`] included, in the order
/// painted.
pub fn shapes(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::Shape> {
    fn walk<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|inner| walk(inner, out)),
            other => out.push(other),
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        walk(&shape.shape, &mut out);
    }
    out
}

/// Every rect painted with a fill in `shapes`, nested shapes included.
pub fn fills(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, egui::Color32)> {
    self::shapes(shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

/// Every text painted in `shapes`, nested shapes included, in the order painted.
pub fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    self::shapes(shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// How many keyboard focus rings ([`Palette::focus_ring`](crate::look::Palette::focus_ring))
/// a frame in `theme` paints once the response `add` gives has the keyboard: one for every
/// focusable part, the look's ring (placed with
/// [`focus_ring_for`](crate::look::focus_ring_for) or round the part), and no border of egui's
/// in the ring's stroke.
pub fn focus_rings(theme: Theme, mut add: impl FnMut(&mut egui::Ui) -> egui::Response) -> usize {
    let ctx = in_theme(theme);
    let mut id = None;
    frame_ctx(&ctx, Vec::new(), |ui| id = Some(add(ui).id));
    if let Some(id) = id {
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
    frame_ctx(&ctx, Vec::new(), |ui| {
        add(ui);
    });
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        add(ui);
    });
    let ring = crate::look::Palette::of_ctx(&ctx).focus_ring();
    shapes(&output.shapes)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke == ring))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{self, ButtonVariant};
    use crate::{layout, nav, shell, shell::welcome};

    /// A focusable part drawn for the test: its response.
    type Part = fn(&mut egui::Ui) -> egui::Response;

    /// Every focusable part of Trellis drawn on its own, by name.
    const PARTS: &[(&str, Part)] = &[
        ("primary_button", |ui| controls::primary_button(ui, "Save")),
        ("secondary_button", |ui| controls::secondary_button(ui, "Cancel")),
        ("danger_button", |ui| controls::danger_button(ui, "Delete")),
        ("compact_button", |ui| controls::Button::new("Apply").compact().show(ui)),
        ("compact_icon_text_button", |ui| controls::Button::new("Add row").icon(icon()).compact().show(ui)),
        ("icon_text_button", |ui| controls::Button::new("Run").icon(icon()).variant(ButtonVariant::Primary).show(ui)),
        ("icon_button", |ui| controls::Button::icon_only(icon(), "Play").min_size(egui::vec2(28.0, 28.0)).show(ui)),
        ("icon_action", |ui| controls::icon_action(ui, icon(), "Copy")),
        ("counted_action", |ui| controls::IconAction::new(icon(), "Sync").counts("1").show(ui)),
        ("close_action", |ui| controls::close_action(ui, "Close")),
        ("more_action", |ui| controls::more_action(ui, "More")),
        ("refresh", |ui| {
            controls::Button::icon_only(icon(), "Refresh")
                .min_size(egui::Vec2::splat(28.0))
                .show(ui)
                .on_hover_text("Refresh")
        }),
        ("text_link", |ui| controls::text_link(ui, "A link")),
        ("icon_link", |ui| controls::icon_link(ui, icon(), "New file")),
        ("slider", |ui| {
            let mut value = 0.4_f32;
            controls::slider(ui, egui::Slider::new(&mut value, 0.0..=1.0))
        }),
        ("text_field", |ui| {
            let mut text = String::from("x");
            ui.add(controls::text_field(&mut text))
        }),
        ("search_field", |ui| {
            let mut text = String::new();
            ui.add(controls::search_field(&mut text, "Find", 200.0))
        }),
        ("combo_box", |ui| {
            let mut chosen = 0;
            controls::combo_box("c").choose(ui, &mut chosen, [(0, "One"), (1, "Two")])
        }),
        ("choice_card", |ui| {
            layout::choice_card(ui, false, |ui| {
                ui.label("card");
            })
        }),
        ("option_card", |ui| layout::option_card(ui, icon(), "Export", "about")),
        ("collapsing", |ui| layout::collapsing("Log").show(ui, |ui| ui.label("inside")).header_response),
        ("nav_item", |ui| nav::nav_item(ui, icon(), "Images", false)),
        ("nav_group", |ui| nav::nav_group(ui, "Project", 3, true)),
        ("tab", |ui| nav::tab(ui, "Problems", None, false)),
        ("chosen tab", |ui| nav::tab(ui, "Problems", Some(2), true)),
        ("detail_row", |ui| {
            nav::detail_row(ui, (icon(), crate::look::Ink::Muted), "GPU", Some("me@gpu"), false, |_| {})
        }),
        ("activity_item", |ui| nav::activity_item(ui, icon(), "Explorer", None, false)),
        ("activity_item_inked", |ui| {
            nav::activity_item_inked(ui, (icon(), crate::look::Ink::Accent), "Remote: GPU", false)
        }),
        ("status_item", |ui| nav::status_item(ui, None, "main", nav::StatusEmphasis::Plain)),
        ("menu_item", |ui| nav::menu_item(ui, "Open")),
        ("welcome::link", |ui| welcome::link(ui, icon(), "New file", None)),
        ("welcome::recent", |ui| welcome::recent(ui, "trellis", "~/p")),
        ("icon_action_lit", |ui| controls::IconAction::new(icon(), "Wrap").selected(true).show(ui)),
        ("tool_button", |ui| controls::IconAction::new(icon(), "Cut").tooltip().show(ui)),
        ("tree_row", |ui| nav::TreeRow::new(icon(), crate::look::Ink::Text, "src").twistie(false).show(ui, |_, _| {})),
        ("activity_text_item", |ui| nav::activity_text_item(ui, "Ab", "Words", false)),
        ("menu_bar_item", |ui| shell::menu_bar_item(ui, "File")),
        ("command_centre", |ui| shell::command_centre(ui, icon(), "project", 300.0)),
    ];

    #[test]
    fn every_focusable_part_shows_exactly_one_ring_in_every_theme() {
        let mut wrong = Vec::new();
        for theme in Theme::ALL {
            for (name, part) in PARTS {
                let rings = focus_rings(theme, part);
                if rings != 1 {
                    wrong.push(format!("{name} in {}: {rings}", theme.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "not one ring: {wrong:?}");
    }

    /// Who has the keyboard after a frame of [`focus_trace`]'s scene.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Holder {
        /// The button before the part.
        Opener,
        /// The part under test.
        Part,
        /// The button after the part.
        After,
        /// Something else (a part's popup).
        Other,
        /// Nothing.
        Nobody,
    }

    /// What `part` and the keyboard do in `ctx` over a fixed run of frames, one entry a frame:
    /// who has the keyboard, and whether the part was clicked. The scene is a button, the
    /// part, a button; the run gives the part the keyboard from outside, moves it with Tab and
    /// Shift+Tab, clicks the first button (whose click hands the part the keyboard with
    /// `request_focus`, as a command centre hands its field), types and presses Enter, clicks
    /// the part and then empty space.
    fn focus_trace(ctx: &egui::Context, part: Part) -> Vec<(Holder, bool)> {
        let ids = std::cell::Cell::new([egui::Id::NULL; 3]);
        let opener_at = std::cell::Cell::new(Pos2::ZERO);
        let part_at = std::cell::Cell::new(Pos2::ZERO);
        let clicked = std::cell::Cell::new(false);
        let scene = |ui: &mut egui::Ui| {
            let opener = controls::secondary_button(ui, "Open");
            let response = part(ui);
            if opener.clicked() {
                response.request_focus();
            }
            let after = controls::secondary_button(ui, "After");
            ids.set([opener.id, response.id, after.id]);
            opener_at.set(opener.rect.center());
            part_at.set(response.rect.center());
            clicked.set(response.clicked());
        };
        let mut trace = Vec::new();
        let mut run = |events: Vec<Event>| {
            frame_ctx(ctx, events, scene);
            let [opener, part, after] = ids.get();
            let holder = match ctx.memory(|memory| memory.focused()) {
                None => Holder::Nobody,
                Some(id) if id == opener => Holder::Opener,
                Some(id) if id == part => Holder::Part,
                Some(id) if id == after => Holder::After,
                Some(_) => Holder::Other,
            };
            trace.push((holder, clicked.get()));
        };
        run(Vec::new());
        let part_id = ids.get()[1];
        ctx.memory_mut(|memory| memory.request_focus(part_id));
        run(Vec::new());
        run(Vec::new());
        let shift_tab =
            Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT };
        for event in [key(Key::Tab), key(Key::Tab), key(Key::Tab), shift_tab] {
            run(vec![event]);
        }
        for event in click(opener_at.get()) {
            run(vec![event]);
        }
        run(Vec::new());
        run(vec![Event::Text("a".to_owned())]);
        run(vec![key(Key::Enter)]);
        for event in click(part_at.get()) {
            run(vec![event]);
        }
        for event in click(Pos2::new(990.0, 690.0)) {
            run(vec![event]);
        }
        run(Vec::new());
        trace
    }

    /// The look only paints the ring: with it installed, every focusable part in every theme
    /// takes, keeps, passes on and loses the keyboard exactly as without it, whether the
    /// keyboard moves by Tab, by a click, or by `request_focus` in the frame of a click.
    #[test]
    fn the_look_leaves_where_the_keyboard_goes_alone() {
        let mut wrong = Vec::new();
        for theme in Theme::ALL {
            for (name, part) in PARTS {
                let bare = egui::Context::default();
                bare.set_theme(if theme.dark { egui::Theme::Dark } else { egui::Theme::Light });
                let expected = focus_trace(&bare, *part);
                let actual = focus_trace(&in_theme(theme), *part);
                if actual != expected {
                    wrong.push(format!("{name} in {}: {actual:?}, without the look {expected:?}", theme.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "the look moved the keyboard: {wrong:#?}");
    }

    /// A part drawn for the marks test.
    type Marked = fn(&mut egui::Ui);

    /// The parts Trellis draws itself that carry a dashed edge, frame or underline while
    /// disabled under high contrast, by name, with the fewest dashes each draws then.
    const DASHED: &[(&str, usize, Marked)] = &[
        ("status_item", 8, |ui| {
            nav::status_item(ui, Some(icon()), "main", nav::StatusEmphasis::Accent);
        }),
        ("activity_item", 8, |ui| {
            nav::activity_item(ui, icon(), "Explorer", Some(2), true);
        }),
        ("menu_bar_item", 8, |ui| {
            shell::menu_bar_item(ui, "File");
        }),
        ("command_centre", 8, |ui| {
            shell::command_centre(ui, icon(), "project", 300.0);
        }),
        ("editor_tab", 4, |ui| {
            let tab = nav::EditorTab {
                name: "main.rs",
                icon: icon(),
                tint: crate::look::Ink::Accent,
                selected: true,
                pane_chosen: true,
                dirty: true,
                conflict: false,
            };
            nav::editor_tab(ui, &tab);
        }),
        ("overlay pill", 4, |ui| {
            let picture = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 120.0));
            let action =
                layout::OverlayBarAction { id: egui::Id::new("pill"), text: "Use", clickable: true, hover_text: None };
            layout::overlay_action_bar(ui, picture, "Candidate", Some(action));
        }),
        ("kanban", 16, |ui| {
            let column = |title: &str, card: &str| layout::Column {
                title: title.to_string(),
                items: vec![card.to_string()],
                empty: String::new(),
            };
            layout::kanban(ui, "board", &[column("To do", "Label"), column("Done", "Train")], |ui, item| {
                layout::kanban_card(ui, item, true, |ui| {
                    ui.label(item.as_str());
                });
            });
        }),
        ("canvas", 16, |ui| {
            crate::canvas::Canvas::default().show(ui, egui::vec2(40.0, 30.0), crate::canvas::Pan::Primary);
        }),
    ];

    /// The segments `output` painted `DISABLED_EDGE_WIDTH` wide, in `colour` when given.
    fn edge_segments(output: &egui::FullOutput, colour: Option<egui::Color32>) -> usize {
        shapes(&output.shapes)
            .into_iter()
            .filter(|shape| {
                matches!(shape, egui::Shape::LineSegment { stroke, .. }
                    if stroke.width == crate::look::DISABLED_EDGE_WIDTH && colour.is_none_or(|c| stroke.color == c))
            })
            .count()
    }

    /// Disabled with the `Ui`, each of [`DASHED`] (the bars' items, the title bar's parts, an
    /// editor tab, an action pill, a board, a canvas) is edged in the look's disabled colour in
    /// dashes under high contrast, and not while enabled; where the theme fades a disabled
    /// `Ui` it adds no line of its own, egui's fade being the only mark.
    #[test]
    fn disabled_drawn_parts_are_dashed_under_high_contrast_alone() {
        let mut wrong = Vec::new();
        for theme in Theme::ALL {
            let style = theme.palette().disabled_style();
            for (name, least, part) in DASHED {
                let ctx = in_theme(theme);
                with_icons(&ctx);
                let draw = |on: bool| {
                    frame_ctx(&ctx, Vec::new(), |ui| {
                        crate::layout::enabled(ui, on, *part);
                    })
                };
                let (enabled, disabled) = (draw(true), draw(false));
                let (shown, plain) = match style {
                    Some(style) => {
                        let ink = Some(style.border);
                        (edge_segments(&disabled, ink), edge_segments(&enabled, ink) == 0)
                    }
                    None => (
                        edge_segments(&disabled, None),
                        edge_segments(&enabled, None) == edge_segments(&disabled, None),
                    ),
                };
                let dashed = style.is_none() || shown >= *least;
                if !dashed || !plain {
                    wrong.push(format!("{name} in {}: {shown} dashes, enabled plain {plain}", theme.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "disabled marks wrong: {wrong:#?}");
    }

    /// A part drawn for the fade test, whose words are what it says.
    type Faded = fn(&mut egui::Ui);

    /// The parts Trellis draws itself whose words say they are disabled, by name, with the
    /// words each paints.
    const FADED: &[(&str, &str, Faded)] = &[
        ("Button", "Save", |ui| {
            controls::Button::new("Save").show(ui);
        }),
        ("primary Button", "Run", |ui| {
            controls::Button::new("Run").variant(ButtonVariant::Primary).show(ui);
        }),
        ("MenuItem", "Open", |ui| {
            nav::MenuItem::new("Open").show(ui);
        }),
        ("danger MenuItem", "Remove", |ui| {
            nav::MenuItem::new("Remove").danger().show(ui);
        }),
        ("submenu_item", "Open recent", |ui| {
            nav::submenu_item(ui, "Open recent", |_| ());
        }),
        ("option_card", "Export", |ui| {
            layout::option_card(ui, icon(), "Export", "about");
        }),
        ("text_menu_button", "Level 3", |ui| {
            controls::text_menu_button(ui, "Level 3", "Detail");
        }),
        ("text_link", "Details", |ui| {
            controls::text_link(ui, "Details");
        }),
        ("nav_item", "Images", |ui| {
            nav::nav_item(ui, icon(), "Images", false);
        }),
        ("nav_group", "Project (3)", |ui| {
            nav::nav_group(ui, "Project", 3, true);
        }),
        ("section_header", "OUTLINE", |ui| {
            nav::section_header(ui, "Outline", None, &mut false, |_| {});
        }),
        ("TreeRow", "src", |ui| {
            nav::TreeRow::new(icon(), crate::look::Ink::Text, "src").twistie(true).show(ui, |_, _| {});
        }),
        ("quick_row", "Go to line", |ui| {
            nav::quick_row(ui, None, "Go to line", None, Some("Ctrl+G"), false);
        }),
        ("detail_row", "GPU", |ui| {
            nav::detail_row(ui, (icon(), crate::look::Ink::Muted), "GPU", Some("me@gpu"), false, |_| {});
        }),
        ("editor_tab", "main.rs", |ui| {
            let tab = nav::EditorTab {
                name: "main.rs",
                icon: icon(),
                tint: crate::look::Ink::Accent,
                selected: false,
                pane_chosen: true,
                dirty: false,
                conflict: false,
            };
            nav::editor_tab(ui, &tab);
        }),
        ("status_item", "main", |ui| {
            nav::status_item(ui, None, "main", nav::StatusEmphasis::Plain);
        }),
        ("activity_text_item", "Ab", |ui| {
            nav::activity_text_item(ui, "Ab", "Words", false);
        }),
        ("menu_bar_item", "File", |ui| {
            shell::menu_bar_item(ui, "File");
        }),
        ("command_centre", "project", |ui| {
            shell::command_centre(ui, icon(), "project", 300.0);
        }),
        ("collapsible_card", "Advanced", |ui| {
            layout::collapsible_card(ui, "card", "Advanced", None, |_| {});
        }),
        ("overlay pill", "Use", |ui| {
            let picture = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 120.0));
            let action =
                layout::OverlayBarAction { id: egui::Id::new("pill"), text: "Use", clickable: true, hover_text: None };
            layout::overlay_action_bar(ui, picture, "", Some(action));
        }),
    ];

    /// The colour the text saying `words` that `part` paints in `ctx` is drawn in, enabled or
    /// not (its glyphs' own, or the shape's colour for glyphs coloured by it), and whether it
    /// is italic.
    fn text_ink(ctx: &egui::Context, words: &str, enabled: bool, part: Faded) -> (egui::Color32, bool) {
        let output = frame_ctx(ctx, Vec::new(), |ui| {
            crate::layout::enabled(ui, enabled, part);
        });
        shapes(&output.shapes)
            .into_iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(text) if text.galley.text() == words => {
                    let glyph = text.galley.rows.iter().flat_map(|row| &row.visuals.mesh.vertices).next()?.color;
                    let shape = text.override_text_color.unwrap_or(text.fallback_color);
                    let italic = text.galley.job.sections.iter().all(|section| section.format.italics);
                    Some((if glyph == egui::Color32::PLACEHOLDER { shape } else { glyph }, italic))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{words} is painted"))
    }

    /// Disabled with the `Ui`, each of [`FADED`] (buttons, menu entries, cards, a link, the
    /// navigation's rows, an editor tab, the bars' items, the title bar's parts, an action pill)
    /// keeps its ink and is faded by egui's opacity of the disabled `Ui` alone where the theme fades a
    /// disabled `Ui`: never twice. Under high contrast nothing fades: their words are in the
    /// look's disabled colour, whole, and italic.
    #[test]
    fn a_disabled_part_fades_once_or_takes_the_disabled_style() {
        let mut wrong = Vec::new();
        for theme in Theme::ALL {
            let ctx = in_theme(theme);
            let palette = theme.palette();
            let style = palette.disabled_style();
            for (name, words, part) in FADED {
                let (ink, upright) = text_ink(&ctx, words, true, *part);
                let (shown, italic) = text_ink(&ctx, words, false, *part);
                let expected = style.map_or(ink.gamma_multiply(palette.disabled_alpha()), |style| style.text);
                if shown != expected || italic != style.is_some() || upright {
                    wrong.push(format!("{name} in {}: {shown:?} (italic {italic}), enabled {ink:?}", theme.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "drawn disabled wrong: {wrong:#?}");
    }
}
