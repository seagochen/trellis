//! No public drawing function or field takes a colour: a colour comes from the look, as a
//! palette slot, a tone, a colour of the program's scheme or data (`look::Ink`, `Fill`,
//! `Edge`, `ClassColour`). The sources of the crates that draw are read, and every `pub fn`'s
//! parameters and every `pub` field are checked for `Color32`; the look, which makes the
//! colours, and the test helpers are where colours are allowed.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The source folders read, from the workspace's root.
const READ: &[&str] = &[
    "crates/trellis-egui/src",
    "crates/trellis-chart/src",
    "crates/trellis-annotate/src",
    "crates/trellis-markdown/src",
];
/// Where colours may be taken: the look (which makes them) and the test helpers.
const ALLOWED: &[&str] = &["crates/trellis-egui/src/look", "crates/trellis-egui/src/testing.rs"];

/// Every `.rs` file under `dir`, test files left out (`tests.rs`, a `tests` folder).
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() && name != "tests" {
            sources(&path, found);
        } else if name.ends_with(".rs") && name != "tests.rs" {
            found.push(path);
        }
    }
}

/// The text of `source` before its inline test module, if any.
fn production(source: &str) -> &str {
    source.split("#[cfg(test)]\nmod tests {").next().unwrap_or(source)
}

/// What a public function takes, from `pub fn` to the end of its parameters.
fn parameters(item: &str) -> &str {
    let mut depth = 0;
    for (at, c) in item.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return &item[..at],
            ')' => depth -= 1,
            _ => {}
        }
    }
    item
}

/// Each public function or field of `source` that takes a `Color32`, as its first line.
fn colour_parameters(source: &str) -> Vec<String> {
    let text = production(source);
    let mut found = Vec::new();
    for (at, _) in text.match_indices("pub fn ") {
        let item = &text[at..];
        if parameters(item).contains("Color32") {
            found.push(item.lines().next().unwrap_or_default().to_string());
        }
    }
    // Fields of public structs only: a crate's own struct may hold its colours.
    let mut public = false;
    for raw in text.lines() {
        if !raw.starts_with(' ') {
            public = raw.starts_with("pub struct ");
        }
        let line = raw.trim();
        let field = line.strip_prefix("pub ").filter(|rest| !rest.starts_with("fn ") && rest.contains(": "));
        if public && field.is_some_and(|field| field.contains("Color32")) {
            found.push(line.to_string());
        }
    }
    found
}

#[test]
fn no_public_drawing_function_or_field_takes_a_colour() {
    // This crate is `crates/trellis`: the workspace is two folders up.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in READ {
        sources(&root.join(dir), &mut files);
    }
    assert!(files.len() > 50, "the sources were not found under {}", root.display());
    let mut offences = Vec::new();
    for path in files {
        let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if ALLOWED.iter().any(|allowed| relative.starts_with(allowed)) {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap_or_default();
        offences.extend(colour_parameters(&source).into_iter().map(|item| format!("{relative}: {item}")));
    }
    assert!(offences.is_empty(), "public items that take a Color32:\n{}", offences.join("\n"));
}

#[test]
fn the_check_finds_a_colour_parameter_and_a_colour_field() {
    let source = "pub fn paint(ui: &Ui,\n    ink: Color32) {}\npub fn of(ui: &Ui) -> Color32 { x }\n\
                  pub(crate) fn raw(ink: Color32) {}\npub struct Row {\n    pub tint: Color32,\n    pub name: String,\n}\n\
                  pub(crate) struct Own {\n    pub ink: Color32,\n}\n\
                  #[cfg(test)]\nmod tests { pub fn helper(ink: Color32) {} }\n";
    assert_eq!(colour_parameters(source), ["pub fn paint(ui: &Ui,", "pub tint: Color32,"]);
}
