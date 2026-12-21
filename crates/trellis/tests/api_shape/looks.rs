//! B6 look: what reads the value in effect comes in pairs, `X::of(ui)` and `X::of_ctx(ctx)`
//! (R5), so a part that has only a `Context` reads it the same way as one with a `Ui`.

use crate::CRATES;
use crate::common::{self, Token};

/// The readers one type's `impl` blocks of one file give: `of(ui: &Ui)` and
/// `of_ctx(ctx: &Context)`.
#[derive(Debug, Default, PartialEq)]
struct Readers {
    of: bool,
    of_ctx: bool,
}

/// One past the `}` that closes the `{` at `open`, braces alone counted (a body's `<` and `>`
/// are comparisons, not brackets).
fn brace_end(tokens: &[Token<'_>], open: usize) -> usize {
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.text {
            "{" => depth += 1,
            "}" => depth = depth.saturating_sub(1),
            _ => continue,
        }
        if depth == 0 {
            return at + 1;
        }
    }
    tokens.len()
}

/// The type an `impl` head names (`impl<'a> Foo<'a>`, `impl Trait for Foo`): the last
/// identifier before its generics.
fn implemented(head: &[Token<'_>]) -> String {
    let after_generics = if head.first().is_some_and(|token| token.text == "<") {
        &head[common::closing(head, 0).min(head.len())..]
    } else {
        head
    };
    let named = after_generics
        .iter()
        .position(|token| token.text == "for")
        .map_or(after_generics, |at| &after_generics[at + 1..]);
    let end = named.iter().position(|token| token.text == "<").unwrap_or(named.len());
    named[..end]
        .iter()
        .rev()
        .find(|token| token.text.starts_with(|c: char| c.is_alphabetic()))
        .map_or(String::new(), |token| token.text.to_string())
}

/// Whether the `pub fn` at `at` (its `pub`) is named `name` and its first parameter's type
/// ends in `takes` (`Ui`, `Context`).
fn reader_at(tokens: &[Token<'_>], at: usize, name: &str, takes: &str) -> bool {
    let named =
        tokens.get(at + 1).is_some_and(|t| t.text == "fn") && tokens.get(at + 2).is_some_and(|t| t.text == name);
    let open = at + 3;
    if !named || tokens.get(open).is_none_or(|t| t.text != "(") {
        return false;
    }
    let close = common::closing(tokens, open);
    let first = common::parts(tokens, open, close).into_iter().next().unwrap_or(&[]);
    first.iter().position(|t| t.text == ":").is_some_and(|colon| first[colon..].last().is_some_and(|t| t.text == takes))
}

/// Each `impl` block of `source` with its type and the readers it has, `file:line Type` first.
fn readers(file: &str, source: &str) -> Vec<(String, Readers)> {
    let tokens = common::tokens(common::production(source));
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.text != "impl" {
            continue;
        }
        let open = common::head_end(&tokens, at + 1, false);
        if tokens.get(open).is_none_or(|t| t.text != "{") {
            continue;
        }
        let end = brace_end(&tokens, open);
        let body = open..end;
        let pubs = || body.clone().filter(|at| tokens[*at].text == "pub");
        let readers = Readers {
            of: pubs().any(|at| reader_at(&tokens, at, "of", "Ui")),
            of_ctx: pubs().any(|at| reader_at(&tokens, at, "of_ctx", "Context")),
        };
        found.push((format!("{file}:{} {}", token.line, implemented(&tokens[at + 1..open])), readers));
    }
    found
}

/// The types of `found` with one reader of the pair and not the other, by `Type` (the
/// readers of one type may sit in several `impl` blocks of its files).
fn unpaired(found: &[(String, Readers)], allowed: &[(&str, &str)]) -> Vec<String> {
    let name = |place: &str| place.rsplit(' ').next().unwrap_or("").to_string();
    let mut types: Vec<String> = found.iter().map(|(place, _)| name(place)).collect();
    types.sort();
    types.dedup();
    let mut out = Vec::new();
    for ty in types {
        let of = found.iter().any(|(place, readers)| name(place) == ty && readers.of);
        let of_ctx = found.iter().any(|(place, readers)| name(place) == ty && readers.of_ctx);
        let listed = allowed.iter().any(|(allowed, _)| *allowed == ty);
        if of != of_ctx && !listed {
            out.push(format!("{ty}: of {of}, of_ctx {of_ctx}"));
        } else if of == of_ctx && listed {
            out.push(format!("allowed but no longer unpaired: {ty}"));
        }
    }
    for (ty, _) in allowed.iter().filter(|(ty, _)| !found.iter().any(|(place, _)| name(place) == *ty)) {
        out.push(format!("allowed but no longer found: {ty}"));
    }
    out
}

/// Types with one reader of the pair only, each with its reason.
const UNPAIRED_ALLOWED: &[(&str, &str)] = &[
    (
        "Seen",
        "shell::sizing's window as egui saw it this frame: a window-level read made once a frame from the context",
    ),
    ("DisabledStyle", "whether a part is disabled is its Ui's: a context has no enabled state to read"),
];

#[test]
fn what_reads_the_value_in_effect_comes_as_of_and_of_ctx() {
    let root = common::root();
    let mut files = Vec::new();
    for dir in CRATES {
        common::sources(&root.join(dir), &mut files);
    }
    let found: Vec<(String, Readers)> = files
        .iter()
        .flat_map(|path| {
            let relative = path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            readers(&relative, &std::fs::read_to_string(path).unwrap_or_default())
        })
        .collect();
    assert!(found.iter().any(|(place, readers)| place.ends_with(" Palette") && readers.of && readers.of_ctx));
    assert_eq!(unpaired(&found, UNPAIRED_ALLOWED), Vec::<String>::new());
}

/// The pairing rule catches a type with `of` alone and one with `of_ctx` alone, finds the
/// readers of one type across its `impl` blocks, and reports an allowance that outlived its
/// reason.
#[test]
fn the_pairing_rule_catches_a_reader_alone() {
    let source = "impl Look {\n    pub fn of_ctx(ctx: &egui::Context) -> Look { if a < b { x } else { y } }\n}\n\
                  impl Theme {\n    pub fn of(ui: &egui::Ui) -> Theme {}\n}\n\
                  impl Palette {\n    pub fn of(ui: &Ui) -> Palette {}\n}\n\
                  impl<'a> Palette {\n    pub fn of_ctx(ctx: &Context) -> Palette {}\n}\n\
                  impl NoticeSlot {\n    pub fn of(&self, slot: &Option<Notice>) -> Option<&Notice> {}\n}\n\
                  impl Display for Kept {\n    fn of(ui: &Ui) {}\n}\n";
    let found = readers("x.rs", source);
    assert_eq!(found.len(), 6);
    assert_eq!(found[0].0, "x.rs:1 Look");
    assert_eq!(unpaired(&found, &[]), ["Look: of false, of_ctx true", "Theme: of true, of_ctx false"]);
    assert_eq!(
        unpaired(&found, &[("Palette", "r"), ("Gone", "r")]),
        [
            "Look: of false, of_ctx true",
            "allowed but no longer unpaired: Palette",
            "Theme: of true, of_ctx false",
            "allowed but no longer found: Gone",
        ]
    );
}
