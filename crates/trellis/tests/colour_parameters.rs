//! No public drawing function or field takes a colour: a colour comes from the look, as a
//! palette slot, a tone, a colour of the program's scheme or data (`look::Ink`, `Fill`,
//! `Edge`, `ClassColour`). The sources of the crates that draw are read, and every `pub fn`'s
//! parameters and every `pub` field are checked for `Color32`; the look, which makes the
//! colours, and the test helpers are where colours are allowed.
//!
//! Further, outside the look no public function takes a `ClassColour` (data reaches a drawing
//! function as `Ink::Data`), a parameter of type `Ink`, `Fill`, `Edge` or `&Palette` is named
//! `ink`, `fill`, `edge` or `palette`, and no type is made from an egui `Color32` (`From`), so
//! a data colour is made only from the data's numbers.

mod common;

use common::{
    PublicFn, Token, body, closing, head_end, parts, production, public_functions, public_functions_under, sources,
    tokens, without_attributes,
};
use std::fs;

/// The source folders read, from the workspace's root.
const READ: &[&str] = &[
    "crates/trellis-egui/src",
    "crates/trellis-chart/src",
    "crates/trellis-annotate/src",
    "crates/trellis-markdown/src",
];
/// Where colours may be taken: the look (which makes them) and the test helpers.
const ALLOWED: &[&str] = &["crates/trellis-egui/src/look", "crates/trellis-egui/src/testing.rs"];

