//! B9 variant families: one concept, one entry. An optional part is an `Option`, a setter of a
//! builder or a closure, never a twin function told apart by a suffix.

use std::fs;

use crate::allow_key;
use crate::common::{self, PublicFn};

/// Endings that name a twin of another function: lit, detailed, fitted, wrapped, elided,
/// enabled.
const TWIN_SUFFIXES: &[&str] = &["_lit", "_detailed", "_fitted", "_wrapped", "_elided", "_enabled"];

/// A beginning that names a twin of another function.
const TWIN_PREFIXES: &[&str] = &["enabled_"];

/// The one function a `_ui` ending is for: a show with a content closure (egui's `show_ui`).
const UI_SUFFIX_ALLOWED: &str = "show_ui";

/// The crate whose public free functions take no `_with` or `_with_*` ending: the base layer
/// below it keeps "the base one plus one input" (`text_with`, `box_stats_with`).
const NO_WITH: &str = "crates/trellis-egui/src";

/// Public functions whose name breaks a rule here, each with why.
const ALLOWED: &[(&str, &str)] = &[
    ("nav/rows.rs::tree_row_with_trailing", "B9b converges it"),
    ("nav/rows.rs::tree_row_elided_with_trailing", "B9b converges it"),
    ("layout/page.rs::page_with", "B9b converges it"),
    ("layout/heading.rs::page_header_with", "B9b converges it"),
    ("shortcuts/preferences.rs::table_ui", "B9b converges it"),
    ("shortcuts/sheet.rs::sheet_ui", "its rename to `sheet` (R5) is in no batch yet"),
    ("host_key.rs::body_ui", "its rename to `body` (R5) is in no batch yet"),
];

/// Whether `function` is free: its `pub` starts its line, outside any `impl`.
fn is_free(function: &PublicFn, source: &str) -> bool {
    source.lines().nth(function.line - 1).is_some_and(|line| line.starts_with("pub "))
}

/// What is wrong with `function`'s name, free or not (`free`) and in [`NO_WITH`] or not
/// (`in_egui`): nothing when it keeps to the rules.
fn naming_fault(function: &PublicFn, free: bool, in_egui: bool) -> Option<&'static str> {
    let name = function.name.as_str();
    if TWIN_SUFFIXES.iter().any(|suffix| name.ends_with(suffix)) {
        return Some("a twin's ending: take an Option, a setter or a closure");
    }
    if TWIN_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
        return Some("a twin's beginning: disable with `ui.add_enabled_ui`");
    }
    if name.ends_with("_ui") && name != UI_SUFFIX_ALLOWED {
        return Some("`_ui` is only for `show_ui`, a show with a content closure");
    }
    if free && in_egui && (name.ends_with("_with") || name.contains("_with_")) {
        return Some("`_with` is the base layer's: take an Option, a setter or a closure");
    }
    None
}

/// The functions of `functions` (read from `source` of each file by `read`) whose name breaks
/// a rule, those in `allowed` left out.
fn misnamed(functions: &[PublicFn], read: impl Fn(&str) -> String, allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .filter_map(|function| {
            let free = is_free(function, &read(&function.file));
            let fault = naming_fault(function, free, function.file.starts_with(NO_WITH))?;
            Some(format!("{}:{} {}: {fault}", function.file, function.line, function.name))
        })
        .collect()
}

/// The text of `file`, from the workspace's root.
fn read_source(file: &str) -> String {
    fs::read_to_string(common::root().join(file)).unwrap_or_default()
}

#[test]
fn no_public_function_is_a_twin_told_apart_by_its_name() {
    let found = misnamed(&common::public_functions_under(crate::CRATES), read_source, ALLOWED);
    assert!(found.is_empty(), "one concept, one entry:\n{}", found.join("\n"));
}

#[test]
fn every_allowed_name_is_still_there() {
    let functions = common::public_functions_under(crate::CRATES);
    let stale: Vec<_> = ALLOWED
        .iter()
        .filter(|(name, _)| !functions.iter().any(|function| allow_key(function) == *name))
        .map(|(name, _)| *name)
        .collect();
    assert!(stale.is_empty(), "allowed but gone, drop them: {stale:?}");
}

#[test]
fn the_naming_rule_catches_a_violation() {
    let source = "pub fn chip_fitted(ui: &mut Ui) {}\n\
                  pub fn enabled_button(ui: &mut Ui) {}\n\
                  pub fn table_ui(ui: &mut Ui) {}\n\
                  pub fn badge_with_icon(ui: &mut Ui) {}\n\
                  pub fn page_with(ui: &mut Ui) {}\n\
                  impl Combo {\n    pub fn show_ui(self, ui: &mut Ui) {}\n    pub fn with_icon(self) {}\n}\n\
                  impl History {\n    pub fn undo_with(&mut self) {}\n}\n\
                  pub fn chip(ui: &mut Ui) {}\n";
    let functions = common::public_functions("crates/trellis-egui/src/x.rs", source);
    let found = misnamed(&functions, |_| source.to_string(), &[]);
    let names: Vec<_> = found.iter().filter_map(|line| line.split(' ').nth(1)).collect();
    assert_eq!(names, ["chip_fitted:", "enabled_button:", "table_ui:", "badge_with_icon:", "page_with:"]);
    assert!(misnamed(&functions, |_| source.to_string(), &[("x.rs::chip_fitted", "r")]).len() == 4);
    let base = common::public_functions("crates/trellis-i18n/src/x.rs", "pub fn text_with(id: &str) {}\n");
    assert!(misnamed(&base, |_| String::new(), &[]).is_empty(), "the base layer keeps `_with`");
}
