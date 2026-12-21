//! B8 selectors.
//!
//! A control that picks one of several values edits the caller's `&mut T` in place, takes its
//! choices as `(value, text)` pairs (or what such a pair converts into, a segmented control's
//! `Segment`) from any iterator, and answers with a `Response` that is
//! `changed()` when the pick changed the value (egui's `selectable_value`). No public function
//! takes the old `&[(String, String)]` list of choices, and the one drop-down is
//! `controls::combo_box`.

use crate::allow_key;
use crate::common::{self, PublicFn};

/// The selectors, each with what it picks: they take `current: &mut T` after the `Ui` and
/// return `Response`.
const SELECTORS: &[(&str, &str)] = &[
    ("controls/combo.rs::choose", "a combo box's value from its list, the one drop-down"),
    ("controls/combo.rs::combo_option", "one entry of a combo box's list the caller fills"),
    ("nav/tabs.rs::segmented", "a segment of a segmented control"),
    ("nav/tabs.rs::tab_bar", "a tab of a tab bar"),
];

/// Functions that take a list of `(String, String)` choices, each with why.
const STRING_PAIRS_ALLOWED: &[(&str, &str)] = &[];

/// Names a second drop-down would go by: the one drop-down is `controls::combo_box`.
const DROP_DOWN_NAMES: &[&str] = &["choice_menu", "selection_popup", "dropdown", "drop_down", "select_menu"];

/// The registered selectors among `functions` that do not edit a `&mut T` given after the
/// `Ui` or do not return a `Response`.
fn unshaped_selectors(functions: &[PublicFn], selectors: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| selectors.iter().any(|(name, _)| *name == allow_key(function)))
        .filter(|function| {
            let ui_first = function.parameters.first().is_some_and(|(name, _)| name == "ui");
            let edits = function.parameters.get(1).is_some_and(|(name, kind)| name == "current" && kind == "& mut T");
            let answers = matches!(function.returns.as_str(), "Response" | "egui : : Response");
            !(ui_first && edits && answers)
        })
        .map(|function| format!("{}:{} {} {:?}", function.file, function.line, function.name, function.parameters))
        .collect()
}

/// The functions among `functions` taking a slice of `(String, String)` pairs, those in
/// `allowed` left out.
fn string_pair_lists(functions: &[PublicFn], allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| function.parameters.iter().any(|(_, kind)| kind.contains("[ ( String , String ) ]")))
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {}", function.file, function.line, function.name))
        .collect()
}

/// The functions among `functions` named as a second drop-down.
fn second_drop_downs(functions: &[PublicFn]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| DROP_DOWN_NAMES.iter().any(|name| function.name.contains(name)))
        .map(|function| format!("{}:{} {}", function.file, function.line, function.name))
        .collect()
}

#[test]
fn a_selector_edits_the_current_value_and_returns_its_response() {
    let functions = common::public_functions_under(crate::CRATES);
    let found = unshaped_selectors(&functions, SELECTORS);
    assert!(found.is_empty(), "take `current: &mut T` after `ui` and return Response:\n{}", found.join("\n"));
    for (name, what) in SELECTORS {
        assert!(!what.is_empty(), "{name} needs a description");
        assert!(
            functions.iter().any(|function| allow_key(function) == *name),
            "{name} is gone: drop it from the table"
        );
    }
}

#[test]
fn no_public_function_takes_string_pairs_as_choices() {
    let functions = common::public_functions_under(crate::CRATES);
    let found = string_pair_lists(&functions, STRING_PAIRS_ALLOWED);
    assert!(
        found.is_empty(),
        "take `impl IntoIterator<Item = (T, S)>` (or allow with a reason):\n{}",
        found.join("\n")
    );
    for (name, reason) in STRING_PAIRS_ALLOWED {
        assert!(!reason.is_empty(), "{name} needs a reason");
        assert!(
            functions.iter().any(|function| allow_key(function) == *name),
            "{name} is gone: drop it from the table"
        );
    }
}

#[test]
fn there_is_one_drop_down() {
    let found = second_drop_downs(&common::public_functions_under(crate::CRATES));
    assert!(found.is_empty(), "use controls::combo_box (with .placeholder or .compact):\n{}", found.join("\n"));
}

#[test]
fn the_selector_rules_catch_a_violation() {
    let source = "pub fn segmented<T>(ui: &mut Ui, current: T, options: &[(T, &str)]) -> Option<T> {}\n\
                  pub fn tab_bar<T>(ui: &mut Ui, current: &mut T, tabs: impl IntoIterator<Item = (T, S)>) -> Response {}\n\
                  pub fn choice_menu(ui: &mut Ui, selected: &mut String, choices: &[(String, String)]) -> bool {}\n";
    let functions = common::public_functions("x/src/nav/tabs.rs", source);
    let registered = [("nav/tabs.rs::segmented", "r"), ("nav/tabs.rs::tab_bar", "r")];
    let unshaped = unshaped_selectors(&functions, &registered);
    assert_eq!(unshaped.len(), 1, "{unshaped:?}");
    assert!(unshaped[0].contains("segmented"));
    let pairs = string_pair_lists(&functions, &[]);
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert!(pairs[0].contains("choice_menu"));
    assert!(string_pair_lists(&functions, &[("nav/tabs.rs::choice_menu", "r")]).is_empty());
    let drop_downs = second_drop_downs(&functions);
    assert_eq!(drop_downs.len(), 1, "{drop_downs:?}");
}
