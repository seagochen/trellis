use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.to_string(), text: text.to_string() }
}

/// The rule and line of each finding in `text` (as `src/a.rs`).
fn found(text: &str) -> Vec<(&'static str, usize)> {
    findings(&source("src/a.rs", text), RULES).into_iter().map(|finding| (finding.rule, finding.line)).collect()
}

#[test]
fn numbers_given_to_sizes_are_found_with_their_line() {
    let text = "fn f(ui: &mut Ui) {\n    ui.add_space(6.0);\n    let m = Margin::same(4);\n    \
                frame.inner_margin(Margin::symmetric(8, 2));\n    frame.corner_radius(3);\n    \
                RichText::new(\"x\").size(11.0);\n    FontId::proportional(12.0);\n}\n";
    assert_eq!(
        found(text),
        vec![("space", 2), ("margin", 3), ("margin", 4), ("radius", 5), ("text-size", 6), ("font", 7)]
    );
}

#[test]
fn widths_veils_tints_and_mixes_written_as_numbers_are_found() {
    let text = "Stroke::new(1.0, ink);\nStroke::new(palette.line_width(), ink);\npalette.veil(0x14);\n\
                palette.veil(VEIL_HOVER);\nink.gamma_multiply(0.5);\nink.gamma_multiply(CHART_WASH_OPACITY);\n\
                look::mix(a, b, 0.18);\nmix(a, b, MIX_HOVER);\nremix(a, 0.5);\nStroke::new(CHART_LINE_WIDTH * 2.0, ink);\n";
    assert_eq!(found(text), vec![("line-width", 1), ("alpha", 3), ("alpha", 5), ("mix", 7)]);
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
    assert_eq!(found("ui.add_space(SPACE_S + 2.0);"), vec![("space", 1)]);
    assert_eq!(found("ui.add_space(\n    SPACE_S + 2.0,\n);"), vec![("space", 1)]);
    assert_eq!(found("Margin { left: 4, right: 0, top: 0, bottom: 0 }"), vec![("margin", 1)]);
}

#[test]
fn spacing_set_by_hand_and_a_grid_s_spacing_as_numbers_are_found() {
    let text = "ui.spacing_mut().item_spacing.x = 4.0;\nspacing.item_spacing = Vec2::new(SPACE_S, 2.0);\n\
                ui.spacing_mut().interact_size.y += 6.0;\negui::Grid::new(\"g\").spacing([16.0, 4.0]);\n\
                ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;\nspacing.item_spacing.x *= 0.5;\n\
                let same = item_spacing.x == 4.0;\nlet across = ui.spacing().item_spacing.x;\n\
                ui.spacing_mut().item_spacing.y = 0.0;\negui::Grid::new(\"g\").spacing(GRID_GAP);\n\
                let f = |ui: &mut Ui| ui.spacing_mut().item_spacing.x = 3.0;\n";
    assert_eq!(found(text), vec![("spacing", 1), ("spacing", 2), ("spacing", 3), ("grid-spacing", 4), ("spacing", 11)]);
}

#[test]
fn a_painted_shape_s_radius_as_a_number_is_found_not_its_rectangle_s() {
    let text = "painter.rect_filled(rect.expand(2.0), 3.0, fill);\n\
                painter.rect_filled(rect.expand(2.0), RADIUS, fill);\npainter.circle_filled(at, 2.5, ink);\n\
                painter.circle_filled(at, size / 2.0, ink);\npainter.rect(rect, 0.0, fill, stroke, kind);\n\
                Shape::rect_stroke(rect, 4, stroke, StrokeKind::Inside);\n\
                painter.circle_stroke(pos2(1.0, 2.0), REACH, stroke);\nlet r = response.rect;\n";
    assert_eq!(found(text), vec![("shape-radius", 1), ("shape-radius", 3), ("shape-radius", 6)]);
}

#[test]
fn a_constant_named_as_a_look_token_is_found() {
    let text = "const CODE_SIZE: f32 = 13.0;\npub(crate) const NAV_WIDTH: f32 = 230.0;\n\
                const ABOUT_LOGO_SIZE: f32 = 64.0;\nconst fn ROW_HEIGHT() {}\nlet x = look::ROW_HEIGHT;\n";
    assert_eq!(found(text), vec![("shadow", 1), ("shadow", 2)]);
}

