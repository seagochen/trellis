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

/// A token of Rust source: its text (a literal is `""`) and the line it starts on, from 1.
#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    line: usize,
}

/// Where the literal or comment starting at `at` ends (one past it), or `at` when none does.
fn skipped_end(bytes: &[u8], at: usize) -> usize {
    let char_literal = bytes.get(at + 2) == Some(&b'\'') || bytes.get(at + 1) == Some(&b'\\');
    match (bytes[at], bytes.get(at + 1).copied()) {
        (b'/', Some(b'/')) => bytes[at..].iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |p| at + p),
        (b'/', Some(b'*')) => {
            bytes[at + 2..].windows(2).position(|window| window == b"*/").map_or(bytes.len(), |p| at + 2 + p + 2)
        }
        (b'"', _) => quoted_end(bytes, at + 1, b'"'),
        (b'\'', _) if char_literal => quoted_end(bytes, at + 1, b'\''),
        (b'r', Some(b'"' | b'#')) => raw_string_end(bytes, at),
        _ => at,
    }
}

/// One past the `quote` that closes a literal whose text starts at `from`.
fn quoted_end(bytes: &[u8], from: usize, quote: u8) -> usize {
    let mut at = from;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            byte if byte == quote => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

/// One past the raw string whose `r` is at `at` (`r#"…"#`); `at` itself when the `r` starts
/// none (a raw identifier, `r#type`).
fn raw_string_end(bytes: &[u8], at: usize) -> usize {
    let hashes = bytes[at + 1..].iter().take_while(|byte| **byte == b'#').count();
    let body = at + 1 + hashes + 1;
    if bytes.get(body - 1) != Some(&b'"') {
        return at;
    }
    let close: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', hashes)).collect();
    bytes[body..]
        .windows(close.len())
        .position(|window| *window == *close)
        .map_or(bytes.len(), |p| body + p + close.len())
}

/// The tokens of `source`: identifiers, `->`, and single punctuation; comments are dropped and
/// each string or character literal is one `""` token.
fn tokens(source: &str) -> Vec<Token<'_>> {
    let bytes = source.as_bytes();
    let ident = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_' || !byte.is_ascii();
    let (mut found, mut line, mut at) = (Vec::new(), 1, 0);
    while at < bytes.len() {
        let skipped = skipped_end(bytes, at);
        let end = if skipped > at {
            if !bytes[at..].starts_with(b"//") && !bytes[at..].starts_with(b"/*") {
                found.push(Token { text: "\"\"", line });
            }
            skipped
        } else if ident(&bytes[at]) {
            at + bytes[at..].iter().take_while(|byte| ident(byte)).count()
        } else if bytes[at..].starts_with(b"->") {
            at + 2
        } else {
            at + 1
        };
        if skipped == at && !bytes[at].is_ascii_whitespace() {
            found.push(Token { text: &source[at..end], line });
        }
        line += bytes[at..end].iter().filter(|byte| **byte == b'\n').count();
        at = end;
    }
    found
}

/// The index one past the bracket that closes the one at `open` (`(`, `[`, `{` or `<`), every
/// kind of bracket nested inside counted.
fn closing(tokens: &[Token<'_>], open: usize) -> usize {
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.text {
            "(" | "[" | "{" | "<" => depth += 1,
            ")" | "]" | "}" | ">" => depth = depth.saturating_sub(1),
            _ => continue,
        }
        if depth == 0 {
            return at + 1;
        }
    }
    tokens.len()
}

/// Where the item's head (generics, parameters, return type, where clause) ends: at its body
/// (`{`) or at its end (`;`), outside any bracket; also at a tuple struct's `(` when `tuple`.
fn head_end(tokens: &[Token<'_>], from: usize, tuple: bool) -> usize {
    let mut at = from;
    while let Some(token) = tokens.get(at) {
        match token.text {
            "{" | ";" => return at,
            "(" if tuple => return at,
            "(" | "[" | "<" => at = closing(tokens, at),
            _ => at += 1,
        }
    }
    at
}

/// Whether a span of tokens names `Color32`.
fn names_colour(tokens: &[Token<'_>]) -> bool {
    tokens.iter().any(|token| token.text == "Color32")
}

/// The parts between commas at the top of the brackets that open at `open` and close just
/// before `close`.
fn parts<'t, 'a>(tokens: &'t [Token<'a>], open: usize, close: usize) -> Vec<&'t [Token<'a>]> {
    let end = close.saturating_sub(1).max(open + 1);
    let mut found = Vec::new();
    let (mut start, mut at) = (open + 1, open + 1);
    while at < end {
        match tokens[at].text {
            "(" | "[" | "{" | "<" => at = closing(tokens, at),
            "," => {
                found.push(&tokens[start..at]);
                at += 1;
                start = at;
            }
            _ => at += 1,
        }
    }
    found.push(&tokens[start.min(end)..end]);
    found.into_iter().filter(|part| !part.is_empty()).collect()
}

/// A part without its leading attributes (`#[…]`).
fn without_attributes<'t, 'a>(mut part: &'t [Token<'a>]) -> &'t [Token<'a>] {
    while part.first().is_some_and(|token| token.text == "#") {
        let end = part.iter().position(|token| token.text == "[").map_or(part.len(), |open| closing(part, open));
        part = &part[end..];
    }
    part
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

/// The bracket that opens the body of the item whose keyword is at `at`: a `{`, or a tuple
/// struct's `(` when `tuple`; none for an item without one (`pub struct Unit;`).
fn body(tokens: &[Token<'_>], at: usize, tuple: bool) -> Option<usize> {
    let open = head_end(tokens, at, tuple);
    tokens.get(open).is_some_and(|token| token.text != ";").then_some(open)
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
