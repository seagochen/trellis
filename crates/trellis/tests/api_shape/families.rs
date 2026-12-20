//! B9 families: one entry per concept, and named results.
//!
//! A family of variants is one entry: an optional part is an `Option`, a closure always passed
//! or a builder's setter, never a twin `x_with`/`x_<more>` that takes `x`'s parameters and more
//! (`page_header`/`page_header_with`, `set_regions`/`set_regions_with_holes`). A public tuple
//! never holds a `bool`: what the `bool` means is named (`Sort { column, ascending }`). And a
//! bare `with` never constructs: a constructor is `new`, `from_*` or `with_*`.

use std::fs;

use crate::allow_key;
use crate::common::{self, PublicFn};

/// Twins: a free function and one named after it that takes its parameters and more, as
/// `("file::twin", "why")`.
const TWINS_ALLOWED: &[(&str, &str)] = &[
    ("stats/boxplot.rs::box_stats_with", "the base layer's `_with`, the base version plus one input (spec §5)"),
    ("shortcuts/bindings.rs::effective_in", "R5's `_in`: the same question in an explicit scope (a binding table)"),
    (
        "canvas/bar.rs::view_bar_panel",
        "the bar in a bottom panel of its own (another container, keyed by the panel's id), not an optional part",
    ),
];

/// Public functions and fields with a tuple holding a `bool`, as `("file::name", "why")`.
const BOOL_TUPLES_ALLOWED: &[(&str, &str)] = &[];

/// Whether `function` is free: its `pub` starts its line in `source`, outside any `impl`.
fn is_free(function: &PublicFn, source: &str) -> bool {
    source.lines().nth(function.line - 1).is_some_and(|line| line.starts_with("pub "))
}

/// Whether `inner` is in `outer` in order, not necessarily side by side.
fn is_subsequence(inner: &[&str], outer: &[&str]) -> bool {
    let mut outer = outer.iter();
    inner.iter().all(|wanted| outer.any(|name| name == wanted))
}

/// The twins among the free functions `functions` (each file's source read by `read`): a
/// function `x_<more>` in `x`'s file whose parameters hold `x`'s (at least one), by name and
/// in order, and more; as `"file::twin (line): twin of x"`, those in `allowed` left out. A
/// function of no parameters is no family's base (`language` and `language_name`).
fn twins(functions: &[PublicFn], read: impl Fn(&str) -> String, allowed: &[(&str, &str)]) -> Vec<String> {
    let free: Vec<&PublicFn> = functions.iter().filter(|function| is_free(function, &read(&function.file))).collect();
    let names = |function: &PublicFn| function.parameters.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
    let mut found = Vec::new();
    for twin in &free {
        let twin_names = names(twin);
        let twin_names: Vec<&str> = twin_names.iter().map(String::as_str).collect();
        let base = free.iter().find(|base| {
            let base_names = names(base);
            let base_names: Vec<&str> = base_names.iter().map(String::as_str).collect();
            base.file == twin.file
                && twin.name.starts_with(&format!("{}_", base.name))
                && !base_names.is_empty()
                && base_names.len() < twin_names.len()
                && is_subsequence(&base_names, &twin_names)
        });
        if let Some(base) = base
            && !allowed.iter().any(|(entry, _)| *entry == allow_key(twin))
        {
            found.push(format!("{} (line {}): twin of {}", allow_key(twin), twin.line, base.name));
        }
    }
    found
}

/// Whether `kind` (a type's tokens joined by spaces) has a tuple holding a `bool`: a `bool`
/// whose innermost parentheses are a tuple's, not a closure's (`FnOnce(&mut Ui, bool)`).
fn holds_bool_tuple(kind: &str) -> bool {
    let tokens: Vec<&str> = kind.split_whitespace().collect();
    let mut tuple = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match *token {
            "(" => {
                let before = at.checked_sub(1).and_then(|before| tokens.get(before)).copied().unwrap_or("");
                tuple.push(!matches!(before, "Fn" | "FnMut" | "FnOnce" | "fn"));
            }
            ")" => {
                tuple.pop();
            }
            "bool" if tuple.last() == Some(&true) => return true,
            _ => {}
        }
    }
    false
}

/// Each public field of the production part of `source`, as `(name, type, line)`, the type's
/// tokens joined by spaces.
fn public_fields(source: &str) -> Vec<(String, String, usize)> {
    common::production(source)
        .lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let (name, kind) = line.trim_start().strip_prefix("pub ")?.split_once(':')?;
            let named =
                !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            let kind = kind.trim().strip_suffix(',')?;
            named.then(|| (name.to_string(), common::joined(&common::tokens(kind)), at + 1))
        })
        .collect()
}

/// The public functions of `functions` and the public fields of `fields` (as `(file, name,
/// type, line)`) with a tuple holding a `bool`, those in `allowed` left out.
fn bool_tuples(
    functions: &[PublicFn],
    fields: &[(String, String, String, usize)],
    allowed: &[(&str, &str)],
) -> Vec<String> {
    let allowed_key = |key: &str| allowed.iter().any(|(entry, _)| *entry == key);
    let in_functions = functions
        .iter()
        .filter(|function| {
            holds_bool_tuple(&function.returns) || function.parameters.iter().any(|(_, kind)| holds_bool_tuple(kind))
        })
        .filter(|function| !allowed_key(&allow_key(function)))
        .map(|function| format!("{} (line {})", allow_key(function), function.line));
    let in_fields = fields
        .iter()
        .filter(|(_, _, kind, _)| holds_bool_tuple(kind))
        .map(|(file, name, _, line)| (format!("{}::{name}", file.split("/src/").nth(1).unwrap_or(file)), line))
        .filter(|(key, _)| !allowed_key(key))
        .map(|(key, line)| format!("{key} (line {line})"));
    in_functions.chain(in_fields).collect()
}

