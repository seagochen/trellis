//! Reading Rust sources for the checks over public items: the files of a folder, the
//! production part of a file, and a small tokenizer with bracket matching. Each test that
//! includes this module uses a part of it.

#![allow(dead_code, reason = "each test target uses a part of these helpers")]

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The workspace's root: this crate is `crates/trellis`, two folders under it.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `.rs` file under `dir`, test files left out (`tests.rs`, a `tests` folder).
pub fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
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
pub fn production(source: &str) -> &str {
    source.split("#[cfg(test)]\nmod tests {").next().unwrap_or(source)
}

/// A token of Rust source: its text (a literal is `""`) and the line it starts on, from 1.
#[derive(Clone, Copy)]
pub struct Token<'a> {
    pub text: &'a str,
    pub line: usize,
}

/// Where the literal or comment starting at `at` ends (one past it), or `at` when none does.
pub fn skipped_end(bytes: &[u8], at: usize) -> usize {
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
pub fn quoted_end(bytes: &[u8], from: usize, quote: u8) -> usize {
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
pub fn raw_string_end(bytes: &[u8], at: usize) -> usize {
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
pub fn tokens(source: &str) -> Vec<Token<'_>> {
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
pub fn closing(tokens: &[Token<'_>], open: usize) -> usize {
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
pub fn head_end(tokens: &[Token<'_>], from: usize, tuple: bool) -> usize {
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

/// The parts between commas at the top of the brackets that open at `open` and close just
/// before `close`.
pub fn parts<'t, 'a>(tokens: &'t [Token<'a>], open: usize, close: usize) -> Vec<&'t [Token<'a>]> {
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
pub fn without_attributes<'t, 'a>(mut part: &'t [Token<'a>]) -> &'t [Token<'a>] {
    while part.first().is_some_and(|token| token.text == "#") {
        let end = part.iter().position(|token| token.text == "[").map_or(part.len(), |open| closing(part, open));
        part = &part[end..];
    }
    part
}

/// The bracket that opens the body of the item whose keyword is at `at`: a `{`, or a tuple
/// struct's `(` when `tuple`; none for an item without one (`pub struct Unit;`).
pub fn body(tokens: &[Token<'_>], at: usize, tuple: bool) -> Option<usize> {
    let open = head_end(tokens, at, tuple);
    tokens.get(open).is_some_and(|token| token.text != ";").then_some(open)
}

/// A public function or method as the checks over signatures see it.
#[derive(Debug, Clone)]
pub struct PublicFn {
    /// The file, from the workspace's root, with `/` separators.
    pub file: String,
    /// The line its `pub` is on, from 1.
    pub line: usize,
    pub name: String,
    /// Each parameter as (name, type), the type's tokens joined by single spaces; a receiver
    /// (`self`, `&self`, `&mut self`) is left out.
    pub parameters: Vec<(String, String)>,
    /// The return type's tokens joined by single spaces, `""` for none.
    pub returns: String,
}

/// The tokens' texts joined by single spaces.
pub fn joined(tokens: &[Token<'_>]) -> String {
    tokens.iter().map(|token| token.text).collect::<Vec<_>>().join(" ")
}

/// Each `pub fn` (`pub` alone, not `pub(crate)`) in the production part of `source`, free or
/// in an impl, with `file` as its file.
pub fn public_functions(file: &str, source: &str) -> Vec<PublicFn> {
    let tokens = tokens(production(source));
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.text != "pub" || tokens.get(at + 1).is_some_and(|next| next.text == "(") {
            continue;
        }
        let mut kind = at + 1;
        while tokens.get(kind).is_some_and(|t| matches!(t.text, "const" | "async" | "unsafe" | "extern" | "\"\"")) {
            kind += 1;
        }
        if tokens.get(kind).is_none_or(|t| t.text != "fn") {
            continue;
        }
        let end = head_end(&tokens, kind, false);
        let head = &tokens[kind..end];
        let open = if head.get(2).is_some_and(|t| t.text == "<") { closing(head, 2) } else { 2 };
        if head.get(open).is_none_or(|t| t.text != "(") {
            continue;
        }
        let close = closing(head, open);
        let parameters = parts(head, open, close)
            .into_iter()
            .map(without_attributes)
            .filter(|part| !part.iter().any(|t| t.text == "self"))
            .filter_map(|part| {
                let colon = part.iter().position(|t| t.text == ":")?;
                Some((joined(&part[..colon]), joined(&part[colon + 1..])))
            })
            .collect();
        let tail = &head[close..];
        let returns = match tail.iter().position(|t| t.text == "->") {
            Some(arrow) => {
                let stop = tail.iter().position(|t| t.text == "where").unwrap_or(tail.len());
                joined(&tail[arrow + 1..stop.max(arrow + 1)])
            }
            None => String::new(),
        };
        found.push(PublicFn {
            file: file.to_string(),
            line: token.line,
            name: head[1].text.to_string(),
            parameters,
            returns,
        });
    }
    found
}

/// Every public function under the workspace's `dirs`, test files left out.
pub fn public_functions_under(dirs: &[&str]) -> Vec<PublicFn> {
    let root = root();
    let mut files = Vec::new();
    for dir in dirs {
        sources(&root.join(dir), &mut files);
    }
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        let source = fs::read_to_string(&path).unwrap_or_default();
        found.extend(public_functions(&relative, &source));
    }
    found
}