/// The look's names the shadow rule knows are those the look declares, no more and no less.
#[test]
fn the_look_s_names_are_the_look_s_tokens() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut declared = Vec::new();
    let files =
        ["tokens", "palette", "annotate", "chart", "markdown", "shell"].map(|file| format!("src/look/{file}.rs"));
    for file in files {
        let text = std::fs::read_to_string(root.join(file))?;
        declared.extend(text.lines().filter_map(|line| {
            let rest = line.strip_prefix("pub const ")?;
            Some(rest[..rest.find(':')?].trim().to_string())
        }));
    }
    declared.sort();
    declared.dedup();
    let mut names: Vec<String> = LOOK_NAMES.iter().map(|name| name.to_string()).collect();
    names.sort();
    assert_eq!(names, declared, "conventions/names.rs is out of step with the look");
    Ok(())
}

/// A value chosen with an `if` on high contrast alone is found; a branch of behaviour (a
/// statement in an arm, more in the condition, an `else if`, no `else`) is not.
#[test]
fn a_value_chosen_by_high_contrast_is_found_but_a_branch_of_behaviour_is_not() {
    let text = "let w = if palette.is_high_contrast() { 2.0 } else { 1.0 };\n\
                let e = if self.palette().is_high_contrast() { line(a, [b, c]) } else { Stroke::NONE };\n\
                if palette.is_high_contrast() { paint(p); } else { other(p); }\n\
                if palette.is_high_contrast() && on { a } else { b }\n\
                if !palette.is_high_contrast() { a } else { b }\n\
                if palette.is_high_contrast() { a } else if dark { b } else { c }\n\
                if palette.is_high_contrast() { let x = 1; x } else { 0 }\n\
                if palette.is_high_contrast() { draw(); }\n\
                let v = palette.by_contrast(1.0, 2.0);\nif palette.is_dark() { a } else { b }\n";
    assert_eq!(found(text), vec![("high-contrast-value", 1), ("high-contrast-value", 2)]);
}

#[test]
fn named_colours_are_found_but_transparent_and_placeholder_are_not() {
    let text =
        "Color32::RED;\nColor32::TRANSPARENT;\nColor32::PLACEHOLDER;\nColor32::from_gray(9);\nColor32::default();\n";
    assert_eq!(found(text), vec![("colour", 1)]);
}

#[test]
fn comments_strings_and_test_modules_are_not_read() {
    let text = "// ui.add_space(6.0);\n/* Color32::RED */\nlet s = \"add_space(6.0)\";\nlet r = r#\"veil(3)\"#;\n\
                let c = '\"'; ui.add_space(SPACE_S);\n#[cfg(test)]\nmod tests {\n    fn t() { ui.add_space(9.0); }\n}\n\
                fn after() { ui.add_space(3.0); }\n";
    assert_eq!(found(text), vec![("space", 10)]);
}

#[test]
fn a_cfg_test_item_that_is_no_module_does_not_hide_the_rest() {
    let text = "#[cfg(test)]\nmod testing;\nfn f() { ui.add_space(3.0); }\n";
    assert_eq!(found(text), vec![("space", 3)]);
}

#[test]
fn test_files_are_not_read() {
    let text = "ui.add_space(6.0);";
    for path in ["src/tests.rs", "src/a/tests.rs", "src/testing.rs", "tests/b.rs", "src/c/tests/d.rs"] {
        assert_eq!(findings(&source(path, text), RULES), vec![], "{path}");
    }
    assert_eq!(findings(&source("src/contests.rs", text), RULES).len(), 1);
}

/// A comment allows its rule on its own line, or on the next line with code when it stands
/// alone; not another rule, not another line.
#[test]
fn allowance_comments_cover_their_rule_on_their_line_only() {
    let text = "ui.add_space(4.0); // conventions: allow space: a hairline gap\n\
                // conventions: allow line-width: the glyph's own rule\n\
                #[rustfmt::skip]\n\
                let s = Stroke::new(1.3, ink);\n\
                ui.add_space(5.0);\n\
                ink.gamma_multiply(0.5); // conventions: allow space: the wrong rule\n";
    let report = check(&[source("src/a.rs", text)], RULES);
    let places: Vec<(usize, &str)> = report.findings.iter().map(|finding| (finding.line, finding.rule)).collect();
    assert_eq!(places, vec![(5, "space"), (6, "alpha")]);
    assert_eq!(report.stale.len(), 1);
    assert!(report.to_string().contains("src/a.rs:6: allowance for space covers nothing"), "{report}");
}

