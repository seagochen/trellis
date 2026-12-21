//! B5 paint_* signatures and colour parameters.
//!
//! A `paint_*` function, and a module's own `paint` (`icons::paint`, `text::paint`), only
//! paints with a painter: it takes the `&Painter` first (no `Ui`, so it neither lays out nor
//! reads input) and gives back where it painted, a `Rect` (`Rect::NOTHING` when it painted
//! nothing). The colour parameters' names and types are checked in `colour_parameters.rs`.

use crate::common::{self, PublicFn};

/// The `paint_*` functions that keep another shape, each with its reason, as
/// `"file::function"` with the file from `crates/`.
const ALLOWED: &[(&str, &str)] = &[
    (
        "trellis-egui/src/icons/mod.rs::paint_fold_before",
        "gives back the x where the title after the mark starts: its callers lay the title out from it",
    ),
    (
        "trellis-egui/src/feedback/mod.rs::paint_at",
        "Spinner's: it takes the Ui for the theme's ink, the disabled style and the frame's time, and asks for the next frame",
    ),
    ("trellis-chart/src/axes.rs::paint_ground", "a method of the crate's own Axes (pub(crate)), not public API"),
    ("trellis-chart/src/axes.rs::paint_frame", "a method of the crate's own Axes (pub(crate)), not public API"),
];

/// A type, as its tokens joined by spaces, without the paths of its names: `& egui : : Painter`
/// is `& Painter`.
fn unqualified(ty: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut tokens = ty.split(' ').peekable();
    while let Some(token) = tokens.next() {
        if token == ":" && tokens.peek() == Some(&":") {
            tokens.next();
            kept.pop();
        } else {
            kept.push(token);
        }
    }
    kept.join(" ")
}

/// Whether a type, as its tokens joined by spaces, is egui's painter by reference.
fn is_painter_ref(ty: &str) -> bool {
    unqualified(ty) == "& Painter"
}

/// Whether `name` is a painter's: `paint` or `paint_*`.
fn is_painter_name(name: &str) -> bool {
    name == "paint" || name.starts_with("paint_")
}

/// Whether a return type is egui's `Rect`.
fn is_rect(ty: &str) -> bool {
    unqualified(ty) == "Rect"
}

/// The `paint_*` functions among `functions` that do not take the painter first or do not give
/// back a `Rect`, as `"file::function: why"`, those in `allowed` left out.
fn misshapen_painters(functions: &[PublicFn], allowed: &[(&str, &str)]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| is_painter_name(&function.name))
        .filter_map(|function| {
            let key = format!("{}::{}", function.file.trim_start_matches("crates/"), function.name);
            if allowed.iter().any(|(entry, _)| *entry == key) {
                return None;
            }
            let first = function.parameters.first().map_or("", |(_, ty)| ty.as_str());
            let why = match (is_painter_ref(first), is_rect(&function.returns)) {
                (true, true) => return None,
                (false, _) => format!("takes `{first}` first, not `&Painter`"),
                (true, false) => format!("returns `{}`, not `Rect`", function.returns),
            };
            Some(format!("{key} (line {}): {why}", function.line))
        })
        .collect()
}

#[test]
fn every_paint_function_takes_the_painter_and_gives_back_a_rect() {
    let functions = common::public_functions_under(crate::CRATES);
    let painters = functions.iter().filter(|function| is_painter_name(&function.name)).count();
    assert!(painters > 10, "too few paint_* functions found: {painters}");
    let offences = misshapen_painters(&functions, ALLOWED);
    assert!(offences.is_empty(), "paint_* functions of another shape:\n{}", offences.join("\n"));
    for (entry, reason) in ALLOWED {
        let (file, name) = entry.rsplit_once("::").unwrap_or_default();
        let found = functions.iter().any(|f| f.name == name && f.file.trim_start_matches("crates/") == file);
        assert!(found && !reason.is_empty(), "an allowed entry no longer names a function: {entry}");
    }
}

#[test]
fn the_paint_check_catches_a_ui_first_and_a_missing_rect() {
    let source = "pub fn paint_name(ui: &Ui, text: &str, rect: Rect) -> f32 {}\n\
                  pub fn paint_mark(painter: &Painter, at: Pos2) {}\n\
                  pub fn paint_ring(painter: &egui::Painter, rect: Rect) -> Rect {}\n\
                  pub fn paint_kept(painter: &Painter) -> f32 {}\n\
                  pub fn paint(painter: &Painter, rect: Rect) {}\n\
                  pub fn chip(ui: &mut Ui) -> Response {}\n\
                  pub(crate) fn paint_raw(ui: &Ui) {}\n";
    let functions = common::public_functions("crates/x/src/a.rs", source);
    let offences = misshapen_painters(&functions, &[("x/src/a.rs::paint_kept", "a reason")]);
    assert_eq!(
        offences,
        [
            "x/src/a.rs::paint_name (line 1): takes `& Ui` first, not `&Painter`",
            "x/src/a.rs::paint_mark (line 2): returns ``, not `Rect`",
            "x/src/a.rs::paint (line 5): returns ``, not `Rect`",
        ]
    );
}
