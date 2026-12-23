use super::*;
use crate::testing::{frame_ctx, themed, with_icons};
use egui::accesskit::Role;
use egui::pos2;
use egui_kittest::kittest::{NodeT, Queryable};

/// The elements an icon may use: shapes and groups, nothing that reaches out or writes text.
const ELEMENTS: [&str; 9] = ["svg", "g", "path", "circle", "ellipse", "rect", "line", "polyline", "polygon"];

/// Every value of `attribute="…"` in `svg`.
fn values<'a>(svg: &'a str, attribute: &str) -> Vec<&'a str> {
    let key = format!(" {attribute}=\"");
    svg.match_indices(&key)
        .filter_map(|(at, _)| {
            let rest = &svg[at + key.len()..];
            rest.find('"').map(|end| &rest[..end])
        })
        .collect()
}

/// What breaks the icon rules in `svg`: a 24 grid, the 1.8 round stroke,
/// white the only colour, nothing external, no text, no emoji.
fn problems(svg: &str) -> Vec<String> {
    let mut found = Vec::new();
    let root = svg.split('>').next().unwrap_or_default();
    for wanted in [
        "<svg xmlns=\"http://www.w3.org/2000/svg\"",
        " viewBox=\"0 0 24 24\"",
        " stroke-width=\"1.8\"",
        " stroke-linecap=\"round\"",
        " stroke-linejoin=\"round\"",
    ] {
        if !root.contains(wanted) {
            found.push(format!("the root lacks {wanted}"));
        }
    }
    if values(svg, "stroke-width").iter().any(|width| *width != "1.8") {
        found.push("a stroke width other than 1.8".into());
    }
    for attribute in ["fill", "stroke", "color", "stop-color", "flood-color"] {
        for value in values(svg, attribute) {
            if !matches!(value, "#FFFFFF" | "none") {
                found.push(format!("{attribute}=\"{value}\": white is the only colour"));
            }
        }
    }
    if svg.matches('#').count() != svg.matches("#FFFFFF").count() {
        found.push("a colour written other than as an attribute's #FFFFFF".into());
    }
    for banned in ["href", "url(", "style", "@import", "rgb(", "hsl(", "<!", "<?"] {
        if svg.contains(banned) {
            found.push(format!("contains {banned}"));
        }
    }
    if svg.replacen("http://www.w3.org/2000/svg", "", 1).contains("://") {
        found.push("an external reference".into());
    }
    if !svg.is_ascii() {
        found.push("a character outside ASCII (an emoji, a letter)".into());
    }
    for tag in svg.split('<').skip(1).filter(|tag| !tag.starts_with('/')) {
        let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if !ELEMENTS.contains(&name.as_str()) {
            found.push(format!("a <{name}> element"));
        }
    }
    found
}

#[test]
fn the_names_and_the_files_match_one_to_one() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("the crate has its icons folder")
        .map(|entry| entry.expect("the icons folder is readable").file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(FILES.len(), Icon::ALL.len());
    for (index, icon) in Icon::ALL.iter().enumerate() {
        assert_eq!(*icon as usize, index, "{icon:?}");
    }
    let mut names: Vec<String> = Icon::ALL.iter().map(|icon| format!("{}.svg", icon.name())).collect();
    names.sort();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "a name twice");
    assert_eq!(files, names);
    for icon in Icon::ALL {
        let name = icon.name();
        assert!(name.split('-').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase())), "{name}");
        assert!(matches!(icon.source(), ImageSource::Bytes { ref uri, .. } if uri.ends_with(&format!("/{name}.svg"))));
    }
}

#[test]
fn every_icon_keeps_the_rules() {
    for icon in Icon::ALL {
        let svg = std::str::from_utf8(icon.svg()).expect("every icon is UTF-8 SVG");
        assert_eq!(problems(svg), Vec::<String>::new(), "{}", icon.name());
    }
}

#[test]
fn sync_keeps_its_key_and_stays_distinct_from_other_toolbar_actions() {
    assert_eq!(Icon::Sync.name(), "sync");
    let svg = std::str::from_utf8(Icon::Sync.svg()).expect("sync.svg is UTF-8");
    for path in values(svg, "d") {
        assert!(!path.contains(['a', 'A']), "a circular sync arrow looks like refresh: {path}");
    }
    for other in [Icon::Refresh, Icon::Transfer, Icon::Pull, Icon::Push] {
        assert_ne!(Icon::Sync.svg(), other.svg(), "{other:?}");
    }
}

#[test]
fn the_rules_catch_what_they_forbid() {
    let good = std::str::from_utf8(Icon::Close.svg()).expect("every icon is UTF-8 SVG");
    assert!(problems(good).is_empty());
    for (bad, why) in [
        (good.replace("0 0 24 24", "0 0 16 16"), "grid"),
        (good.replace("stroke-width=\"1.8\"", "stroke-width=\"2\""), "stroke"),
        (good.replace("#FFFFFF", "#2563EB"), "colour"),
        (good.replace("<path", "<text>A</text><path"), "text"),
        (good.replace("<path", "<image href=\"https://example.com/a.png\"/><path"), "external"),
        (good.replace("<path", "<!-- ✓ --><path"), "emoji"),
        (good.replace("/>", " style=\"fill:red\"/>"), "style"),
    ] {
        assert!(!problems(&bad).is_empty(), "{why}");
    }
}

