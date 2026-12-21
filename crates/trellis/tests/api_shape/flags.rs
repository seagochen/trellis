//! B3 flags, polarity and named results.
//!
//! A control is disabled by its `Ui` (`layout::enabled`), never by an `enabled` parameter or
//! setter; a flag comes before the closures, never after one; a result that says more than a
//! `Response` is named, never an `Option<bool>` or a tuple holding a `Response`; and an
//! optional text (a hint, a subtitle, a summary, a detail) is an `Option<&str>`, never `""`.

use crate::allow_key;
use crate::common::{self, PublicFn};

/// Functions taking an `enabled: bool`, each with why.
const ENABLED_ALLOWED: &[(&str, &str)] = &[(
    "layout/enabled.rs::enabled",
    "the one entry that disables a part of a page: the flag is what it is about, never a control's",
)];

/// Functions with a `bool` after a closure, each with why.
const LATE_FLAGS_ALLOWED: &[(&str, &str)] = &[];

/// Functions returning an `Option<bool>` or a tuple holding a `Response`, each with why.
const UNNAMED_RESULTS_ALLOWED: &[(&str, &str)] = &[];

/// The names of the optional texts.
const OPTIONAL_TEXTS: &[&str] = &["hint", "subtitle", "summary", "detail"];

/// Functions whose hint, subtitle, summary or detail is a `&str` all the same, each with why.
const REQUIRED_TEXTS_ALLOWED: &[(&str, &str)] = &[
    ("feedback/mod.rs::detail", "Toast's setter: calling it is what gives the toast its optional detail"),
    ("controls/button.rs::dismiss_button", "the hint is the ×'s name and tooltip: an icon alone says nothing"),
    ("controls/field.rs::field_hint", "the hint is what the line says: it is the whole widget"),
    ("controls/field.rs::path_field", "the hint is the empty field's placeholder, always given"),
    ("controls/field.rs::browse_field", "the hint is the empty field's placeholder, always given"),
    ("controls/field.rs::search_field", "the hint is the empty field's placeholder, always given"),
    ("shell/welcome.rs::heading", "the line under the welcome page's title is always drawn"),
    ("conventions/mod.rs::number", "the hint is what a breach of the rule says: every rule says one"),
    ("shortcuts/sheet.rs::sheet", "the hint (where keys are changed) heads the sheet, always shown"),
];

/// Whether `kind` (a parameter's type, space-joined tokens) is a closure.
fn is_closure(kind: &str) -> bool {
    ["FnOnce (", "FnMut (", "Fn ("].iter().any(|closure| kind.contains(closure))
}

/// `kind` (space-joined tokens) without its spaces and lifetimes: `& ' a str` is `&str`.
fn bare(kind: &str) -> String {
    let mut bare = String::new();
    let mut lifetime = false;
    for token in kind.split_whitespace() {
        if token == "'" {
            lifetime = true;
        } else if !std::mem::take(&mut lifetime) {
            bare.push_str(token);
        }
    }
    bare
}

/// The functions of `functions` that `breaks`, those in `allowed` left out.
fn breaking(functions: &[PublicFn], allowed: &[(&str, &str)], breaks: impl Fn(&PublicFn) -> bool) -> Vec<String> {
    functions
        .iter()
        .filter(|function| breaks(function))
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {}", function.file, function.line, function.name))
        .collect()
}

/// Whether `function` takes an `enabled: bool`.
fn takes_enabled(function: &PublicFn) -> bool {
    function.parameters.iter().any(|(name, kind)| name == "enabled" && kind == "bool")
}

/// Whether `function` takes a `bool` after a closure.
fn flags_after_a_closure(function: &PublicFn) -> bool {
    let first_closure = function.parameters.iter().position(|(_, kind)| is_closure(kind));
    first_closure.is_some_and(|at| function.parameters[at..].iter().any(|(_, kind)| kind == "bool"))
}

