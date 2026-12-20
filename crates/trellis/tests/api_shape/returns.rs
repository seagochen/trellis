//! B4 leaf and container results.
//!
//! A public function drawn into a `Ui` given first is a leaf that answers with a `Response`
//! (never `()` or `bool`), and one that takes the caller's contents
//! (`impl FnOnce(&mut Ui) -> R`) is a container that answers with `InnerResponse<R>`.

use crate::allow_key;
use crate::common::{self, PublicFn};

/// Functions drawn into a `Ui` given first that still return `()` or `bool`, each with why.
const LEAVES_ALLOWED: &[(&str, &str)] = &[
    ("controls/button.rs::wrap_before", "moves the cursor to the next line; it draws nothing"),
    ("controls/button.rs::dismiss_button", "the bool is the dismiss click; B3 makes it a Response"),
    ("controls/choice.rs::choice_menu", "the bool is the change; B8 merges the selectors into one Response"),
    ("controls/choice.rs::text_choice_menu", "the bool is the change; B8 merges the selectors into one Response"),
    ("feedback/mod.rs::toast", "the bool is this frame's dismissal; B9 turns the toasts into a builder"),
    ("feedback/mod.rs::toast_detailed", "the bool is this frame's dismissal; B9 merges it into the toast builder"),
    ("feedback/mod.rs::banner", "the bool is this frame's dismissal; B3 reorders its parameters"),
    ("shell/preferences.rs::inline", "the bool is the close click; B3 makes it the close button's Response"),
    ("canvas/bar.rs::view_bar", "a bar of the program's slots and the zoom buttons; not in the B4 list"),
    ("canvas/bar.rs::view_bar_panel", "a panel of its own under the canvas; not in the B4 list"),
    ("canvas/bar.rs::navigator", "draws nothing before the canvas is first shown; not in the B4 list"),
    ("layout/grid.rs::card_grid", "a scroll area of the program's cards; not in the B4 list"),
    ("layout/surface.rs::collapsible_card", "a container whose content returns nothing; not in the B4 list"),
    ("nav/tabs.rs::steps", "B8 settles the tab and step selectors"),
    ("shell/panes.rs::show", "lays out the program's panes, each its own Ui; not in the B4 list"),
    ("shell/workbench.rs::show", "lays out the program's parts, each its own Ui; not in the B4 list"),
    ("shell/title_bar.rs::leading", "keeps room for the system's buttons; not in the B4 list"),
    ("shell/title_bar.rs::drag_area", "marks the window's drag region over `space`; not in the B4 list"),
    ("shell/welcome.rs::page", "a scrolled page around the program's contents; not in the B4 list"),
    ("shell/welcome.rs::section", "a section's name and room; not in the B4 list"),
    ("render.rs::code_header", "markdown's code block header; not in the B4 list"),
];

/// Functions taking the caller's contents that do not return `InnerResponse<R>`, each with why.
const CONTAINERS_ALLOWED: &[(&str, &str)] = &[
    ("dialog/mod.rs::show_custom", "a dialog says more than a Response: its named DialogResponse"),
    ("dialog/mod.rs::scroll", "egui's ScrollAreaOutput, which carries the scroll state too"),
    ("dialog/mod.rs::fixed", "a part of a dialog's body; not in the B4 list"),
    ("dialog/mod.rs::body", "a dialog's body; not in the B4 list"),
    ("dialog/mod.rs::body_at_least", "a dialog's body; not in the B4 list"),
    ("dialog/mod.rs::footer", "a dialog's footer, free and on the builder; not in the B4 list"),
    ("feedback/mod.rs::bottom_message", "a layer over the window from a Context, not a Ui; not in the B4 list"),
    ("nav/menu.rs::submenu_item", "None when the submenu is shut; B3 settles its enabled parameter"),
    ("shell/menu_bar.rs::menu", "a (Response, Option<R>) tuple; B3 makes it InnerResponse<Option<R>>"),
];

/// Whether `function` is drawn into a `Ui` given first.
fn takes_ui_first(function: &PublicFn) -> bool {
    function
        .parameters
        .first()
        .is_some_and(|(name, kind)| name == "ui" && matches!(kind.as_str(), "& mut Ui" | "& mut egui : : Ui"))
}

/// Whether `function` takes the caller's contents: a closure given a `Ui` that returns a
/// generic `R`.
fn takes_contents(function: &PublicFn) -> bool {
    function.parameters.iter().any(|(_, kind)| {
        let kind = kind.replace("egui : : ", "");
        kind.contains("FnOnce ( & mut Ui") && kind.ends_with(") -> R")
    })
}

/// The leaves among `functions` that return `()` or `bool`, those in `allowed` left out.
fn silent_leaves(functions: &[PublicFn], allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| takes_ui_first(function) && matches!(function.returns.as_str(), "" | "( )" | "bool"))
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {} -> {:?}", function.file, function.line, function.name, function.returns))
        .collect()
}

/// The containers among `functions` that do not return an `InnerResponse` (of `R`, or of
/// `Option<R>` when the contents may not run), those in `allowed` left out.
fn unwrapped_containers(functions: &[PublicFn], allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| {
            takes_contents(function) && !function.returns.trim_start_matches("egui : : ").starts_with("InnerResponse <")
        })
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {} -> {}", function.file, function.line, function.name, function.returns))
        .collect()
}

#[test]
fn a_leaf_drawn_into_a_ui_returns_its_response() {
    let found = silent_leaves(&common::public_functions_under(crate::CRATES), LEAVES_ALLOWED);
    assert!(found.is_empty(), "return a Response (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn a_container_returns_an_inner_response() {
    let found = unwrapped_containers(&common::public_functions_under(crate::CRATES), CONTAINERS_ALLOWED);
    assert!(found.is_empty(), "return InnerResponse<R> (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn every_allowed_result_is_still_there_with_a_reason() {
    let functions = common::public_functions_under(crate::CRATES);
    for (name, reason) in LEAVES_ALLOWED.iter().chain(CONTAINERS_ALLOWED) {
        assert!(!reason.is_empty(), "{name} needs a reason");
        assert!(
            functions.iter().any(|function| allow_key(function) == *name),
            "{name} is gone: drop it from the table"
        );
    }
}

#[test]
fn the_result_rules_catch_a_violation() {
    let source = "pub fn hint(ui: &mut Ui, text: &str) {}\n\
                  pub fn flag(ui: &mut egui::Ui) -> bool {}\n\
                  pub fn chip(ui: &mut Ui, text: &str) -> Response {}\n\
                  pub fn paint(painter: &Painter) {}\n\
                  pub fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {}\n\
                  pub fn well<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {}\n";
    let functions = common::public_functions("x/src/y.rs", source);
    let leaves = silent_leaves(&functions, &[]);
    assert_eq!(leaves.len(), 2, "{leaves:?}");
    assert!(leaves[0].contains("hint") && leaves[1].contains("flag"));
    assert!(silent_leaves(&functions, &[("y.rs::hint", "r"), ("y.rs::flag", "r")]).is_empty());
    let containers = unwrapped_containers(&functions, &[]);
    assert_eq!(containers.len(), 1, "{containers:?}");
    assert!(containers[0].contains("card"));
}
