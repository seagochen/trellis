//! The shape of the public API: each rule of the API conventions is a table-driven check over
//! the public functions of the crates, with an allow table whose every entry gives its reason.
//! Each batch of rules lives in its own module.

#[path = "../common/mod.rs"]
mod common;

mod contexts;
mod families;
mod flags;
mod looks;
mod names;
mod ownership;
mod painting;
mod returns;
mod selectors;
mod variants;

/// The source folders of the crates whose public API is checked.
pub const CRATES: &[&str] = &[
    "crates/trellis-egui/src",
    "crates/trellis-chart/src",
    "crates/trellis-annotate/src",
    "crates/trellis-markdown/src",
    "crates/trellis-files/src",
    "crates/trellis-colormap/src",
    "crates/trellis-fonts/src",
    "crates/trellis-i18n/src",
    "crates/trellis-winframe/src",
];

/// The `file::function` key of an allow table: the file from its crate's `src`
/// (`look.rs::window_shadow`).
pub fn allow_key(function: &common::PublicFn) -> String {
    let file = function.file.split("/src/").nth(1).unwrap_or(&function.file);
    format!("{file}::{}", function.name)
}

#[test]
fn the_reader_finds_the_public_functions() {
    let found = common::public_functions_under(CRATES);
    assert!(found.len() > 300, "too few public functions found: {}", found.len());
    let sample = common::public_functions(
        "x.rs",
        "impl A {\n    pub fn show<R>(self, ui: &mut Ui, id_salt: impl AsIdSalt) -> InnerResponse<R> where R: Copy {}\n}\n\
         pub(crate) fn hidden() {}\n",
    );
    assert_eq!(sample.len(), 1);
    assert_eq!(sample[0].name, "show");
    assert_eq!(sample[0].parameters, [("ui".into(), "& mut Ui".into()), ("id_salt".into(), "impl AsIdSalt".into())]);
    assert_eq!(sample[0].returns, "InnerResponse < R >");
}