/// Whether a span of tokens names `Color32`.
fn names_colour(tokens: &[Token<'_>]) -> bool {
    tokens.iter().any(|token| token.text == "Color32")
}

/// The fields of a struct (named or tuple) that are public, `pub` alone, and take a colour;
/// for each, the line it starts on.
fn colour_fields(tokens: &[Token<'_>], open: usize) -> Vec<usize> {
    let close = closing(tokens, open);
    parts(tokens, open, close)
        .into_iter()
        .map(without_attributes)
        .filter(|field| field.first().is_some_and(|token| token.text == "pub"))
        .filter(|field| field.get(1).is_none_or(|token| token.text != "(") && names_colour(field))
        .map(|field| field[0].line)
        .collect()
}

/// The variants of an enum whose data takes a colour, each by the line it starts on.
fn colour_variants(tokens: &[Token<'_>], open: usize) -> Vec<usize> {
    let close = closing(tokens, open);
    parts(tokens, open, close)
        .into_iter()
        .map(without_attributes)
        .filter(|v| names_colour(v))
        .map(|v| v[0].line)
        .collect()
}

/// Whether the function whose `fn` is at `at` takes a colour: in its generics, parameters or
/// where clause (its return type may give one).
fn function_takes_colour(tokens: &[Token<'_>], at: usize) -> bool {
    let end = head_end(tokens, at, false);
    let head = &tokens[at..end];
    // `fn`, its name, its generics if any, then its parameters.
    let open = if head.get(2).is_some_and(|token| token.text == "<") { closing(head, 2) } else { 2 };
    let parameters_end = if head.get(open).is_some_and(|token| token.text == "(") { closing(head, open) } else { open };
    let return_end = head.iter().position(|token| token.text == "where").unwrap_or(head.len());
    names_colour(&head[..parameters_end]) || names_colour(&head[return_end..])
}

/// The lines of each `fn` of a trait's body, `open` its `{`, that takes a colour.
fn colour_methods(tokens: &[Token<'_>], open: usize) -> Vec<usize> {
    let close = closing(tokens, open);
    let mut found = Vec::new();
    let mut at = open + 1;
    while at < close {
        match tokens[at].text {
            "fn" if function_takes_colour(tokens, at) => found.push(tokens[at].line),
            "{" | "(" | "[" => at = closing(tokens, at) - 1,
            _ => {}
        }
        at += 1;
    }
    found
}

/// The lines at which the item made public by the `pub` at `at` takes a colour.
fn public_item(tokens: &[Token<'_>], at: usize) -> Vec<usize> {
    let line = tokens[at].line;
    let mut kind = at + 1;
    // `pub const fn`, `pub async fn`, `pub unsafe extern "C" fn`.
    while tokens.get(kind).is_some_and(|t| matches!(t.text, "const" | "async" | "unsafe" | "extern" | "\"\""))
        && tokens[kind..].iter().take(4).any(|t| t.text == "fn")
    {
        kind += 1;
    }
    let Some(token) = tokens.get(kind) else { return Vec::new() };
    match token.text {
        "fn" => [line].into_iter().filter(|_| function_takes_colour(tokens, kind)).collect(),
        "struct" => body(tokens, kind, true).map(|open| colour_fields(tokens, open)).unwrap_or_default(),
        "enum" => body(tokens, kind, false).map(|open| colour_variants(tokens, open)).unwrap_or_default(),
        "trait" => body(tokens, kind, false).map(|open| colour_methods(tokens, open)).unwrap_or_default(),
        "type" => [line].into_iter().filter(|_| names_colour(&tokens[kind..head_end(tokens, kind, false)])).collect(),
        _ => Vec::new(),
    }
}

/// Each public item of `source` that takes a `Color32`, as the line it starts on: a public
/// function's (or a public trait's method's) generics, parameters and where clause, a public
/// struct's public fields, a public enum's variants and a public type alias. Items nested in
/// modules and impls count alike; a crate's own (`pub(crate)`) items may hold colours.
fn colour_parameters(source: &str) -> Vec<String> {
    let text = production(source);
    let lines: Vec<&str> = text.lines().collect();
    let tokens = tokens(text);
    let mut found: Vec<usize> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let visibility_only = tokens.get(at + 1).is_some_and(|next| next.text == "(");
        if token.text == "pub" && !visibility_only {
            found.extend(public_item(&tokens, at));
        }
    }
    found.dedup();
    found.into_iter().map(|line| lines.get(line - 1).map_or("", |text| text.trim()).to_string()).collect()
}

#[test]
fn no_public_drawing_function_or_field_takes_a_colour() {
    let root = common::root();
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

#[test]
fn the_check_finds_a_colour_in_every_form_of_public_item() {
    let cases = [
        ("pub struct Row {\n    pub a: u8,\n\n    pub tint: Color32,\n}\n", "pub tint: Color32,"),
        ("pub fn paint<F: Fn()>(f: F, ink: Color32) {}\n", "pub fn paint<F: Fn()>(f: F, ink: Color32) {}"),
        ("pub fn paint<C: Into<Color32>>(ink: C) {}\n", "pub fn paint<C: Into<Color32>>(ink: C) {}"),
        ("pub fn paint<C>(ink: C) -> u8\nwhere\n    C: Into<Color32>,\n{}\n", "pub fn paint<C>(ink: C) -> u8"),
        ("pub const fn paint(ink: Color32) {}\n", "pub const fn paint(ink: Color32) {}"),
        ("pub unsafe extern \"C\" fn paint(ink: Color32) {}\n", "pub unsafe extern \"C\" fn paint(ink: Color32) {}"),
        ("pub struct Tint(pub Color32);\n", "pub struct Tint(pub Color32);"),
        ("pub enum Paint {\n    None,\n    Solid(Color32),\n}\n", "Solid(Color32),"),
        ("pub enum Paint {\n    Edge { ink: Color32 },\n}\n", "Edge { ink: Color32 },"),
        ("pub type Ink = Color32;\n", "pub type Ink = Color32;"),
        ("pub mod a {\n    pub struct Row {\n        pub tint: Color32,\n    }\n}\n", "pub tint: Color32,"),
        ("impl X {\n    pub fn paint(&self, ink: Color32) {}\n}\n", "pub fn paint(&self, ink: Color32) {}"),
        ("pub trait Paint {\n    fn paint(&self, ink: Color32);\n}\n", "fn paint(&self, ink: Color32);"),
    ];
    for (source, item) in cases {
        assert_eq!(colour_parameters(source), [item], "{source}");
    }
}

#[test]
fn the_check_passes_what_takes_no_colour() {
    let cases = [
        // A colour given back, a crate's own items, a private field, a field of a crate's own
        // tuple struct, a closure the function hands a colour to.
        "pub fn of(ui: &Ui) -> Color32 { x }\n",
        "pub fn of<F>(f: F) -> impl Fn() -> Color32 where F: Copy { f }\n",
        "pub(crate) fn raw(ink: Color32) {}\npub(crate) enum Own { Solid(Color32) }\n",
        "pub struct Row {\n    tint: Color32,\n    pub(crate) ink: Color32,\n}\npub struct Tint(Color32);\n",
        "pub struct Unit;\npub const fn zero() -> u8 { 0 }\n",
        // Words in comments and literals are not code.
        "// pub fn paint(ink: Color32)\npub fn label(text: &str) { let _ = \"pub fn x(c: Color32)\"; }\n",
        "pub fn quote(c: char) -> bool { c == '\"' || c == '\\'' }\npub fn after(ink: Ink) {}\n",
        "pub fn raw() -> &'static str { r#\"pub fn x(c: Color32)\"# }\n",
    ];
    for source in cases {
        assert!(colour_parameters(source).is_empty(), "{source}: {:?}", colour_parameters(source));
    }
}

/// The name each colour type's parameter takes, by the type as its tokens joined by spaces,
/// without its path.
const COLOUR_NAMES: &[(&str, &str)] = &[("Ink", "ink"), ("Fill", "fill"), ("Edge", "edge"), ("& Palette", "palette")];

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

/// Whether `file` (from the workspace's root) is where colours may be taken.
fn allowed(file: &str) -> bool {
    ALLOWED.iter().any(|allowed| file.starts_with(allowed))
}

/// The public functions among `functions` outside the look that take a `ClassColour`, as
/// `"file:line function(parameter)"`.
fn class_colour_parameters(functions: &[PublicFn]) -> Vec<String> {
    functions
        .iter()
        .filter(|function| !allowed(&function.file))
        .flat_map(|function| {
            function
                .parameters
                .iter()
                .filter(|(_, ty)| ty.split(' ').any(|token| token == "ClassColour"))
                .map(move |(name, _)| format!("{}:{} {}({name})", function.file, function.line, function.name))
        })
        .collect()
}

/// The parameters among `functions` whose type is a colour type but whose name is not that
/// type's, as `"file:line function(name: type), want want"`.
fn misnamed_colour_parameters(functions: &[PublicFn]) -> Vec<String> {
    functions
        .iter()
        .flat_map(|function| {
            function.parameters.iter().filter_map(move |(name, ty)| {
                let bare = unqualified(ty);
                let (_, want) = COLOUR_NAMES.iter().find(|(colour, _)| *colour == bare)?;
                (name != want).then(|| {
                    format!("{}:{} {}({name}: {ty}), want {want}", function.file, function.line, function.name)
                })
            })
        })
        .collect()
}

/// The lines of `source` that implement `From<Color32>` for a type.
fn colour_conversions(source: &str) -> Vec<usize> {
    let tokens = tokens(production(source));
    let texts: Vec<&str> = tokens.iter().map(|token| token.text).collect();
    texts
        .windows(4)
        .enumerate()
        .filter(|(at, window)| match window {
            ["impl", "From", "<", "Color32"] => true,
            ["impl", "From", "<", "egui"] => texts.get(at + 6) == Some(&"Color32"),
            _ => false,
        })
        .map(|(at, _)| tokens[at].line)
        .collect()
}

/// The public functions of the crates that draw.
fn drawing_functions() -> Vec<PublicFn> {
    let functions = public_functions_under(READ);
    assert!(functions.len() > 300, "too few public functions found: {}", functions.len());
    functions
}

#[test]
fn no_public_function_outside_the_look_takes_a_class_colour() {
    let offences = class_colour_parameters(&drawing_functions());
    assert!(offences.is_empty(), "public functions that take a ClassColour, not an Ink:\n{}", offences.join("\n"));
}

#[test]
fn colour_parameters_are_named_for_their_type() {
    let offences = misnamed_colour_parameters(&drawing_functions());
    assert!(offences.is_empty(), "colour parameters not named for their type:\n{}", offences.join("\n"));
}

#[test]
fn no_type_is_made_from_an_egui_colour() {
    let root = common::root();
    let mut files = Vec::new();
    for dir in READ {
        sources(&root.join(dir), &mut files);
    }
    let mut offences = Vec::new();
    for path in files {
        let source = fs::read_to_string(&path).unwrap_or_default();
        let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        offences.extend(colour_conversions(&source).into_iter().map(|line| format!("{relative}:{line}")));
    }
    assert!(
        offences.is_empty(),
        "types made from a Color32 (data colours come from numbers):\n{}",
        offences.join("\n")
    );
}

#[test]
fn the_checks_catch_a_class_colour_a_misnamed_colour_and_a_conversion() {
    let source = "pub fn paint_shape(painter: &Painter, colour: ClassColour) -> Rect {}\n\
                  pub fn chip(ui: &mut Ui, text: &str, colour: Ink) {}\n\
                  pub fn frame(ui: &Ui, fill: Fill, border: look::Edge) {}\n\
                  pub fn title(facts: &Facts, colours: &Palette) {}\n\
                  pub fn fine(ui: &Ui, ink: Ink, fill: Fill, edge: Edge, palette: &Palette, tint: Option<Ink>) {}\n";
    let outside = public_functions("crates/trellis-annotate/src/paint.rs", source);
    assert_eq!(class_colour_parameters(&outside), ["crates/trellis-annotate/src/paint.rs:1 paint_shape(colour)"]);
    let look = public_functions("crates/trellis-egui/src/look/ink.rs", source);
    assert!(class_colour_parameters(&look).is_empty(), "the look may take one");
    let misnamed: Vec<String> = misnamed_colour_parameters(&outside)
        .into_iter()
        .map(|offence| offence.split_once(' ').map_or(offence.clone(), |(_, rest)| rest.to_string()))
        .collect();
    assert_eq!(
        misnamed,
        [
            "chip(colour: Ink), want ink",
            "frame(border: look : : Edge), want edge",
            "title(colours: & Palette), want palette",
        ]
    );
    let conversions = "impl From<Color32> for ClassColour {}\nimpl From<Icon> for Image {}\n\
                       impl From<egui::Color32> for Tint {}\n// impl From<Color32> for X {}\n";
    assert_eq!(colour_conversions(conversions), [1, 3]);
}
