use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.to_string(), text: text.to_string() }
}

/// The rule and line of each finding in `text` (as `src/a.rs`).
fn found(text: &str) -> Vec<(Rule, usize)> {
    findings(&source("src/a.rs", text)).into_iter().map(|finding| (finding.rule, finding.line)).collect()
}

#[test]
fn numbers_given_to_sizes_are_found_with_their_line() {
    let text = "fn f(ui: &mut Ui) {\n    ui.add_space(6.0);\n    let m = Margin::same(4);\n    \
                frame.inner_margin(Margin::symmetric(8, 2));\n    frame.corner_radius(3);\n    \
                RichText::new(\"x\").size(11.0);\n    FontId::proportional(12.0);\n}\n";
    assert_eq!(
        found(text),
        vec![
            (Rule::Space, 2),
            (Rule::Margin, 3),
            (Rule::Margin, 4),
            (Rule::Radius, 5),
            (Rule::TextSize, 6),
            (Rule::Font, 7)
        ]
    );
}

#[test]
fn look_names_zero_and_sums_of_names_pass() {
    let text = "ui.add_space(SPACE_S);\nui.add_space(0.0);\nui.add_space(SPACE_S + SPACE_XS);\n\
                frame.inner_margin(Margin::ZERO);\nframe.corner_radius(RADIUS);\nMargin::same(0);\n\
                RichText::new(\"x\").size(BODY_SIZE);\nFontId::monospace(CODE_SIZE);\nlet s = rect.size();\n\
                ui.add_space((width - used) / 2.0);\nui.add_space(SPACE_S * 2.0);\nui.add_space(1.0/zoom);\n";
    assert_eq!(found(text), vec![]);
}

#[test]
fn a_number_in_an_expression_or_across_lines_is_found() {
    assert_eq!(found("ui.add_space(SPACE_S + 2.0);"), vec![(Rule::Space, 1)]);
    assert_eq!(found("ui.add_space(\n    SPACE_S + 2.0,\n);"), vec![(Rule::Space, 1)]);
    assert_eq!(found("Margin { left: 4, right: 0, top: 0, bottom: 0 }"), vec![(Rule::Margin, 1)]);
}

#[test]
fn colours_made_or_named_are_found_but_transparent_and_placeholder_are_not() {
    let text = "Color32::from_rgb(1, 2, 3);\nColor32::RED;\nColor32::TRANSPARENT;\nColor32::PLACEHOLDER;\nColor32::from_gray(9);\n\
                Rgba::from_white_alpha(0.5);\nColor32::default();\n";
    assert_eq!(found(text), vec![(Rule::Colour, 1), (Rule::Colour, 2), (Rule::Colour, 5), (Rule::Colour, 6)]);
}

#[test]
fn raw_buttons_and_frames_are_found_but_not_styled_frames_or_other_types_ending_in_their_names() {
    let text = "egui::Button::new(\"x\");\nFrame::new().show(ui, |_| {});\nPointerButton::Primary;\n\
                ImageButton::new(i);\nlet f: egui::Frame = frame;\npanel.frame(egui::Frame::NONE);\n\
                egui::Frame::popup(ui.style());\nmatch b { Button::Close => {} }\negui::Button::selectable(on, \"x\");\n";
    assert_eq!(found(text), vec![(Rule::RawButton, 1), (Rule::RawFrame, 2), (Rule::RawButton, 9)]);
}

#[test]
fn raw_collapsing_headers_are_found_but_not_the_trellis_one_or_the_widget_type() {
    let text = "egui::CollapsingHeader::new(\"a\").show(ui, |_| {});\nlayout::collapsing(\"b\").show(ui, |_| {});\n\
                WidgetType::CollapsingHeader;\n";
    assert_eq!(found(text), vec![(Rule::RawCollapsingHeader, 1)]);
}

#[test]
fn raw_combo_boxes_are_found_but_not_the_trellis_one_or_the_widget_type() {
    let text = "egui::ComboBox::from_id_salt(\"a\");\ncontrols::combo_box(ui, \"b\", \"x\");\n\
                WidgetType::ComboBox;\nComboBox::from_label(\"c\");\n";
    assert_eq!(found(text), vec![(Rule::RawComboBox, 1), (Rule::RawComboBox, 4)]);
}

/// A native selectable in a combo box's list is found, through a chain of sizing calls and
/// across lines; one elsewhere (a list of rows, a toolbar), the trellis entries, and a combo
/// box filled by `choose` are not.
#[test]
fn native_selectables_in_a_combo_box_list_are_found_but_not_elsewhere() {
    let text = "controls::combo_box(ui, \"a\", shown).width(90.0).show_ui(ui, |ui| {\n    \
                ui.selectable_value(&mut x, 1, \"one\");\n    if ui.selectable_label(on, \"two\").clicked() {}\n});\n\
                ui.selectable_value(&mut tool, Tool::Pen, \"pen\");\n\
                combo_box(ui, \"b\", s).show_ui(ui, |ui| { combo_option(ui, &mut x, 2, \"t\"); MenuItem::new(\"m\").show(ui); });\n\
                combo_box(ui, \"c\", s).choose(ui, &mut x, list);\nui.selectable_label(on, \"row\");\n\
                combo_box(\n    ui,\n    \"d\",\n    s,\n)\n.show_ui(ui, |ui| {\n    ui.selectable_value(&mut x, 3, \"three\");\n});\n";
    assert_eq!(found(text), vec![(Rule::RawComboOption, 2), (Rule::RawComboOption, 3), (Rule::RawComboOption, 15)]);
}

