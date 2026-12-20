//! B1 ids (R2): a parameter named `id`, `id_salt` or `salt` is either a Ui-scoped salt
//! (`impl egui::AsIdSalt`, salted with the `Ui`'s id) or a context-layer id
//! (`impl Into<egui::Id>`, used as is). Not `&str`, `&'static str`, `impl Into<String>` or
//! `impl Hash + Debug`: then `id: &str` means only a Fluent message id.

use crate::common::{self, PublicFn};

/// The parameter names the rule applies to.
const ID_NAMES: &[&str] = &["id", "id_salt", "salt"];

/// The types such a parameter may have, `egui::` left out.
const ID_TYPES: &[&str] = &["impl AsIdSalt", "impl Into < Id >"];

/// The functions whose id parameter has another type, each with its reason.
const ALLOWED: &[(&str, &str)] = &[
    (
        "trellis-egui/src/layout/splitter.rs::drag_edge",
        "a low-level interaction primitive, as egui's `ui.interact(rect, id, sense)`",
    ),
    ("trellis-chart/src/view.rs::load", "a method of the crate-private ChartState: the chart's own key"),
    ("trellis-chart/src/view.rs::store", "a method of the crate-private ChartState: the chart's own key"),
    ("trellis-egui/src/text.rs::fit", "a Fluent message id"),
    ("trellis-egui/src/text.rs::fitted_label", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::has_in", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::format_in", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::attribute_in", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::text_in", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::find", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::text", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::text_with", "a Fluent message id"),
    ("trellis-i18n/src/lib.rs::fitted", "a Fluent message id"),
];

/// `function`'s key in [`ALLOWED`]: its file under `crates/`, then its name.
fn key(function: &PublicFn) -> String {
    format!("{}::{}", function.file.strip_prefix("crates/").unwrap_or(&function.file), function.name)
}

/// The id parameters of `functions` whose type is not one of [`ID_TYPES`], as
/// `key: name: type`, each function's key with it.
fn breaches(functions: &[PublicFn]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for function in functions {
        for (name, ty) in &function.parameters {
            let ty = ty.replace("egui : : ", "");
            if ID_NAMES.contains(&name.as_str()) && !ID_TYPES.contains(&ty.as_str()) {
                found.push((key(function), format!("{}:{}: {name}: {ty}", key(function), function.line)));
            }
        }
    }
    found
}

#[test]
fn id_parameters_are_salts_or_ids() {
    let found = breaches(&common::public_functions_under(crate::CRATES));
    let unexplained: Vec<_> =
        found.iter().filter(|(key, _)| !ALLOWED.iter().any(|(allowed, _)| allowed == key)).map(|(_, at)| at).collect();
    assert!(
        unexplained.is_empty(),
        "an id parameter takes `impl egui::AsIdSalt` (Ui-scoped) or `impl Into<egui::Id>` (context layer): {unexplained:#?}"
    );
    let stale: Vec<_> = ALLOWED.iter().filter(|(allowed, _)| !found.iter().any(|(key, _)| key == allowed)).collect();
    assert!(stale.is_empty(), "allowed but no longer breaching, drop them: {stale:#?}");
}

#[test]
fn the_id_rule_catches_a_str_id() {
    let sample = common::public_functions(
        "crates/x/src/lib.rs",
        "pub fn card(ui: &mut Ui, id: &str) {}\n\
         pub fn menu(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug) {}\n\
         pub fn bench(id: impl Into<String>) {}\n\
         pub fn list(ui: &mut Ui, id_salt: impl egui::AsIdSalt) {}\n\
         pub fn dialog(ctx: &Context, id: impl Into<egui::Id>) {}\n",
    );
    let found: Vec<_> = breaches(&sample).into_iter().map(|(key, _)| key).collect();
    assert_eq!(found, ["x/src/lib.rs::card", "x/src/lib.rs::menu", "x/src/lib.rs::bench"]);
}