#[test]
fn allowances_without_a_reason_are_reported_and_doc_comments_and_strings_are_none() {
    let text = "ui.add_space(4.0); // conventions: allow space\n\
                //! // conventions: allow space: an example in a module's documentation\n\
                const A: &str = \"// conventions: allow space: quoted\";\n";
    let report = check(&[source("src/a.rs", text)], RULES);
    assert!(report.findings.is_empty());
    assert_eq!(report.stale.len(), 1);
    assert!(report.to_string().contains("src/a.rs:1: allowance for space gives no reason"), "{report}");
}

/// A rule is a row: a program's table adds one without touching Trellis's, and a rule's owner
/// (where its values are written) is not read for it, by exact path only.
#[test]
fn a_table_takes_new_rules_and_owners_by_exact_path() {
    const PALETTE: &[&str] = &["src/look.rs"];
    let rules: Vec<Rule> = RULES
        .iter()
        .map(|rule| rule.owned_by(PALETTE))
        .chain([Rule::number("expand", &["expand("], "number as an expansion: use a look SPACE_*")])
        .collect();
    let sources = [
        source("src/look.rs", "Color32::RED; rect.expand(2.0);"),
        source("src/look/more.rs", "Color32::RED;"),
        source("src/b.rs", "rect.expand(2.0);"),
    ];
    let report = check(&sources, &rules);
    let places: Vec<String> =
        report.findings.iter().map(|finding| format!("{}:{}", finding.path, finding.rule)).collect();
    assert_eq!(places, vec!["src/look.rs:expand", "src/look/more.rs:colour", "src/b.rs:expand"]);
}

#[test]
fn checking_no_sources_is_a_fault() {
    let report = check(&[], RULES);
    assert!(report.empty && !report.is_clean());
    assert!(report.to_string().contains("no Rust sources were read"));
    assert!(check(&[source("src/a.rs", "fn f() {}")], RULES).is_clean());
}

#[test]
fn sources_are_read_with_paths_from_the_root() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources = read(root, &["src/conventions"])?;
    let paths: Vec<&str> = sources.iter().map(|source| source.path.as_str()).collect();
    let wanted =
        ["src/conventions/mod.rs", "src/conventions/names.rs", "src/conventions/scan.rs", "src/conventions/tests.rs"];
    assert_eq!(paths, wanted);
    assert!(read(root, &["no-such-folder"]).is_err());
    Ok(())
}

/// Where Trellis writes the look's values: the look, the one file each rule does not read.
const LOOK: &[&str] = &[
    "crates/trellis-egui/src/look.rs",
    "crates/trellis-egui/src/look/annotate.rs",
    "crates/trellis-egui/src/look/chart.rs",
    "crates/trellis-egui/src/look/colour.rs",
    "crates/trellis-egui/src/look/contract.rs",
    "crates/trellis-egui/src/look/markdown.rs",
    "crates/trellis-egui/src/look/palette.rs",
    "crates/trellis-egui/src/look/scheme.rs",
    "crates/trellis-egui/src/look/scheme/derive.rs",
    "crates/trellis-egui/src/look/scheme/parse.rs",
    "crates/trellis-egui/src/look/scheme/slots.rs",
    "crates/trellis-egui/src/look/scheme/tests.rs",
    "crates/trellis-egui/src/look/shell.rs",
    "crates/trellis-egui/src/look/style.rs",
    "crates/trellis-egui/src/look/tokens.rs",
];

#[test]
fn trellis_keeps_its_own_conventions() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sources = read(&root, &["crates", "examples"])?;
    assert!(sources.iter().any(|source| source.path == LOOK[0]), "sources not found");
    let rules: Vec<Rule> = RULES.iter().map(|rule| rule.owned_by(LOOK)).collect();
    let report = check(&sources, &rules);
    assert!(report.is_clean(), "Trellis breaks its look's conventions:\n{report}");
    Ok(())
}