/// Where `paint` says it painted the search icon in `rect`, in the accent's ink.
fn painted_at(ctx: &egui::Context, rect: Rect) -> Rect {
    let mut at = Rect::NOTHING;
    frame_ctx(ctx, Vec::new(), |ui| at = paint(ui.painter(), rect, Icon::Search, crate::look::Ink::Accent));
    at
}

/// The shapes `ctx` paints for `icon` in `rect` in the accent's ink.
fn painted(ctx: &egui::Context, rect: Rect) -> Vec<(Rect, Color32)> {
    let output = frame_ctx(ctx, Vec::new(), |ui| {
        paint(ui.painter(), rect, Icon::Search, crate::look::Ink::Accent);
    });
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) => Some((clipped.shape.visual_bounding_rect(), mesh.vertices[0].color)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_large_icon_has_its_lighter_copy_down_and_right_a_small_one_none() {
    for theme in crate::look::Theme::ALL {
        let ctx = crate::testing::in_theme(theme);
        with_icons(&ctx);
        let small = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(crate::look::ICON_SIZE));
        let accent = theme.palette().accent_ink;
        let shapes = painted(&ctx, small);
        assert_eq!(shapes.len(), 1, "{shapes:?}");
        assert_eq!(shapes[0], (small, accent));
        let large = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(40.0));
        let shapes = painted(&ctx, large);
        assert_eq!(shapes.len(), 2, "{shapes:?}");
        let (depth, ink) = shapes[0];
        assert_eq!(ink, icon_depth(accent));
        assert_eq!(depth, large.translate(Vec2::splat(2.0)));
        assert_eq!(shapes[1], (large, accent));
    }
}

#[test]
fn nothing_is_painted_before_the_icon_loads() {
    let ctx = themed(false);
    let rect = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(40.0));
    assert!(painted(&ctx, rect).is_empty());
    assert_eq!(painted_at(&ctx, rect), Rect::NOTHING);
}

/// `paint` gives back where it painted: its rect rounded to physical pixels.
#[test]
fn an_icon_painted_says_where() {
    let ctx = themed(false);
    with_icons(&ctx);
    let rect = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(crate::look::ICON_SIZE));
    assert_eq!(painted_at(&ctx, rect), rect);
    let off_grid = Rect::from_min_size(pos2(10.3, 10.6), Vec2::splat(crate::look::ICON_SIZE));
    assert_eq!(painted_at(&ctx, off_grid), off_grid.round_to_pixels(ctx.pixels_per_point()));
}

#[test]
fn an_image_is_hidden_from_screen_readers_unless_labelled() {
    let harness = egui_kittest::Harness::new_ui(|ui| {
        crate::look::Look::STANDARD.install(ui.ctx());
        ui.add(image(Icon::Folder, crate::look::ICON_LARGE, crate::look::Ink::Text));
        ui.add(image(Icon::Lock, crate::look::ICON_SIZE, crate::look::Ink::Text).label("Pro"));
    });
    let images: Vec<_> = harness.query_all_by_role(Role::Image).collect();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].accesskit_node().label().as_deref(), Some("Pro"));
}

#[test]
fn every_icon_control_has_a_name_and_its_icon_none() {
    use crate::controls::{Button, ButtonVariant, IconAction, close_action, dismiss_button, icon_action, more_action};
    let harness = egui_kittest::Harness::new_ui(|ui| {
        crate::look::Look::STANDARD.install(ui.ctx());
        icon_action(ui, Icon::Undo, "Undo");
        crate::layout::enabled(ui, false, |ui| IconAction::new(Icon::Brush, "Brush").tooltip().show(ui));
        let sync = IconAction::new(Icon::Sync, "Sync").counts("3↓ 1↑").show(ui);
        assert!((sync.rect.width() - crate::controls::counted_action_width(ui, "3↓ 1↑")).abs() < 1.0);
        close_action(ui, "Close");
        more_action(ui, "More");
        dismiss_button(ui, "Dismiss");
        Button::icon_only(Icon::Settings, "Settings").min_size(Vec2::splat(28.0)).show(ui);
        Button::new("New").icon(Icon::Add).variant(ButtonVariant::Primary).show(ui);
        Button::new("Run").icon(Icon::RunCell).compact().show(ui);
        Button::icon_only(Icon::Refresh, "Refresh").min_size(egui::Vec2::splat(28.0)).show(ui).on_hover_text("Refresh");
        crate::nav::nav_item(ui, Icon::Dashboard, "Overview", true);
    });
    let buttons: Vec<String> =
        harness.query_all_by_role(Role::Button).map(|node| node.accesskit_node().label().unwrap_or_default()).collect();
    assert_eq!(buttons.len(), 11, "{buttons:?}");
    assert!(buttons.iter().any(|label| label == "Sync 3↓ 1↑"));
    assert!(buttons.iter().all(|label| !label.trim().is_empty()), "{buttons:?}");
    assert_eq!(harness.query_all_by_role(Role::Image).count(), 0, "an icon inside a control is hidden");
}
