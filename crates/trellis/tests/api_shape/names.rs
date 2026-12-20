//! B2 removed and misplaced items, B7 data ownership.

#[allow(unused_imports, reason = "filled in by its batch")]
use crate::common;

// B2: removed and misplaced items. A look's shadow is read from its palette, and annotate
// edits no pixels.

use std::fs;

use crate::allow_key;
use crate::common::PublicFn;

/// The look's sources, whose free functions must not answer with a `Shadow`.
const LOOK: &str = "crates/trellis-egui/src/look";

/// Public free functions of the look that return a `Shadow`, each with why.
const SHADOWS_ALLOWED: &[(&str, &str)] = &[];

/// Public functions of annotate that take pixels, each with why.
const PIXELS_ALLOWED: &[(&str, &str)] = &[];

/// Whether `function` is free: its `pub` starts its line, outside any `impl`.
fn is_free(function: &PublicFn, source: &str) -> bool {
    source.lines().nth(function.line - 1).is_some_and(|line| line.starts_with("pub "))
}

/// The free functions of `functions` (read from `source` of each file by `read`) returning a
/// `Shadow`, those in `allowed` left out.
fn free_shadows(functions: &[PublicFn], read: impl Fn(&str) -> String, allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| matches!(function.returns.as_str(), "Shadow" | "egui : : Shadow"))
        .filter(|function| is_free(function, &read(&function.file)))
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {}", function.file, function.line, function.name))
        .collect()
}

/// The functions of `functions` with a parameter of bytes to edit (`&mut [u8]`), those in
/// `allowed` left out.
fn pixel_editors(functions: &[PublicFn], allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| function.parameters.iter().any(|(_, kind)| kind == "& mut [ u8 ]"))
        .filter(|function| !allowed.iter().any(|(name, _)| *name == allow_key(function)))
        .map(|function| format!("{}:{} {}", function.file, function.line, function.name))
        .collect()
}

/// The text of `file`, from the workspace's root.
fn read_source(file: &str) -> String {
    fs::read_to_string(common::root().join(file)).unwrap_or_default()
}

#[test]
fn the_look_s_shadows_are_read_from_the_palette_alone() {
    let found =
        free_shadows(&common::public_functions_under(&["crates/trellis-egui/src"]), read_source, SHADOWS_ALLOWED)
            .into_iter()
            .filter(|found| found.starts_with(LOOK))
            .collect::<Vec<_>>();
    assert!(found.is_empty(), "read the shadow from Palette::*_shadow():\n{}", found.join("\n"));
}

#[test]
fn annotate_edits_no_pixels() {
    let found = pixel_editors(&common::public_functions_under(&["crates/trellis-annotate/src"]), PIXELS_ALLOWED);
    assert!(found.is_empty(), "pixel editing is the program's, on canvas and texture:\n{}", found.join("\n"));
}

#[test]
fn the_removal_rules_catch_a_violation() {
    let source = "pub fn window_shadow(dark: bool) -> Shadow {}\n\
                  impl Palette {\n    pub fn card_shadow(&self) -> Shadow {}\n}\n\
                  pub fn fill(data: &mut [u8], width: usize) {}\n\
                  pub fn read(data: &[u8]) {}\n";
    let functions = common::public_functions("x/src/look.rs", source);
    let shadows = free_shadows(&functions, |_| source.to_string(), &[]);
    assert_eq!(shadows, ["x/src/look.rs:1 window_shadow"]);
    assert!(free_shadows(&functions, |_| source.to_string(), &[("look.rs::window_shadow", "r")]).is_empty());
    assert_eq!(pixel_editors(&functions, &[]), ["x/src/look.rs:5 fill"]);
}