/// Whether `function` returns an `Option<bool>` or a tuple holding a `Response`.
fn returns_unnamed(function: &PublicFn) -> bool {
    let returns = bare(&function.returns);
    returns == "Option<bool>" || (returns.starts_with('(') && returns.contains("Response"))
}

/// Whether `function` takes a hint, subtitle, summary or detail as a `&str`.
fn takes_required_text(function: &PublicFn) -> bool {
    function.parameters.iter().any(|(name, kind)| OPTIONAL_TEXTS.contains(&name.as_str()) && bare(kind) == "&str")
}

#[test]
fn no_control_takes_an_enabled_flag() {
    let found = breaking(&common::public_functions_under(crate::CRATES), ENABLED_ALLOWED, takes_enabled);
    assert!(found.is_empty(), "disable with layout::enabled (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn no_flag_comes_after_a_closure() {
    let found = breaking(&common::public_functions_under(crate::CRATES), LATE_FLAGS_ALLOWED, flags_after_a_closure);
    assert!(found.is_empty(), "put the flags before the closures (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn results_that_say_more_than_a_response_are_named() {
    let found = breaking(&common::public_functions_under(crate::CRATES), UNNAMED_RESULTS_ALLOWED, returns_unnamed);
    assert!(found.is_empty(), "return an enum or a named response (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn optional_texts_are_options() {
    let found = breaking(&common::public_functions_under(crate::CRATES), REQUIRED_TEXTS_ALLOWED, takes_required_text);
    assert!(found.is_empty(), "take an Option<&str> (or allow with a reason):\n{}", found.join("\n"));
}

#[test]
fn every_allowed_flag_is_still_there_with_a_reason() {
    let functions = common::public_functions_under(crate::CRATES);
    let tables = [ENABLED_ALLOWED, LATE_FLAGS_ALLOWED, UNNAMED_RESULTS_ALLOWED, REQUIRED_TEXTS_ALLOWED];
    for (name, reason) in tables.into_iter().flatten() {
        assert!(!reason.is_empty(), "{name} needs a reason");
        assert!(
            functions.iter().any(|function| allow_key(function) == *name),
            "{name} is gone: drop it from the table"
        );
    }
}

#[test]
fn the_flag_rules_catch_a_violation() {
    let source = "pub fn tool(ui: &mut Ui, enabled: bool, icon: Icon) -> Response {}\n\
                  impl Item { pub fn enabled(mut self, enabled: bool) -> Self {} }\n\
                  pub fn banner(ui: &mut Ui, actions: impl FnOnce(&mut Ui), dismissable: bool) -> bool {}\n\
                  pub fn toast(ui: &mut Ui, dismissable: bool, actions: impl FnOnce(&mut Ui)) -> bool {}\n\
                  pub fn confirm(ctx: &Context) -> Option<bool> {}\n\
                  pub fn menu(ui: &mut Ui) -> (Response, Option<R>) {}\n\
                  pub fn range(a: f64) -> (f64, f64) {}\n\
                  pub fn header<'a>(ui: &mut Ui, subtitle: &'a str) -> Response {}\n\
                  pub fn row(ui: &mut Ui, detail: Option<&str>, hint: &str) -> Response {}\n";
    let functions = common::public_functions("x/src/y.rs", source);
    let names = |found: Vec<String>| {
        found.iter().map(|line| line.rsplit(' ').next().unwrap_or("").to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(names(breaking(&functions, &[], takes_enabled)), ["tool", "enabled"]);
    assert_eq!(names(breaking(&functions, &[], flags_after_a_closure)), ["banner"]);
    assert_eq!(names(breaking(&functions, &[], returns_unnamed)), ["confirm", "menu"]);
    assert_eq!(names(breaking(&functions, &[], takes_required_text)), ["header", "row"]);
    assert!(breaking(&functions, &[("y.rs::tool", "r"), ("y.rs::enabled", "r")], takes_enabled).is_empty());
}