/// The functions of `functions` named a bare `with` that take no receiver (each file's
/// source read by `read`): a constructor under a name that says nothing.
fn bare_with_constructors(functions: &[PublicFn], read: impl Fn(&str) -> String) -> Vec<String> {
    functions
        .iter()
        .filter(|function| function.name == "with")
        .filter(|function| {
            let source = read(&function.file);
            source.lines().nth(function.line - 1).is_none_or(|line| !line.contains("self"))
        })
        .map(|function| format!("{} (line {})", allow_key(function), function.line))
        .collect()
}

/// The text of `file`, from the workspace's root.
fn read_source(file: &str) -> String {
    fs::read_to_string(common::root().join(file)).unwrap_or_default()
}

/// Every public field under the crates, as `(file, name, type, line)`.
fn fields_under_crates() -> Vec<(String, String, String, usize)> {
    let root = common::root();
    let mut files = Vec::new();
    for dir in crate::CRATES {
        common::sources(&root.join(dir), &mut files);
    }
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let file = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        let source = fs::read_to_string(&path).unwrap_or_default();
        found.extend(public_fields(&source).into_iter().map(|(name, kind, line)| (file.clone(), name, kind, line)));
    }
    found
}

#[test]
fn a_family_of_variants_is_one_entry() {
    let functions = common::public_functions_under(crate::CRATES);
    let found = twins(&functions, read_source, TWINS_ALLOWED);
    assert!(
        found.is_empty(),
        "twins that should be one entry (an Option, a closure or a builder):\n{}",
        found.join("\n")
    );
}

#[test]
fn no_public_tuple_holds_a_bool() {
    let functions = common::public_functions_under(crate::CRATES);
    let fields = fields_under_crates();
    assert!(fields.len() > 100, "too few public fields read: {}", fields.len());
    let found = bool_tuples(&functions, &fields, BOOL_TUPLES_ALLOWED);
    assert!(found.is_empty(), "tuples holding a bool, to be named types:\n{}", found.join("\n"));
}

#[test]
fn a_bare_with_constructs_nothing() {
    let functions = common::public_functions_under(crate::CRATES);
    let found = bare_with_constructors(&functions, read_source);
    assert!(
        found.is_empty(),
        "constructors named a bare `with` (R5: `new`, `from_*`, `with_*`):\n{}",
        found.join("\n")
    );
}

#[test]
fn every_allowed_family_entry_is_still_there_with_a_reason() {
    let functions = common::public_functions_under(crate::CRATES);
    let fields = fields_under_crates();
    for (entry, reason) in TWINS_ALLOWED.iter().chain(BOOL_TUPLES_ALLOWED) {
        let (file, name) = entry.rsplit_once("::").unwrap_or_default();
        let function = functions.iter().any(|function| allow_key(function) == *entry);
        let field = fields.iter().any(|(path, field, ..)| path.ends_with(&format!("/src/{file}")) && field == name);
        assert!((function || field) && !reason.is_empty(), "an allowed entry no longer names an item: {entry}");
    }
}

#[test]
fn the_family_rules_catch_a_violation() {
    let source = "pub fn header(ui: &mut Ui, title: &str) -> Response {}\n\
                  pub fn header_with<R>(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui) -> R) -> R {}\n\
                  pub fn header_width(width: f32) -> f32 {}\n\
                  pub fn lang() -> &str {}\n\
                  pub fn lang_name(code: &str) -> &str {}\n\
                  pub fn row(ui: &mut Ui, row: &Row, trailing: impl FnOnce(&mut Ui, bool)) -> Response {}\n\
                  pub fn key(cell: &str) -> (bool, f64) {}\n\
                  pub fn next(sort: Option<(usize, bool)>) -> Option<Sort> {}\n\
                  impl Pick {\n    pub fn with(text: &str) -> Self {}\n    pub fn with(self, text: &str) -> Self {}\n}\n\
                  pub struct State {\n    pub sort: Option<(usize, bool)>,\n    pub pair: (usize, usize),\n}\n";
    let functions = common::public_functions("crates/x/src/a.rs", source);
    let read = |_: &str| source.to_string();
    assert_eq!(twins(&functions, read, &[]), ["a.rs::header_with (line 2): twin of header"]);
    assert!(twins(&functions, read, &[("a.rs::header_with", "a reason")]).is_empty());
    let fields: Vec<_> = public_fields(source)
        .into_iter()
        .map(|(name, kind, line)| ("crates/x/src/a.rs".to_string(), name, kind, line))
        .collect();
    assert_eq!(
        bool_tuples(&functions, &fields, &[]),
        ["a.rs::key (line 7)", "a.rs::next (line 8)", "a.rs::sort (line 14)"]
    );
    assert_eq!(bare_with_constructors(&functions, read), ["a.rs::with (line 10)"]);
}