#[test]
fn comments_strings_and_test_modules_are_not_read() {
    let text = "// ui.add_space(6.0);\n/* Color32::RED */\nlet s = \"add_space(6.0)\";\nlet r = r#\"Frame::new()\"#;\n\
                let c = '\"'; ui.add_space(SPACE_S);\n#[cfg(test)]\nmod tests {\n    fn t() { ui.add_space(9.0); }\n}\n\
                fn after() { ui.add_space(3.0); }\n";
    assert_eq!(found(text), vec![(Rule::Space, 10)]);
}

#[test]
fn a_cfg_test_item_that_is_no_module_does_not_hide_the_rest() {
    let text = "#[cfg(test)]\nmod testing;\nfn f() { ui.add_space(3.0); }\n";
    assert_eq!(found(text), vec![(Rule::Space, 3)]);
}

#[test]
fn test_files_are_not_read() {
    let text = "ui.add_space(6.0);";
    for path in ["src/tests.rs", "src/a/tests.rs", "src/testing.rs", "tests/b.rs", "src/c/tests/d.rs"] {
        assert_eq!(findings(&source(path, text)), vec![], "{path}");
    }
    assert_eq!(findings(&source("src/contests.rs", text)).len(), 1);
}

#[test]
fn allowances_cover_their_files_or_folders_and_rules_only() {
    let sources = [
        source("src/theme.rs", "Color32::RED; ui.add_space(4.0);"),
        source("src/paint/a.rs", "Frame::new();"),
        source("src/b.rs", "Color32::RED;"),
    ];
    const ALLOWED: &[Allowed] = &[
        Allowed { path: "src/theme.rs", rules: &[Rule::Colour], reason: "a palette" },
        Allowed { path: "src/paint/", rules: &[Rule::RawFrame], reason: "a canvas" },
    ];
    let report = check(&sources, ALLOWED);
    let places: Vec<String> =
        report.findings.iter().map(|finding| format!("{}:{}", finding.path, finding.line)).collect();
    assert_eq!(places, vec!["src/theme.rs:1", "src/b.rs:1"]);
    assert!(report.stale.is_empty());
    assert!(!report.is_clean());
    assert!(report.to_string().contains("src/theme.rs:1: number in add_space"));
}

#[test]
fn allowances_that_cover_nothing_or_give_no_reason_are_reported() {
    let sources = [source("src/theme.rs", "Color32::RED;")];
    const ALLOWED: &[Allowed] = &[
        Allowed { path: "src/theme.rs", rules: &[Rule::Colour], reason: " " },
        Allowed { path: "src/gone.rs", rules: &[Rule::RawFrame], reason: "was a canvas" },
    ];
    let report = check(&sources, ALLOWED);
    assert!(report.findings.is_empty());
    assert_eq!(report.stale.len(), 2);
    let text = report.to_string();
    assert!(text.contains("src/theme.rs gives no reason") && text.contains("src/gone.rs covers nothing"), "{text}");
}

#[test]
fn sources_are_read_with_paths_from_the_root() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources = read(root, &["src/conventions"]).unwrap_or_default();
    let paths: Vec<&str> = sources.iter().map(|source| source.path.as_str()).collect();
    assert_eq!(paths, vec!["src/conventions/mod.rs", "src/conventions/scan.rs", "src/conventions/tests.rs"]);
    assert!(read(root, &["no-such-folder"]).is_err());
}

/// The places in Trellis allowed to break a rule, and why.
const TRELLIS: &[Allowed] = &[
    Allowed {
        path: "crates/trellis-egui/src/look.rs",
        rules: &Rule::ALL,
        reason: "the look itself: where every colour and size is written",
    },
    Allowed {
        path: "crates/trellis-egui/src/look/",
        rules: &[Rule::Colour],
        reason: "the look's own submodules: the chart and annotation colours, written once per theme",
    },
    Allowed {
        path: "crates/trellis-egui/src/",
        rules: &[Rule::RawButton, Rule::RawFrame, Rule::RawComboBox, Rule::RawCollapsingHeader],
        reason: "the components: where egui's Button, Frame, ComboBox and CollapsingHeader are wrapped in the look for \
                 the programs",
    },
    Allowed {
        path: "crates/trellis-markdown/src/render.rs",
        rules: &[Rule::RawFrame],
        reason: "code blocks, tables and quotes framed with the look's MARKDOWN_* margins",
    },
];

#[test]
fn trellis_keeps_its_own_conventions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sources = read(&root, &["crates", "examples"]).unwrap_or_default();
    assert!(sources.iter().any(|source| source.path == "crates/trellis-egui/src/look.rs"), "sources not found");
    let report = check(&sources, TRELLIS);
    assert!(report.is_clean(), "Trellis breaks its look's conventions:\n{report}");
}
